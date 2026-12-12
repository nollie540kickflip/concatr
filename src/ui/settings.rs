use std::env;
use std::path::Path;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem};

use crate::app::{App, EditTarget, FocusPane, SettingsField};
use crate::theme;

const LABEL_COL_WIDTH: usize = 16;

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == FocusPane::Settings;
    let block = theme::pane_block(" 3. Settings ", focused);

    // Inner width minus borders (2) and label column
    let value_max_width = (area.width as usize)
        .saturating_sub(2 + LABEL_COL_WIDTH)
        .max(8);

    let detected = app.preview.detected_encoding;
    let effective_in = Some(app.resolved_input_encoding());

    let items: Vec<ListItem> = SettingsField::ALL
        .iter()
        .map(|&field| {
            let (label, value, is_editing) = match field {
                SettingsField::FilterPreset => (
                    "Filter Preset",
                    format!("◀ {} ▶", app.filter.preset.label()),
                    false,
                ),
                SettingsField::CustomExt => (
                    "Custom Ext",
                    truncate_left(&app.filter.custom_input, value_max_width),
                    app.editing
                        .as_ref()
                        .is_some_and(|e| e.target == EditTarget::CustomExt),
                ),
                SettingsField::HeaderRows => {
                    let editing = app
                        .editing
                        .as_ref()
                        .filter(|e| e.target == EditTarget::HeaderRows);
                    match editing {
                        Some(edit) => ("Header Rows", format!("{}▏", edit.buffer), true),
                        None => (
                            "Header Rows",
                            if app.header_rows == 0 {
                                "◀ 0 (none) ▶".to_string()
                            } else {
                                format!("◀ {} row(s) ▶", app.header_rows)
                            },
                            false,
                        ),
                    }
                }
                SettingsField::InputEncoding => (
                    "Input Enc",
                    format!("◀ {} ▶", app.input_encoding.display_with_detected(detected)),
                    false,
                ),
                SettingsField::OutputEncoding => (
                    "Output Enc",
                    format!(
                        "◀ {} ▶",
                        app.output_encoding.display_with_input(effective_in)
                    ),
                    false,
                ),
                SettingsField::Newline => {
                    ("Newline", format!("◀ {} ▶", app.newline.label()), false)
                }
                SettingsField::OutputPath => (
                    "Output Path",
                    format_display_path(&app.output_path, &app.current_dir, value_max_width),
                    app.editing
                        .as_ref()
                        .is_some_and(|e| e.target == EditTarget::OutputPath),
                ),
            };

            let value_style = if is_editing {
                Style::new()
                    .fg(theme::ACCENT_YELLOW)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(theme::ACCENT_CYAN)
            };

            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:<14} ", label), Style::new().fg(theme::FG_MUTED)),
                Span::styled(value, value_style),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selected_style(focused));

    frame.render_stateful_widget(list, area, &mut app.settings_state);
}

/// Shortens a path relative to `current_dir` (`./...`) or `$HOME` (`~/...`),
/// then left-truncates with `…` so the trailing filename always stays visible.
pub fn format_display_path(raw: &str, current_dir: &Path, max_width: usize) -> String {
    let path = Path::new(raw);
    let shortened = if let Ok(rel) = path.strip_prefix(current_dir) {
        if rel.as_os_str().is_empty() {
            ".".to_string()
        } else {
            format!("./{}", rel.display())
        }
    } else if let Some(home) = env::var_os("HOME")
        && let Ok(rel) = path.strip_prefix(Path::new(&home))
    {
        if rel.as_os_str().is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rel.display())
        }
    } else {
        raw.to_string()
    };

    truncate_left(&shortened, max_width)
}

/// Truncates from the left with `…` when display width exceeds `max_width`,
/// preserving the right-hand tail (e.g. filename or active edit cursor).
pub fn truncate_left(text: &str, max_width: usize) -> String {
    if display_width(text) <= max_width {
        return text.to_string();
    }
    if max_width <= 1 {
        return "…".to_string();
    }

    let budget = max_width - 1; // Reserve 1 column for `…`
    let mut kept = Vec::new();
    let mut used = 0usize;

    for ch in text.chars().rev() {
        let w = char_display_width(ch);
        if used + w > budget {
            break;
        }
        used += w;
        kept.push(ch);
    }

    kept.reverse();
    let mut out = String::with_capacity(kept.len() + 3);
    out.push('…');
    for ch in kept {
        out.push(ch);
    }
    out
}

fn display_width(text: &str) -> usize {
    text.chars().map(char_display_width).sum()
}

fn char_display_width(ch: char) -> usize {
    if ch.is_ascii() || ch == '…' || ch == '▏' {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_display_path_should_shorten_relative_to_current_dir() {
        let cur = Path::new("/Users/ryuta/Desktop/rust/concatr");
        let out = format_display_path("/Users/ryuta/Desktop/rust/concatr/merged.csv", cur, 20);
        assert_eq!(out, "./merged.csv");
    }

    #[test]
    fn truncate_left_should_preserve_trailing_filename() {
        let out = truncate_left("/very/long/directory/path/merged.csv", 17);
        assert_eq!(out, "…/path/merged.csv");
    }

    #[test]
    fn truncate_left_should_handle_wide_japanese_characters() {
        let out = truncate_left("/data/売上データ_2026.csv", 14);
        assert!(out.starts_with('…'));
        assert!(out.ends_with("2026.csv"));
        assert!(display_width(&out) <= 14);
    }
}
