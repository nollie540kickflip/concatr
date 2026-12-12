use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph};

use crate::app::{App, FocusPane};
use crate::core::format_bytes;
use crate::theme;

pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == FocusPane::Browser;
    let title = Line::from(vec![
        Span::raw(" 1. File Browser "),
        Span::styled(
            format!("[{}] ", app.filter.display()),
            Style::new().fg(theme::ACCENT_PURPLE),
        ),
    ]);
    let block = theme::pane_block(title, focused);

    if app.entries.is_empty() {
        let empty = Paragraph::new(Line::from(Span::styled(
            "∅ No matching files in this directory",
            Style::new().fg(theme::FG_MUTED),
        )))
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = app
        .entries
        .iter()
        .map(|entry| {
            if entry.is_parent {
                ListItem::new(Line::from(vec![
                    Span::styled("  ↩ ", Style::new().fg(theme::FG_MUTED)),
                    Span::styled("..", Style::new().fg(theme::FG_MUTED)),
                ]))
            } else if entry.is_dir {
                ListItem::new(Line::from(vec![
                    Span::styled("  ▸ ", Style::new().fg(theme::ACCENT_PURPLE)),
                    Span::styled(
                        format!("{}/", entry.name),
                        Style::new().fg(theme::ACCENT_PURPLE),
                    ),
                ]))
            } else {
                let queued = app.queued_set.contains(&entry.path);
                let mark = if queued {
                    Span::styled(" [✓] ", Style::new().fg(theme::ACCENT_GREEN))
                } else {
                    Span::styled(" [ ] ", Style::new().fg(theme::FG_MUTED))
                };
                let name_color = if queued {
                    theme::FG_PRIMARY
                } else {
                    theme::FG_SECONDARY
                };
                ListItem::new(Line::from(vec![
                    mark,
                    Span::styled(entry.name.clone(), Style::new().fg(name_color)),
                    Span::styled(
                        format!("  {}", format_bytes(entry.size)),
                        Style::new().fg(theme::FG_MUTED),
                    ),
                ]))
            }
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(theme::selected_style(focused));

    frame.render_stateful_widget(list, area, &mut app.browser_state);
}
