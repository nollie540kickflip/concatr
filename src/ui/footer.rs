use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{App, FocusPane};
use crate::theme;

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let hints: Vec<(&str, &str)> = if app.editing.is_some() {
        vec![("Enter", "Confirm"), ("Esc", "Cancel")]
    } else {
        let mut h = vec![("1-4/Tab", "Pane")];
        match app.focus {
            FocusPane::Browser => {
                h.extend([
                    ("j/k", "Move"),
                    ("Enter/Space", "Open/Select"),
                    ("a", "Add Dir Recursively"),
                    ("Bksp", "Parent"),
                ]);
            }
            FocusPane::Queue => {
                h.extend([
                    ("j/k", "Move"),
                    ("J/K", "Reorder"),
                    ("d", "Remove"),
                    ("c", "Clear"),
                ]);
            }
            FocusPane::Settings => {
                h.extend([("j/k", "Move"), ("h/l", "Change"), ("Enter", "Edit")]);
            }
            FocusPane::Preview => {
                h.extend([("j/k", "Scroll"), ("PgUp/Dn", "Page"), ("g", "Top")]);
            }
        }
        h.extend([("m", "Merge"), ("?", "Help"), ("q", "Quit")]);
        h
    };

    let mut spans = Vec::with_capacity(hints.len() * 2 + 1);
    spans.push(Span::raw(" "));
    for (key, desc) in hints {
        spans.push(Span::styled(
            format!("[{key}]"),
            Style::new().fg(theme::ACCENT_CYAN),
        ));
        spans.push(Span::styled(
            format!(" {desc}  "),
            Style::new().fg(theme::FG_MUTED),
        ));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(theme::titlebar_style()),
        area,
    );
}
