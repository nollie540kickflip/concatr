use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Gauge, Paragraph, Wrap};

use crate::app::{EditState, EditTarget, PopupState};
use crate::core::format_bytes;
use crate::theme;
use crate::ui::settings::truncate_left;

pub fn render(frame: &mut Frame, popup: &PopupState, area: Rect) -> Rect {
    match popup {
        PopupState::ConfirmOverwrite { output_path } => {
            let rect = centered_rect(60, 9, area);
            frame.render_widget(Clear, rect);
            let block = theme::popup_block(" ⚠ Overwrite Existing File? ", theme::ACCENT_YELLOW);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            let content = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  Output file already exists:",
                    Style::new().fg(theme::FG_PRIMARY),
                )),
                Line::from(Span::styled(
                    format!("  {}", output_path.display()),
                    Style::new()
                        .fg(theme::ACCENT_YELLOW)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  [y / Enter]", Style::new().fg(theme::ACCENT_GREEN)),
                    Span::styled(" Overwrite    ", Style::new().fg(theme::FG_SECONDARY)),
                    Span::styled("[n / Esc]", Style::new().fg(theme::ACCENT_RED)),
                    Span::styled(" Cancel", Style::new().fg(theme::FG_SECONDARY)),
                ]),
            ])
            .wrap(Wrap { trim: false });
            frame.render_widget(content, inner);
            rect
        }
        PopupState::Merging {
            file_index,
            total_files,
            current_file,
            bytes_processed,
            total_bytes,
            started_at,
        } => {
            let rect = centered_rect(64, 10, area);
            frame.render_widget(Clear, rect);
            let block = theme::popup_block(" Merging Files... ", theme::ACCENT_BLUE);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            let [info_area, gauge_area, hint_area] = Layout::vertical([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(2),
            ])
            .areas(inner);

            let elapsed = started_at.elapsed().as_secs_f32();
            let info = Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("  File: ", Style::new().fg(theme::FG_MUTED)),
                    Span::styled(
                        format!("{} ({}/{})", current_file, file_index + 1, total_files),
                        Style::new().fg(theme::FG_PRIMARY),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("  Data: ", Style::new().fg(theme::FG_MUTED)),
                    Span::styled(
                        format!(
                            "{} / {}   │   Elapsed: {:.1}s",
                            format_bytes(*bytes_processed),
                            format_bytes(*total_bytes),
                            elapsed
                        ),
                        Style::new().fg(theme::FG_SECONDARY),
                    ),
                ]),
            ]);
            frame.render_widget(info, info_area);

            let ratio = if *total_bytes > 0 {
                (*bytes_processed as f64 / *total_bytes as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let gauge = Gauge::default()
                .gauge_style(Style::new().fg(theme::ACCENT_GREEN).bg(theme::BG_HIGHLIGHT))
                .ratio(ratio)
                .label(format!("{:.1}%", ratio * 100.0));
            frame.render_widget(gauge, gauge_area);

            let hint = Paragraph::new(Line::from(vec![
                Span::styled("  [Esc]", Style::new().fg(theme::ACCENT_RED)),
                Span::styled(" Cancel merge", Style::new().fg(theme::FG_MUTED)),
            ]));
            frame.render_widget(hint, hint_area);
            rect
        }
        PopupState::Completed(summary) => {
            let rect = centered_rect(64, 10, area);
            frame.render_widget(Clear, rect);
            let block = theme::popup_block(" ✓ Merge Completed ", theme::ACCENT_GREEN);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            let content = Paragraph::new(vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Output: ", Style::new().fg(theme::FG_MUTED)),
                    Span::styled(
                        summary.output_path.display().to_string(),
                        Style::new()
                            .fg(theme::ACCENT_GREEN)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("  Stats : ", Style::new().fg(theme::FG_MUTED)),
                    Span::styled(
                        format!(
                            "{} file(s), {} lines, {}",
                            summary.files_merged,
                            summary.lines_written,
                            format_bytes(summary.bytes_written)
                        ),
                        Style::new().fg(theme::FG_PRIMARY),
                    ),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  [Enter / Esc]", Style::new().fg(theme::ACCENT_CYAN)),
                    Span::styled(" Close", Style::new().fg(theme::FG_SECONDARY)),
                ]),
            ])
            .wrap(Wrap { trim: false });
            frame.render_widget(content, inner);
            rect
        }
        PopupState::Error(msg) => {
            let rect = centered_rect(64, 9, area);
            frame.render_widget(Clear, rect);
            let block = theme::popup_block(" ✗ Error ", theme::ACCENT_RED);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            let content = Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    format!("  {msg}"),
                    Style::new().fg(theme::ACCENT_RED),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  [Enter / Esc]", Style::new().fg(theme::ACCENT_CYAN)),
                    Span::styled(" Close", Style::new().fg(theme::FG_SECONDARY)),
                ]),
            ])
            .wrap(Wrap { trim: false });
            frame.render_widget(content, inner);
            rect
        }
        PopupState::Help => {
            let rect = centered_rect(72, 20, area);
            frame.render_widget(Clear, rect);
            let block = theme::popup_block(" Keybindings Help ", theme::ACCENT_CYAN);
            let inner = block.inner(rect);
            frame.render_widget(block, rect);

            let rows = [
                ("Global", "1-4 / Tab / Shift+Tab : Switch pane"),
                ("", "m / Ctrl+Enter        : Start merge"),
                (
                    "",
                    "?                     : Toggle help   |   q / Ctrl+C : Quit",
                ),
                ("1. Browser", "j/k or ↑/↓            : Move cursor"),
                ("", "Enter / l / →         : Open dir or toggle file"),
                ("", "Space                 : Toggle file in queue"),
                ("", "a                     : Recursively add folder"),
                ("", "Backspace / h / ←     : Parent directory"),
                ("2. Queue", "J/K or Shift+↑/↓      : Reorder files"),
                (
                    "",
                    "d / Del               : Remove file   |   c : Clear all",
                ),
                (
                    "3. Settings",
                    "h/l or ←/→ / Space    : Change option / header rows",
                ),
                (
                    "",
                    "Enter                 : Edit custom ext / rows / output path",
                ),
                ("4. Preview", "j/k / PgUp / PgDn / g : Scroll preview"),
                ("Mouse", "Click / Double-click  : Focus, select, open/edit"),
                ("", "Scroll wheel          : Scroll pane under cursor"),
            ];

            let mut lines: Vec<Line> = rows
                .into_iter()
                .map(|(section, desc)| {
                    Line::from(vec![
                        Span::styled(
                            format!(" {:<12}", section),
                            Style::new()
                                .fg(theme::ACCENT_BLUE)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(desc, Style::new().fg(theme::FG_PRIMARY)),
                    ])
                })
                .collect();
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled(" [Esc / Enter / ?]", Style::new().fg(theme::ACCENT_CYAN)),
                Span::styled(" Close help", Style::new().fg(theme::FG_MUTED)),
            ]));

            frame.render_widget(Paragraph::new(lines), inner);
            rect
        }
    }
}

