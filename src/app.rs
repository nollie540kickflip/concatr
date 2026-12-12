use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use ratatui::widgets::ListState;

use crate::core::encoding::{ConcreteEncoding, InputEncoding, NewlineMode, OutputEncoding};
use crate::core::merger::{MergeEvent, MergeRequest, MergeSummary, merge_files};
use crate::core::preview::{PreviewData, generate_preview};
use crate::core::scanner::{
    DirEntryInfo, ExtensionFilter, ExtensionPreset, collect_recursive, list_directory,
};

const MAX_PREVIEW_LINES: usize = 100;
const DOUBLE_CLICK_THRESHOLD: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, Default)]
pub struct UiAreas {
    pub browser: Rect,
    pub queue: Rect,
    pub settings: Rect,
    pub preview: Rect,
    pub popup: Option<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Browser,
    Queue,
    Settings,
    Preview,
}

impl FocusPane {
    pub fn next(self) -> Self {
        match self {
            Self::Browser => Self::Queue,
            Self::Queue => Self::Settings,
            Self::Settings => Self::Preview,
            Self::Preview => Self::Browser,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Browser => Self::Preview,
            Self::Queue => Self::Browser,
            Self::Settings => Self::Queue,
            Self::Preview => Self::Settings,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    FilterPreset,
    CustomExt,
    HeaderRows,
    InputEncoding,
    OutputEncoding,
    Newline,
    OutputPath,
}

impl SettingsField {
    pub const ALL: [Self; 7] = [
        Self::FilterPreset,
        Self::CustomExt,
        Self::HeaderRows,
        Self::InputEncoding,
        Self::OutputEncoding,
        Self::Newline,
        Self::OutputPath,
    ];

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::FilterPreset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTarget {
    CustomExt,
    HeaderRows,
    OutputPath,
}

#[derive(Debug, Clone)]
pub struct EditState {
    pub target: EditTarget,
    pub buffer: String,
}

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub enum PopupState {
    ConfirmOverwrite {
        output_path: PathBuf,
    },
    Merging {
        file_index: usize,
        total_files: usize,
        current_file: String,
        bytes_processed: u64,
        total_bytes: u64,
        started_at: Instant,
    },
    Completed(MergeSummary),
    Error(String),
    Help,
}

pub struct App {
    pub should_quit: bool,
    pub focus: FocusPane,

    // Pane 1: File Browser
    pub current_dir: PathBuf,
    pub entries: Vec<DirEntryInfo>,
    pub browser_state: ListState,

    // Pane 2: Merge Queue
    pub queue: Vec<QueueItem>,
    pub queued_set: HashSet<PathBuf>,
    pub queue_state: ListState,

    // Pane 3: Settings
    pub filter: ExtensionFilter,
    pub header_rows: usize,
    pub input_encoding: InputEncoding,
    pub output_encoding: OutputEncoding,
    pub newline: NewlineMode,
    pub output_path: String,
    pub output_path_customized: bool,
    pub settings_state: ListState,
    pub editing: Option<EditState>,

    // Pane 4: Preview
    pub preview: PreviewData,
    pub preview_scroll: u16,

    // Status & Popups
    pub status_message: Option<String>,
    pub popup: Option<PopupState>,

    // Mouse hit-testing & double-click tracking
    pub areas: UiAreas,
    last_click: Option<(Instant, u16, u16)>,

    // Background merge worker
    merge_rx: Option<Receiver<MergeEvent>>,
    merge_cancel: Option<Arc<AtomicBool>>,
}

impl App {
    pub fn new(initial_dir: PathBuf) -> Self {
        let canonical_dir = fs::canonicalize(&initial_dir).unwrap_or(initial_dir);
        let filter = ExtensionFilter::default();
        let default_out = canonical_dir
            .join(format!("merged.{}", filter.default_extension()))
            .to_string_lossy()
            .into_owned();

        let mut settings_state = ListState::default();
        settings_state.select(Some(0));

        let mut app = Self {
            should_quit: false,
            focus: FocusPane::Browser,
            current_dir: canonical_dir,
            entries: Vec::new(),
            browser_state: ListState::default(),
            queue: Vec::new(),
            queued_set: HashSet::new(),
            queue_state: ListState::default(),
            filter,
            header_rows: 1,
            input_encoding: InputEncoding::Auto,
            output_encoding: OutputEncoding::SameAsInput,
            newline: NewlineMode::Lf,
            output_path: default_out,
            output_path_customized: false,
            settings_state,
            editing: None,
            preview: PreviewData::default(),
            preview_scroll: 0,
            status_message: None,
            popup: None,
            areas: UiAreas::default(),
            last_click: None,
            merge_rx: None,
            merge_cancel: None,
        };
        app.refresh_directory();
        app
    }

    pub fn total_queue_bytes(&self) -> u64 {
        self.queue.iter().map(|item| item.size).sum()
    }

    /// Registers a left-click at `(col, row)` and returns `true` if it qualifies as a double-click.
    pub fn register_click(&mut self, col: u16, row: u16) -> bool {
        let now = Instant::now();
        let is_double = self
            .last_click
            .is_some_and(|(prev_time, prev_col, prev_row)| {
                prev_col == col
                    && prev_row == row
                    && now.duration_since(prev_time) <= DOUBLE_CLICK_THRESHOLD
            });
        if is_double {
            // Reset so a rapid triple-click does not fire a second double-click immediately.
            self.last_click = None;
        } else {
            self.last_click = Some((now, col, row));
        }
        is_double
    }

    pub fn resolved_input_encoding(&self) -> ConcreteEncoding {
        match self.input_encoding {
            InputEncoding::Auto => self
                .preview
                .detected_encoding
                .unwrap_or(ConcreteEncoding::Utf8),
            InputEncoding::Fixed(enc) => enc,
        }
    }

    pub fn refresh_directory(&mut self) {
        match list_directory(&self.current_dir, &self.filter) {
            Ok(entries) => {
                self.entries = entries;
                if self.entries.is_empty() {
                    self.browser_state.select(None);
                } else {
                    let prev = self.browser_state.selected().unwrap_or(0);
                    self.browser_state
                        .select(Some(prev.min(self.entries.len() - 1)));
                }
            }
            Err(err) => {
                self.status_message = Some(format!("Failed to read directory: {err}"));
            }
        }
    }

    pub fn refresh_preview(&mut self) {
        let paths: Vec<PathBuf> = self.queue.iter().map(|q| q.path.clone()).collect();
        self.preview = generate_preview(
            &paths,
            self.header_rows,
            self.input_encoding,
            MAX_PREVIEW_LINES,
        );
        self.preview_scroll = 0;
    }

    fn update_default_output_ext(&mut self) {
        if self.output_path_customized {
            return;
        }
        let parent = PathBuf::from(&self.output_path)
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.current_dir.clone());
        self.output_path = parent
            .join(format!("merged.{}", self.filter.default_extension()))
            .to_string_lossy()
            .into_owned();
    }

    // --- Browser Actions ---

    pub fn browser_move(&mut self, delta: isize) {
        move_list_selection(&mut self.browser_state, self.entries.len(), delta);
    }

    pub fn browser_open_or_toggle(&mut self) {
        let Some(idx) = self.browser_state.selected() else {
            return;
        };
        let Some(entry) = self.entries.get(idx).cloned() else {
            return;
        };

        if entry.is_dir {
            self.current_dir = entry.path;
            self.browser_state.select(Some(0));
            self.refresh_directory();
        } else {
            self.toggle_queue_file(entry.path, entry.size);
        }
    }

    pub fn browser_toggle_selected(&mut self) {
        let Some(idx) = self.browser_state.selected() else {
            return;
        };
        let Some(entry) = self.entries.get(idx).cloned() else {
            return;
        };
        if !entry.is_dir {
            self.toggle_queue_file(entry.path, entry.size);
        }
    }

    pub fn browser_go_parent(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.browser_state.select(Some(0));
            self.refresh_directory();
        }
    }

    pub fn browser_add_recursive(&mut self) {
        let target_dir = self
            .browser_state
            .selected()
            .and_then(|idx| self.entries.get(idx))
            .filter(|e| e.is_dir && !e.is_parent)
            .map(|e| e.path.clone())
            .unwrap_or_else(|| self.current_dir.clone());

        match collect_recursive(&target_dir, &self.filter) {
            Ok(paths) => {
                let mut added = 0usize;
                for path in paths {
                    if self.queued_set.insert(path.clone()) {
                        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                        self.queue.push(QueueItem { path, size });
                        added += 1;
                    }
                }
                if !self.queue.is_empty() && self.queue_state.selected().is_none() {
                    self.queue_state.select(Some(0));
                }
                self.status_message = Some(format!(
                    "Recursively added {added} file(s) from {}",
                    target_dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| target_dir.display().to_string())
                ));
                if added > 0 {
                    self.refresh_preview();
                }
            }
            Err(err) => {
                self.status_message = Some(format!("Recursive scan failed: {err}"));
            }
        }
    }

