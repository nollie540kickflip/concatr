use std::collections::HashSet;
use std::io::BufRead;
use std::path::{Path, PathBuf};

use crate::core::encoding::{ConcreteEncoding, InputEncoding, detect_encoding, open_decoded_file};

#[derive(Debug, Clone)]
pub struct HeaderMismatch {
    pub file_name: String,
    pub expected: String,
    pub actual: String,
}

#[derive(Debug, Clone, Default)]
pub struct PreviewData {
    pub detected_encoding: Option<ConcreteEncoding>,
    pub lines: Vec<String>,
    pub mismatches: Vec<HeaderMismatch>,
    pub mismatched_paths: HashSet<PathBuf>,
    pub error: Option<String>,
}

/// Generates a lightweight head preview of the merged output and checks for header mismatches.
/// Only reads the minimum required head lines from each file so large files stay instant.
pub fn generate_preview(
    queue: &[PathBuf],
    header_rows: usize,
    input_encoding: InputEncoding,
    max_preview_lines: usize,
) -> PreviewData {
    if queue.is_empty() {
        return PreviewData::default();
    }

    let resolved_encoding = match input_encoding {
        InputEncoding::Auto => match detect_encoding(&queue[0]) {
            Ok(enc) => enc,
            Err(err) => {
                return PreviewData {
                    error: Some(err.to_string()),
                    ..Default::default()
                };
            }
        },
        InputEncoding::Fixed(enc) => enc,
    };

    let mut data = PreviewData {
        detected_encoding: Some(resolved_encoding),
        ..Default::default()
    };

    // 1. Collect head preview lines (up to `max_preview_lines`)
    for (file_idx, path) in queue.iter().enumerate() {
        if data.lines.len() >= max_preview_lines {
            break;
        }
        let mut reader = match open_decoded_file(path, resolved_encoding) {
            Ok(r) => r,
            Err(err) => {
                data.error = Some(err.to_string());
                break;
            }
        };

        let mut line = String::new();
        let mut line_no = 0usize;
        while data.lines.len() < max_preview_lines {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    line_no += 1;
                    if file_idx > 0 && line_no <= header_rows {
                        continue;
                    }
                    let clean = line.trim_end_matches(&['\r', '\n'][..]).to_string();
                    data.lines.push(clean);
                }
                Err(err) => {
                    data.error = Some(format!("Read error in {}: {err}", path.display()));
                    break;
                }
            }
        }
    }

    // 2. Check header consistency across files when header_rows > 0
    if header_rows > 0
        && queue.len() > 1
        && let Ok(baseline) = read_head_lines(&queue[0], resolved_encoding, header_rows)
    {
        for path in &queue[1..] {
            if let Ok(other) = read_head_lines(path, resolved_encoding, header_rows)
                && other != baseline
            {
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                data.mismatched_paths.insert(path.clone());
                data.mismatches.push(HeaderMismatch {
                    file_name,
                    expected: baseline.join(" / "),
                    actual: other.join(" / "),
                });
            }
        }
    }

    data
}

fn read_head_lines(
    path: &Path,
    encoding: ConcreteEncoding,
    count: usize,
) -> Result<Vec<String>, String> {
    let mut reader = open_decoded_file(path, encoding).map_err(|e| e.to_string())?;
    let mut lines = Vec::with_capacity(count);
    let mut buf = String::new();
    for _ in 0..count {
        buf.clear();
        match reader.read_line(&mut buf) {
            Ok(0) => break,
            Ok(_) => lines.push(buf.trim_end_matches(&['\r', '\n'][..]).to_string()),
            Err(err) => return Err(err.to_string()),
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn preview_should_skip_headers_and_detect_mismatch() {
        let mut f1 = NamedTempFile::new().unwrap();
        let mut f2 = NamedTempFile::new().unwrap();
        let mut f3 = NamedTempFile::new().unwrap();

        writeln!(f1, "id,name").unwrap();
        writeln!(f1, "1,apple").unwrap();
        writeln!(f2, "id,name").unwrap();
        writeln!(f2, "2,banana").unwrap();
        writeln!(f3, "id,title").unwrap();
        writeln!(f3, "3,cherry").unwrap();

        let queue = vec![
            f1.path().to_path_buf(),
            f2.path().to_path_buf(),
            f3.path().to_path_buf(),
        ];

        let preview = generate_preview(&queue, 1, InputEncoding::Auto, 20);
        assert_eq!(
            preview.lines,
            vec!["id,name", "1,apple", "2,banana", "3,cherry"]
        );
        assert_eq!(preview.mismatches.len(), 1);
        assert!(preview.mismatched_paths.contains(f3.path()));
    }
}
