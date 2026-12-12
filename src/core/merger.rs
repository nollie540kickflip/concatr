use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, BufRead, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::CoreError;
use crate::core::encoding::{
    ConcreteEncoding, NewlineMode, build_decoded_reader, encode_str, write_bom_if_needed,
};

#[derive(Debug, Clone)]
pub struct MergeRequest {
    pub files: Vec<PathBuf>,
    pub output_path: PathBuf,
    pub header_rows: usize,
    pub input_encoding: ConcreteEncoding,
    pub output_encoding: ConcreteEncoding,
    pub newline: NewlineMode,
}

#[derive(Debug, Clone)]
pub enum MergeEvent {
    Progress {
        file_index: usize,
        total_files: usize,
        current_file: String,
        bytes_processed: u64,
        total_bytes: u64,
    },
    Completed(MergeSummary),
    Cancelled,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct MergeSummary {
    pub output_path: PathBuf,
    pub files_merged: usize,
    pub lines_written: u64,
    pub bytes_written: u64,
}

struct CountingReader<R> {
    inner: R,
    counter: Rc<Cell<u64>>,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.counter
            .set(self.counter.get().saturating_add(n as u64));
        Ok(n)
    }
}

/// Streams all input files into a single output file using a temporary file and atomic rename.
pub fn merge_files<F>(
    req: &MergeRequest,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<MergeSummary, CoreError>
where
    F: FnMut(MergeEvent),
{
    if req.files.is_empty() {
        return Err(CoreError::EmptyQueue);
    }

    validate_output_path(&req.output_path, &req.files)?;

    let total_bytes: u64 = req
        .files
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| m.len()))
        .sum();

    let temp_path = make_temp_path(&req.output_path)?;
    let result = merge_into_temp(req, &temp_path, total_bytes, cancel, &mut on_progress);

    match result {
        Ok(summary) => {
            fs::rename(&temp_path, &req.output_path).map_err(|source| {
                let _ = fs::remove_file(&temp_path);
                CoreError::Io {
                    path: req.output_path.clone(),
                    source,
                }
            })?;
            Ok(summary)
        }
        Err(err) => {
            let _ = fs::remove_file(&temp_path);
            Err(err)
        }
    }
}

fn validate_output_path(output_path: &Path, inputs: &[PathBuf]) -> Result<(), CoreError> {
    if output_path.as_os_str().is_empty() || output_path.is_dir() {
        return Err(CoreError::InvalidOutputPath(output_path.to_path_buf()));
    }

    let resolved_out = if output_path.exists() {
        fs::canonicalize(output_path).ok()
    } else if let Some(parent) = output_path.parent() {
        let parent_dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        fs::canonicalize(parent_dir)
            .ok()
            .and_then(|p| output_path.file_name().map(|name| p.join(name)))
    } else {
        None
    };

    if let Some(ref out_canon) = resolved_out {
        for input in inputs {
            if let Ok(in_canon) = fs::canonicalize(input)
                && &in_canon == out_canon
            {
                return Err(CoreError::OutputMatchesInput(output_path.to_path_buf()));
            }
        }
    }

    Ok(())
}