    fn toggle_queue_file(&mut self, path: PathBuf, size: u64) {
        if self.queued_set.contains(&path) {
            self.queued_set.remove(&path);
            self.queue.retain(|item| item.path != path);
            if self.queue.is_empty() {
                self.queue_state.select(None);
            } else if let Some(sel) = self.queue_state.selected() {
                self.queue_state.select(Some(sel.min(self.queue.len() - 1)));
            }
        } else {
            self.queued_set.insert(path.clone());
            self.queue.push(QueueItem { path, size });
            if self.queue_state.selected().is_none() {
                self.queue_state.select(Some(0));
            }
        }
        self.refresh_preview();
    }

    // --- Queue Actions ---

    pub fn queue_move(&mut self, delta: isize) {
        move_list_selection(&mut self.queue_state, self.queue.len(), delta);
    }

    pub fn queue_reorder(&mut self, delta: isize) {
        let Some(idx) = self.queue_state.selected() else {
            return;
        };
        if self.queue.len() < 2 {
            return;
        }
        let target = idx as isize + delta;
        if target < 0 || target >= self.queue.len() as isize {
            return;
        }
        let target = target as usize;
        self.queue.swap(idx, target);
        self.queue_state.select(Some(target));
        self.refresh_preview();
    }

    pub fn queue_remove_selected(&mut self) {
        let Some(idx) = self.queue_state.selected() else {
            return;
        };
        if idx < self.queue.len() {
            let removed = self.queue.remove(idx);
            self.queued_set.remove(&removed.path);
            if self.queue.is_empty() {
                self.queue_state.select(None);
            } else {
                self.queue_state.select(Some(idx.min(self.queue.len() - 1)));
            }
            self.refresh_preview();
        }
    }

