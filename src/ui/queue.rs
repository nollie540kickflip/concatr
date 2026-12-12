use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph};

use crate::app::{App, FocusPane};
use crate::core::format_bytes;
use crate::theme;

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == FocusPane::Queue;
    let title = format!(" 2. Merge Queue ({}) ", app.queue.len());
    let block = theme::pane_block(title, focused);

    if app.queue.is_empty() {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "  ∅ No files queued",
                Style::new().fg(theme::FG_MUTED),
            )),
            Line::from(Span::styled(
                "  Select files with [Space] or [a] in Browser",
                Style::new().fg(theme::FG_MUTED),
            )),
        ])
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = app
        .queue
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let name = item
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| item.path.display().to_string());
            let has_mismatch = app.preview.mismatched_paths.contains(&item.path);

            let mut spans = vec![
                Span::styled(format!(" {:>2}. ", i + 1), Style::new().fg(theme::FG_MUTED)),
                Span::styled(name, Style::new().fg(theme::FG_PRIMARY)),
            ];

            if has_mismatch {
                spans.push(Span::styled(" ⚠", Style::new().fg(theme::ACCENT_YELLOW)));
            }

            spans.push(Span::styled(
                format!("  {}", format_bytes(item.size)),
                Style::new().fg(theme::FG_MUTED),
            ));

            ListItem::new(Line::from(spans))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selected_style(focused));

    frame.render_stateful_widget(list, area, &mut app.queue_state);
}
