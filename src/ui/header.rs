use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::core::format_bytes;
use crate::theme;

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let [left_area, right_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(40)]).areas(area);

    let left_line = Line::from(vec![
        Span::styled(
            " ◈ concatr ",
            Style::new()
                .fg(theme::ACCENT_BLUE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::new().fg(theme::BORDER_DEFAULT)),
        Span::styled(
            app.current_dir.display().to_string(),
            Style::new().fg(theme::FG_SECONDARY),
        ),
    ]);

    let right_text = if let Some(msg) = &app.status_message {
        Line::from(Span::styled(
            format!("{msg} "),
            Style::new().fg(theme::ACCENT_CYAN),
        ))
    } else {
        let count = app.queue.len();
        let bytes = format_bytes(app.total_queue_bytes());
        let warn_span = if !app.preview.mismatches.is_empty() {
            Span::styled(
                format!("⚠ {} mismatch  ", app.preview.mismatches.len()),
                Style::new()
                    .fg(theme::ACCENT_YELLOW)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("")
        };
        Line::from(vec![
            warn_span,
            Span::styled(
                format!("Queue: {count} ({bytes}) "),
                Style::new().fg(theme::ACCENT_GREEN),
            ),
        ])
    };

    frame.render_widget(
        Paragraph::new(left_line).style(theme::titlebar_style()),
        left_area,
    );
    frame.render_widget(
        Paragraph::new(right_text)
            .right_aligned()
            .style(theme::titlebar_style()),
        right_area,
    );
}
