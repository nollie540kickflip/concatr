use std::borrow::Cow;
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::Path;

use chardetng::EncodingDetector;
use encoding_rs::{EUC_JP, Encoding, SHIFT_JIS, UTF_8};
use encoding_rs_io::{DecodeReaderBytes, DecodeReaderBytesBuilder};

use crate::core::CoreError;

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
const DETECT_SAMPLE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcreteEncoding {
    Utf8,
    Utf8Bom,
    ShiftJis,
    EucJp,
}

impl ConcreteEncoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 (BOM)",
            Self::ShiftJis => "Shift_JIS",
            Self::EucJp => "EUC-JP",
        }
    }

    pub fn as_rs_encoding(self) -> &'static Encoding {
        match self {
            Self::Utf8 | Self::Utf8Bom => UTF_8,
            Self::ShiftJis => SHIFT_JIS,
            Self::EucJp => EUC_JP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputEncoding {
    #[default]
    Auto,
    Fixed(ConcreteEncoding),
}

impl InputEncoding {
    const ALL: [Self; 4] = [
        Self::Auto,
        Self::Fixed(ConcreteEncoding::Utf8),
        Self::Fixed(ConcreteEncoding::ShiftJis),
        Self::Fixed(ConcreteEncoding::EucJp),
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn display_with_detected(self, detected: Option<ConcreteEncoding>) -> String {
        match self {
            Self::Auto => match detected {
                Some(enc) => format!("Auto ({})", enc.label()),
                None => "Auto".to_string(),
            },
            Self::Fixed(enc) => enc.label().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputEncoding {
    #[default]
    SameAsInput,
    Fixed(ConcreteEncoding),
}

impl OutputEncoding {
    const ALL: [Self; 5] = [
        Self::SameAsInput,
        Self::Fixed(ConcreteEncoding::Utf8),
        Self::Fixed(ConcreteEncoding::Utf8Bom),
        Self::Fixed(ConcreteEncoding::ShiftJis),
        Self::Fixed(ConcreteEncoding::EucJp),
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn resolve(self, input_encoding: ConcreteEncoding) -> ConcreteEncoding {
        match self {
            Self::SameAsInput => input_encoding,
            Self::Fixed(enc) => enc,
        }
    }

    pub fn display_with_input(self, input_encoding: Option<ConcreteEncoding>) -> String {
        match self {
            Self::SameAsInput => match input_encoding {
                Some(enc) => format!("Same ({})", enc.label()),
                None => "Same as Input".to_string(),
            },
            Self::Fixed(enc) => enc.label().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NewlineMode {
    #[default]
    Lf,
    CrLf,
}

impl NewlineMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Lf => Self::CrLf,
            Self::CrLf => Self::Lf,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF (\\n)",
            Self::CrLf => "CRLF (\\r\\n)",
        }
    }

    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Lf => b"\n",
            Self::CrLf => b"\r\n",
        }
    }
}

/// Detects the character encoding of a file by inspecting up to 64 KB.
pub fn detect_encoding(path: &Path) -> Result<ConcreteEncoding, CoreError> {
    let mut file = File::open(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let mut buf = vec![0u8; DETECT_SAMPLE_BYTES];
    let n = file.read(&mut buf).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let sample = &buf[..n];

    if sample.starts_with(UTF8_BOM) {
        return Ok(ConcreteEncoding::Utf8Bom);
    }

    let mut detector = EncodingDetector::new();
    let is_last = n < DETECT_SAMPLE_BYTES;
    detector.feed(sample, is_last);
    // Provide `.jp` TLD hint so short Japanese Shift_JIS / EUC-JP samples are identified accurately.
    let detected = detector.guess(Some(b"jp"), true);

    if detected == SHIFT_JIS {
        Ok(ConcreteEncoding::ShiftJis)
    } else if detected == EUC_JP {
        Ok(ConcreteEncoding::EucJp)
    } else {
        Ok(ConcreteEncoding::Utf8)
    }
}

/// Opens a streaming UTF-8 decoded `BufReader` over any `Read` source.
/// BOMs are stripped automatically so subsequent files never inject stray BOMs.
pub fn build_decoded_reader<R: Read>(
    reader: R,
    encoding: ConcreteEncoding,
) -> BufReader<DecodeReaderBytes<R, Vec<u8>>> {
    let decoded = DecodeReaderBytesBuilder::new()
        .encoding(Some(encoding.as_rs_encoding()))
        .bom_sniffing(true)
        .bom_override(true)
        .build(reader);
    BufReader::with_capacity(64 * 1024, decoded)
}

/// Opens a file as a streaming UTF-8 decoded `BufReader`.
pub fn open_decoded_file(
    path: &Path,
    encoding: ConcreteEncoding,
) -> Result<BufReader<DecodeReaderBytes<File, Vec<u8>>>, CoreError> {
    let file = File::open(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(build_decoded_reader(file, encoding))
}

/// Writes a UTF-8 BOM if and only if the target encoding is `Utf8Bom`.
pub fn write_bom_if_needed<W: Write>(writer: &mut W, encoding: ConcreteEncoding) -> io::Result<()> {
    if encoding == ConcreteEncoding::Utf8Bom {
        writer.write_all(UTF8_BOM)?;
    }
    Ok(())
}

/// Encodes a UTF-8 string slice into the target output encoding.
pub fn encode_str<'a>(text: &'a str, encoding: ConcreteEncoding) -> Cow<'a, [u8]> {
    match encoding {
        ConcreteEncoding::Utf8 | ConcreteEncoding::Utf8Bom => Cow::Borrowed(text.as_bytes()),
        ConcreteEncoding::ShiftJis | ConcreteEncoding::EucJp => {
            let (cow, _, _) = encoding.as_rs_encoding().encode(text);
            cow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use tempfile::NamedTempFile;

    #[test]
    fn detect_encoding_should_identify_utf8_bom() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(UTF8_BOM).unwrap();
        tmp.write_all("id,名前\n1,りんご\n".as_bytes()).unwrap();

        let detected = detect_encoding(tmp.path()).unwrap();
        assert_eq!(detected, ConcreteEncoding::Utf8Bom);
    }

    #[test]
    fn detect_encoding_should_identify_shift_jis() {
        let mut tmp = NamedTempFile::new().unwrap();
        let (encoded, _, _) =
            SHIFT_JIS.encode("商品コード,商品名,単価\n1001,りんご,120\n1002,みかん,80\n");
        tmp.write_all(&encoded).unwrap();

        let detected = detect_encoding(tmp.path()).unwrap();
        assert_eq!(detected, ConcreteEncoding::ShiftJis);
    }

    #[test]
    fn open_decoded_file_should_strip_utf8_bom() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(UTF8_BOM).unwrap();
        tmp.write_all(b"header1,header2\n").unwrap();

        let mut reader = open_decoded_file(tmp.path(), ConcreteEncoding::Utf8Bom).unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "header1,header2\n");
    }
}