    pub fn queue_clear(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        self.queue.clear();
        self.queued_set.clear();
        self.queue_state.select(None);
        self.status_message = Some("Merge queue cleared".to_string());
        self.refresh_preview();
    }

    // --- Settings Actions ---

    pub fn settings_move(&mut self, delta: isize) {
        move_list_selection(&mut self.settings_state, SettingsField::ALL.len(), delta);
    }

    pub fn settings_adjust(&mut self, forward: bool) {
        let field = SettingsField::from_index(self.settings_state.selected().unwrap_or(0));
        match field {
            SettingsField::FilterPreset => {
                self.filter.preset = if forward {
                    self.filter.preset.next()
                } else {
                    self.filter.preset.prev()
                };
                self.update_default_output_ext();
                self.refresh_directory();
            }
            SettingsField::HeaderRows => {
                if forward {
                    self.header_rows = self.header_rows.saturating_add(1).min(999);
                } else {
                    self.header_rows = self.header_rows.saturating_sub(1);
                }
                self.refresh_preview();
            }
            SettingsField::InputEncoding => {
                self.input_encoding = if forward {
                    self.input_encoding.next()
                } else {
                    self.input_encoding.prev()
                };
                self.refresh_preview();
            }
            SettingsField::OutputEncoding => {
                self.output_encoding = if forward {
                    self.output_encoding.next()
                } else {
                    self.output_encoding.prev()
                };
            }
            SettingsField::Newline => {
                self.newline = self.newline.toggle();
            }
            SettingsField::CustomExt | SettingsField::OutputPath => {
                self.settings_start_edit();
            }
        }
    }

    pub fn settings_start_edit(&mut self) {
        let field = SettingsField::from_index(self.settings_state.selected().unwrap_or(0));
        match field {
            SettingsField::CustomExt => {
                self.editing = Some(EditState {
                    target: EditTarget::CustomExt,
                    buffer: self.filter.custom_input.clone(),
                });
            }
            SettingsField::HeaderRows => {
                self.editing = Some(EditState {
                    target: EditTarget::HeaderRows,
                    buffer: self.header_rows.to_string(),
                });
            }
            SettingsField::OutputPath => {
                self.editing = Some(EditState {
                    target: EditTarget::OutputPath,
                    buffer: self.output_path.clone(),
                });
            }
            _ => self.settings_adjust(true),
        }
    }