pub fn render_edit_modal(frame: &mut Frame, edit: &EditState, area: Rect) -> Rect {
    let (title, description) = match edit.target {
        EditTarget::OutputPath => (
            " Edit Output Path ",
            "Enter output file path (relative or absolute):",
        ),
        EditTarget::CustomExt => (
            " Edit Custom Extensions ",
            "Enter comma-separated extensions (e.g. csv,tsv,log):",
        ),
        EditTarget::HeaderRows => (" Edit Header Rows ", "Enter header row count (0-999):"),
    };

    let rect = centered_rect(76, 8, area);
    frame.render_widget(Clear, rect);
    let block = theme::popup_block(title, theme::ACCENT_CYAN);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let input_width = (inner.width as usize).saturating_sub(4).max(10);
    let visible_input = truncate_left(&format!("{}▏", edit.buffer), input_width);

    let [desc_area, input_area, hint_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Length(2),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("  {description}"),
            Style::new().fg(theme::FG_SECONDARY),
        ))),
        desc_area,
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {visible_input} "),
            Style::new()
                .fg(theme::ACCENT_YELLOW)
                .bg(theme::BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        ))),
        input_area,
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  [Enter]", Style::new().fg(theme::ACCENT_GREEN)),
            Span::styled(" Confirm    ", Style::new().fg(theme::FG_SECONDARY)),
            Span::styled("[Esc]", Style::new().fg(theme::ACCENT_RED)),
            Span::styled(" Cancel", Style::new().fg(theme::FG_SECONDARY)),
        ])),
        hint_area,
    );
    rect
}

fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
    let popup_height = height.min(area.height.saturating_sub(2));
    let top_pad = area.height.saturating_sub(popup_height) / 2;

    let [_, vertical_center, _] = Layout::vertical([
        Constraint::Length(top_pad),
        Constraint::Length(popup_height),
        Constraint::Fill(1),
    ])
    .areas(area);

    let [_, center, _] = Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .areas(vertical_center);

    center
}
