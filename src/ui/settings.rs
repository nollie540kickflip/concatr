use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem};

use crate::app::{App, EditTarget, FocusPane, SettingsField};
use crate::theme;

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == FocusPane::Settings;
    let block = theme::pane_block(" 3. Settings ", focused);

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
                SettingsField::CustomExt => {
                    let editing = app
                        .editing
                        .as_ref()
                        .filter(|e| e.target == EditTarget::CustomExt);
                    match editing {
                        Some(edit) => ("Custom Ext", format!("{}▏", edit.buffer), true),
                        None => ("Custom Ext", app.filter.custom_input.clone(), false),
                    }
                }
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
                SettingsField::OutputPath => {
                    let editing = app
                        .editing
                        .as_ref()
                        .filter(|e| e.target == EditTarget::OutputPath);
                    match editing {
                        Some(edit) => ("Output Path", format!("{}▏", edit.buffer), true),
                        None => ("Output Path", app.output_path.clone(), false),
                    }
                }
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