fn make_temp_path(output_path: &Path) -> Result<PathBuf, CoreError> {
    let parent = output_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    if !parent.exists() {
        return Err(CoreError::InvalidOutputPath(output_path.to_path_buf()));
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    Ok(parent.join(format!(".concatr_tmp_{pid}_{nanos}")))
}

fn merge_into_temp<F>(
    req: &MergeRequest,
    temp_path: &Path,
    total_bytes: u64,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<MergeSummary, CoreError>
where
    F: FnMut(MergeEvent),
{
    let out_file = File::create(temp_path).map_err(|source| CoreError::Io {
        path: temp_path.to_path_buf(),
        source,
    })?;
    let mut writer = BufWriter::with_capacity(64 * 1024, out_file);

    write_bom_if_needed(&mut writer, req.output_encoding).map_err(|source| CoreError::Io {
        path: temp_path.to_path_buf(),
        source,
    })?;

    let mut lines_written: u64 = 0;
    let mut bytes_written: u64 = if req.output_encoding == ConcreteEncoding::Utf8Bom {
        3
    } else {
        0
    };
    let mut bytes_before_current: u64 = 0;
    let mut line_buf = String::new();
    let newline_bytes = req.newline.as_bytes();
    let mut last_emit = Instant::now();
    let total_files = req.files.len();

    for (file_idx, path) in req.files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());

        on_progress(MergeEvent::Progress {
            file_index: file_idx,
            total_files,
            current_file: file_name.clone(),
            bytes_processed: bytes_before_current,
            total_bytes,
        });

        let file = File::open(path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        let counter = Rc::new(Cell::new(0u64));
        let counting = CountingReader {
            inner: file,
            counter: Rc::clone(&counter),
        };
        let mut reader = build_decoded_reader(counting, req.input_encoding);

        let mut line_no: usize = 0;
        loop {
            if line_no.is_multiple_of(512) && cancel.load(Ordering::Relaxed) {
                return Err(CoreError::Cancelled);
            }

            line_buf.clear();
            let n = reader
                .read_line(&mut line_buf)
                .map_err(|source| CoreError::Io {
                    path: path.clone(),
                    source,
                })?;
            if n == 0 {
                break;
            }

            line_no += 1;
            if file_idx > 0 && line_no <= req.header_rows {
                continue;
            }

            let trimmed = line_buf.trim_end_matches(&['\r', '\n'][..]);
            let encoded = encode_str(trimmed, req.output_encoding);
            writer.write_all(&encoded).map_err(|source| CoreError::Io {
                path: temp_path.to_path_buf(),
                source,
            })?;
            writer
                .write_all(newline_bytes)
                .map_err(|source| CoreError::Io {
                    path: temp_path.to_path_buf(),
                    source,
                })?;

            lines_written += 1;
            bytes_written += (encoded.len() + newline_bytes.len()) as u64;

            if last_emit.elapsed() >= Duration::from_millis(50) {
                on_progress(MergeEvent::Progress {
                    file_index: file_idx,
                    total_files,
                    current_file: file_name.clone(),
                    bytes_processed: bytes_before_current + counter.get(),
                    total_bytes,
                });
                last_emit = Instant::now();
            }
        }

        bytes_before_current += counter.get();
    }

    writer.flush().map_err(|source| CoreError::Io {
        path: temp_path.to_path_buf(),
        source,
    })?;

    Ok(MergeSummary {
        output_path: req.output_path.clone(),
        files_merged: total_files,
        lines_written,
        bytes_written,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use encoding_rs::SHIFT_JIS;
    use tempfile::tempdir;

    #[test]
    fn merge_files_should_skip_headers_and_ensure_trailing_newlines() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("1.csv");
        let f2 = dir.path().join("2.csv");
        let out = dir.path().join("merged.csv");

        // f1 intentionally has no trailing newline; f2 uses CRLF
        fs::write(&f1, "id,name\n1,apple").unwrap();
        fs::write(&f2, "id,name\r\n2,banana").unwrap();

        let req = MergeRequest {
            files: vec![f1, f2],
            output_path: out.clone(),
            header_rows: 1,
            input_encoding: ConcreteEncoding::Utf8,
            output_encoding: ConcreteEncoding::Utf8,
            newline: NewlineMode::Lf,
        };

        let cancel = AtomicBool::new(false);
        let summary = merge_files(&req, &cancel, |_| {}).unwrap();
        assert_eq!(summary.lines_written, 3);
        assert_eq!(
            fs::read_to_string(&out).unwrap(),
            "id,name\n1,apple\n2,banana\n"
        );
    }

    #[test]
    fn merge_files_should_convert_shift_jis_to_utf8_bom_crlf() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("1.csv");
        let f2 = dir.path().join("2.csv");
        let out = dir.path().join("out.csv");

        let (b1, _, _) = SHIFT_JIS.encode("列1,列2\nあ,い\n");
        let (b2, _, _) = SHIFT_JIS.encode("列1,列2\nう,え");
        fs::write(&f1, &*b1).unwrap();
        fs::write(&f2, &*b2).unwrap();

        let req = MergeRequest {
            files: vec![f1, f2],
            output_path: out.clone(),
            header_rows: 1,
            input_encoding: ConcreteEncoding::ShiftJis,
            output_encoding: ConcreteEncoding::Utf8Bom,
            newline: NewlineMode::CrLf,
        };

        let cancel = AtomicBool::new(false);
        merge_files(&req, &cancel, |_| {}).unwrap();

        let raw = fs::read(&out).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(&raw[3..], "列1,列2\r\nあ,い\r\nう,え\r\n".as_bytes());
    }

    #[test]
    fn merge_files_should_reject_output_matching_input() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("same.csv");
        fs::write(&f1, "a,b\n1,2\n").unwrap();

        let req = MergeRequest {
            files: vec![f1.clone()],
            output_path: f1,
            header_rows: 1,
            input_encoding: ConcreteEncoding::Utf8,
            output_encoding: ConcreteEncoding::Utf8,
            newline: NewlineMode::Lf,
        };

        let cancel = AtomicBool::new(false);
        let err = merge_files(&req, &cancel, |_| {}).unwrap_err();
        assert!(matches!(err, CoreError::OutputMatchesInput(_)));
    }

    #[test]
    fn merge_files_should_clean_up_temp_file_on_cancel() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("1.csv");
        let out = dir.path().join("out.csv");
        fs::write(&f1, "a,b\n1,2\n").unwrap();

        let req = MergeRequest {
            files: vec![f1],
            output_path: out.clone(),
            header_rows: 0,
            input_encoding: ConcreteEncoding::Utf8,
            output_encoding: ConcreteEncoding::Utf8,
            newline: NewlineMode::Lf,
        };

        let cancel = AtomicBool::new(true);
        let err = merge_files(&req, &cancel, |_| {}).unwrap_err();
        assert!(matches!(err, CoreError::Cancelled));
        assert!(!out.exists());
    }
}
