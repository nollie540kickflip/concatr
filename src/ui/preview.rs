use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, FocusPane};
use crate::theme;

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == FocusPane::Preview;
    let enc_badge = app
        .preview
        .detected_encoding
        .map(|e| format!("[{}] ", e.label()))
        .unwrap_or_default();

    let title = Line::from(vec![
        Span::raw(" 4. Preview (Head) "),
        Span::styled(enc_badge, Style::new().fg(theme::ACCENT_CYAN)),
    ]);
    let block = theme::pane_block(title, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.queue.is_empty() {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "  ∅ Add files to the Merge Queue to preview merged output",
                Style::new().fg(theme::FG_MUTED),
            )),
        ]);
        frame.render_widget(empty, inner);
        return;
    }

    if let Some(err) = &app.preview.error {
        let err_widget = Paragraph::new(Line::from(Span::styled(
            format!("  ✗ Preview error: {err}"),
            Style::new().fg(theme::ACCENT_RED),
        )));
        frame.render_widget(err_widget, inner);
        return;
    }

    let has_warnings = !app.preview.mismatches.is_empty();
    let warning_height = if has_warnings {
        (app.preview.mismatches.len() as u16 + 1).min(4)
    } else {
        0
    };

    let [warn_area, content_area] =
        Layout::vertical([Constraint::Length(warning_height), Constraint::Fill(1)]).areas(inner);

    if has_warnings {
        let mut warn_lines = Vec::with_capacity(app.preview.mismatches.len() + 1);
        warn_lines.push(Line::from(Span::styled(
            format!(
                " ⚠ Header mismatch detected ({} file(s) differ from 1st file):",
                app.preview.mismatches.len()
            ),
            Style::new()
                .fg(theme::ACCENT_YELLOW)
                .add_modifier(Modifier::BOLD),
        )));
        for m in &app.preview.mismatches {
            warn_lines.push(Line::from(vec![
                Span::styled(
                    format!("   • {}: ", m.file_name),
                    Style::new().fg(theme::ACCENT_YELLOW),
                ),
                Span::styled(
                    format!("got \"{}\" (expected \"{}\")", m.actual, m.expected),
                    Style::new().fg(theme::FG_SECONDARY),
                ),
            ]));
        }
        frame.render_widget(
            Paragraph::new(warn_lines).style(Style::new().bg(theme::BG_SURFACE)),
            warn_area,
        );
    }

    let lines: Vec<Line> = app
        .preview
        .lines
        .iter()
        .enumerate()
        .map(|(idx, text)| {
            let is_header = idx < app.header_rows;
            let text_style = if is_header {
                Style::new()
                    .fg(theme::ACCENT_BLUE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(theme::FG_SECONDARY)
            };
            Line::from(vec![
                Span::styled(
                    format!(" {:>3} │ ", idx + 1),
                    Style::new().fg(theme::FG_MUTED),
                ),
                Span::styled(text.as_str(), text_style),
            ])
        })
        .collect();

    let preview = Paragraph::new(lines).scroll((app.preview_scroll, 0));
    frame.render_widget(preview, content_area);
}
