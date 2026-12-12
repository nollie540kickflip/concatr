use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::core::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExtensionPreset {
    #[default]
    Csv,
    Tsv,
    Txt,
    All,
    Custom,
}

impl ExtensionPreset {
    const ALL: [Self; 5] = [Self::Csv, Self::Tsv, Self::Txt, Self::All, Self::Custom];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&p| p == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Txt => "txt",
            Self::All => "all (*)",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionFilter {
    pub preset: ExtensionPreset,
    pub custom_input: String,
}

impl Default for ExtensionFilter {
    fn default() -> Self {
        Self {
            preset: ExtensionPreset::Csv,
            custom_input: "csv,tsv".to_string(),
        }
    }
}

impl ExtensionFilter {
    pub fn matches(&self, path: &Path) -> bool {
        if self.preset == ExtensionPreset::All {
            return true;
        }

        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        let ext_lower = ext.to_ascii_lowercase();

        match self.preset {
            ExtensionPreset::Csv => ext_lower == "csv",
            ExtensionPreset::Tsv => ext_lower == "tsv",
            ExtensionPreset::Txt => ext_lower == "txt",
            ExtensionPreset::All => true,
            ExtensionPreset::Custom => {
                let mut has_any = false;
                for token in self.custom_input.split(',') {
                    let clean = token.trim().trim_start_matches('.').to_ascii_lowercase();
                    if clean.is_empty() {
                        continue;
                    }
                    has_any = true;
                    if clean == "*" || clean == ext_lower {
                        return true;
                    }
                }
                // Empty custom filter matches all files to avoid showing nothing unexpectedly.
                !has_any
            }
        }
    }

    pub fn display(&self) -> String {
        match self.preset {
            ExtensionPreset::Custom => {
                if self.custom_input.trim().is_empty() {
                    "custom (*)".to_string()
                } else {
                    format!("custom ({})", self.custom_input.trim())
                }
            }
            preset => preset.label().to_string(),
        }
    }

    pub fn default_extension(&self) -> String {
        match self.preset {
            ExtensionPreset::Csv => "csv".to_string(),
            ExtensionPreset::Tsv => "tsv".to_string(),
            ExtensionPreset::Txt | ExtensionPreset::All => "txt".to_string(),
            ExtensionPreset::Custom => self
                .custom_input
                .split(',')
                .map(|s| s.trim().trim_start_matches('.'))
                .find(|s| !s.is_empty() && *s != "*")
                .unwrap_or("txt")
                .to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DirEntryInfo {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_parent: bool,
    pub size: u64,
}

/// Lists directories and filter-matching files in `dir`.
/// Non-matching files are hidden; directories are always shown for navigation.
pub fn list_directory(
    dir: &Path,
    filter: &ExtensionFilter,
) -> Result<Vec<DirEntryInfo>, CoreError> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    let entries = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();

        if metadata.is_dir() {
            dirs.push(DirEntryInfo {
                path,
                name,
                is_dir: true,
                is_parent: false,
                size: 0,
            });
        } else if metadata.is_file() && filter.matches(&path) {
            files.push(DirEntryInfo {
                path,
                name,
                is_dir: false,
                is_parent: false,
                size: metadata.len(),
            });
        }
    }

    dirs.sort_by_key(|a| a.name.to_lowercase());
    files.sort_by_key(|a| a.name.to_lowercase());

    let mut result = Vec::with_capacity(dirs.len() + files.len() + 1);
    if let Some(parent) = dir.parent() {
        result.push(DirEntryInfo {
            path: parent.to_path_buf(),
            name: "..".to_string(),
            is_dir: true,
            is_parent: true,
            size: 0,
        });
    }
    result.extend(dirs);
    result.extend(files);
    Ok(result)
}

/// Recursively collects all files under `dir` matching `filter` in deterministic order.
pub fn collect_recursive(dir: &Path, filter: &ExtensionFilter) -> Result<Vec<PathBuf>, CoreError> {
    if !dir.is_dir() {
        return Err(CoreError::Io {
            path: dir.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "not a directory"),
        });
    }

    let mut files = Vec::new();
    for entry in WalkDir::new(dir)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() && filter.matches(entry.path()) {
            files.push(entry.into_path());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;

    #[test]
    fn list_directory_should_hide_non_matching_files_and_keep_dirs() {
        let dir = tempdir().unwrap();
        File::create(dir.path().join("a.csv")).unwrap();
        File::create(dir.path().join("b.txt")).unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();

        let filter = ExtensionFilter {
            preset: ExtensionPreset::Csv,
            ..Default::default()
        };
        let entries = list_directory(dir.path(), &filter).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();

        assert!(names.contains(&"sub"));
        assert!(names.contains(&"a.csv"));
        assert!(!names.contains(&"b.txt"));
    }

    #[test]
    fn custom_filter_should_match_multiple_comma_separated_extensions() {
        let filter = ExtensionFilter {
            preset: ExtensionPreset::Custom,
            custom_input: ".csv, tsv , LOG".to_string(),
        };
        assert!(filter.matches(Path::new("data.csv")));
        assert!(filter.matches(Path::new("data.TSV")));
        assert!(filter.matches(Path::new("app.log")));
        assert!(!filter.matches(Path::new("notes.md")));
    }

    #[test]
    fn collect_recursive_should_gather_nested_matching_files() {
        let dir = tempdir().unwrap();
        let nested = dir.path().join("2026/01");
        fs::create_dir_all(&nested).unwrap();
        File::create(dir.path().join("root.csv")).unwrap();
        File::create(nested.join("nested.csv")).unwrap();
        File::create(nested.join("ignore.txt")).unwrap();

        let filter = ExtensionFilter::default();
        let collected = collect_recursive(dir.path(), &filter).unwrap();
        assert_eq!(collected.len(), 2);
    }
}