    pub fn commit_edit(&mut self) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        match edit.target {
            EditTarget::CustomExt => {
                self.filter.custom_input = edit.buffer;
                self.filter.preset = ExtensionPreset::Custom;
                self.update_default_output_ext();
                self.refresh_directory();
            }
            EditTarget::HeaderRows => {
                if let Ok(rows) = edit.buffer.trim().parse::<usize>() {
                    self.header_rows = rows.min(999);
                    self.refresh_preview();
                } else {
                    self.status_message = Some("Header rows must be a valid integer".to_string());
                }
            }
            EditTarget::OutputPath => {
                let trimmed = edit.buffer.trim();
                if !trimmed.is_empty() {
                    self.output_path = trimmed.to_string();
                    self.output_path_customized = true;
                }
            }
        }
    }

    // --- Preview Actions ---

    pub fn preview_scroll_by(&mut self, delta: isize) {
        let max_scroll = self.preview.lines.len().saturating_sub(1) as u16;
        if delta >= 0 {
            self.preview_scroll = self
                .preview_scroll
                .saturating_add(delta as u16)
                .min(max_scroll);
        } else {
            self.preview_scroll = self
                .preview_scroll
                .saturating_sub(delta.unsigned_abs() as u16);
        }
    }

    // --- Merge Execution ---

    pub fn request_merge(&mut self) {
        if self.queue.is_empty() {
            self.popup = Some(PopupState::Error(
                "Merge queue is empty. Select files in File Browser first.".to_string(),
            ));
            return;
        }
        let out_path = PathBuf::from(self.output_path.trim());
        if out_path.as_os_str().is_empty() {
            self.popup = Some(PopupState::Error(
                "Output path cannot be empty.".to_string(),
            ));
            return;
        }

        if out_path.exists() {
            self.popup = Some(PopupState::ConfirmOverwrite {
                output_path: out_path,
            });
        } else {
            self.start_merge(out_path);
        }
    }

    pub fn start_merge(&mut self, output_path: PathBuf) {
        let input_encoding = self.resolved_input_encoding();
        let output_encoding = self.output_encoding.resolve(input_encoding);
        let total_files = self.queue.len();
        let total_bytes = self.total_queue_bytes();
        let first_file = self
            .queue
            .first()
            .and_then(|q| q.path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        let req = MergeRequest {
            files: self.queue.iter().map(|q| q.path.clone()).collect(),
            output_path,
            header_rows: self.header_rows,
            input_encoding,
            output_encoding,
            newline: self.newline,
        };

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);

        thread::spawn(move || {
            let outcome = merge_files(&req, &cancel_worker, |event| {
                let _ = tx.send(event);
            });
            match outcome {
                Ok(summary) => {
                    let _ = tx.send(MergeEvent::Completed(summary));
                }
                Err(crate::core::CoreError::Cancelled) => {
                    let _ = tx.send(MergeEvent::Cancelled);
                }
                Err(err) => {
                    let _ = tx.send(MergeEvent::Error(err.to_string()));
                }
            }
        });

        self.merge_rx = Some(rx);
        self.merge_cancel = Some(cancel);
        self.popup = Some(PopupState::Merging {
            file_index: 0,
            total_files,
            current_file: first_file,
            bytes_processed: 0,
            total_bytes,
            started_at: Instant::now(),
        });
    }

    pub fn cancel_merge(&mut self) {
        if let Some(cancel) = &self.merge_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn poll_merge_events(&mut self) {
        let Some(rx) = &self.merge_rx else {
            return;
        };

        let mut finished = false;
        let mut should_refresh_dir = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                MergeEvent::Progress {
                    file_index,
                    total_files,
                    current_file,
                    bytes_processed,
                    total_bytes,
                } => {
                    let started_at = match &self.popup {
                        Some(PopupState::Merging { started_at, .. }) => *started_at,
                        _ => Instant::now(),
                    };
                    self.popup = Some(PopupState::Merging {
                        file_index,
                        total_files,
                        current_file,
                        bytes_processed,
                        total_bytes,
                        started_at,
                    });
                }
                MergeEvent::Completed(summary) => {
                    self.popup = Some(PopupState::Completed(summary));
                    should_refresh_dir = true;
                    finished = true;
                }
                MergeEvent::Cancelled => {
                    self.popup = None;
                    self.status_message = Some("Merge cancelled".to_string());
                    finished = true;
                }
                MergeEvent::Error(msg) => {
                    self.popup = Some(PopupState::Error(msg));
                    finished = true;
                }
            }
        }

        if finished {
            self.merge_rx = None;
            self.merge_cancel = None;
        }
        if should_refresh_dir {
            self.refresh_directory();
        }
    }
}

fn move_list_selection(state: &mut ListState, len: usize, delta: isize) {
    if len == 0 {
        state.select(None);
        return;
    }
    let current = state.selected().unwrap_or(0) as isize;
    let next = (current + delta).clamp(0, (len - 1) as isize) as usize;
    state.select(Some(next));
}
