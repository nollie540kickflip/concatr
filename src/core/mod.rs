pub mod encoding;
pub mod merger;
pub mod preview;
pub mod scanner;

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error for {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("No input files selected")]
    EmptyQueue,
    #[error("Output path matches an input file: {0}")]
    OutputMatchesInput(PathBuf),
    #[error("Invalid output path: {0}")]
    InvalidOutputPath(PathBuf),
    #[error("Merge cancelled by user")]
    Cancelled,
}

/// Formats a byte count into a human-readable string (e.g. `12.4 MB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
