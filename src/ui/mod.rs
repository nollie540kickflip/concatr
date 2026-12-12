mod browser;
mod footer;
mod header;
mod popup;
mod preview;
mod queue;
mod settings;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::widgets::Block;

use crate::app::App;
use crate::theme;

/// Renders the full 4-pane Tokyo Night layout plus any active modal overlay.
pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    // Fill terminal background with Tokyo Night `bg.terminal`
    frame.render_widget(Block::new().style(theme::base_style()), area);

    let [header_area, body_area, footer_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);

    header::render(frame, app, header_area);

    // 4-pane layout:
    // Left (32%): File Browser
    // Right (68%): Top (50%: Queue | Settings) + Bottom (50%: Preview)
    let [browser_area, right_area] =
        Layout::horizontal([Constraint::Percentage(32), Constraint::Percentage(68)])
            .spacing(1)
            .areas(body_area);

    let [top_right_area, preview_area] =
        Layout::vertical([Constraint::Percentage(52), Constraint::Percentage(48)])
            .areas(right_area);

    let [queue_area, settings_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .spacing(1)
            .areas(top_right_area);

    app.areas.browser = browser_area;
    app.areas.queue = queue_area;
    app.areas.settings = settings_area;
    app.areas.preview = preview_area;
    app.areas.popup = None;

    browser::render(frame, app, browser_area);
    queue::render(frame, app, queue_area);
    settings::render(frame, app, settings_area);
    preview::render(frame, app, preview_area);
    footer::render(frame, app, footer_area);

    if let Some(popup_state) = app.popup.clone() {
        app.areas.popup = Some(popup::render(frame, &popup_state, area));
    } else if let Some(edit_state) = app.editing.clone()
        && matches!(
            edit_state.target,
            crate::app::EditTarget::OutputPath | crate::app::EditTarget::CustomExt
        )
    {
        app.areas.popup = Some(popup::render_edit_modal(frame, &edit_state, area));
    }
}
