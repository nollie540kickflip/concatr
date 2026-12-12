use std::time::Duration;

use color_eyre::eyre::Result;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use ratatui::layout::{Position, Rect};

use crate::app::{App, EditTarget, FocusPane, PopupState, SettingsField};

const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Polls for terminal events and processes background merge updates.
pub fn handle_events(app: &mut App) -> Result<()> {
    app.poll_merge_events();

    if event::poll(POLL_INTERVAL)? {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => handle_key(app, key),
            Event::Mouse(mouse) => handle_mouse(app, mouse),
            _ => {}
        }
    }

    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent) {
    // Ctrl+C always quits (cancelling any active merge first).
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.cancel_merge();
        app.should_quit = true;
        return;
    }

    // 1. Active popup takes priority
    if let Some(popup) = app.popup.clone() {
        handle_popup_key(app, popup, key);
        return;
    }

    // 2. Inline text editing in Settings
    if app.editing.is_some() {
        handle_edit_key(app, key);
        return;
    }

    // Clear transient status notice on next normal keypress
    app.status_message = None;

    // 3. Global shortcuts
    match (key.code, key.modifiers) {
        (KeyCode::Char('q'), KeyModifiers::NONE) => {
            app.should_quit = true;
            return;
        }
        (KeyCode::Char('?'), _) => {
            app.popup = Some(PopupState::Help);
            return;
        }
        (KeyCode::Tab, KeyModifiers::NONE) => {
            app.focus = app.focus.next();
            return;
        }
        (KeyCode::BackTab, _) => {
            app.focus = app.focus.prev();
            return;
        }
        (KeyCode::Char('1'), KeyModifiers::NONE) => {
            app.focus = FocusPane::Browser;
            return;
        }
        (KeyCode::Char('2'), KeyModifiers::NONE) => {
            app.focus = FocusPane::Queue;
            return;
        }
        (KeyCode::Char('3'), KeyModifiers::NONE) => {
            app.focus = FocusPane::Settings;
            return;
        }
        (KeyCode::Char('4'), KeyModifiers::NONE) => {
            app.focus = FocusPane::Preview;
            return;
        }
        (KeyCode::Char('m'), KeyModifiers::NONE) | (KeyCode::Enter, KeyModifiers::CONTROL) => {
            app.request_merge();
            return;
        }
        _ => {}
    }

    // 4. Pane-specific shortcuts
    match app.focus {
        FocusPane::Browser => handle_browser_key(app, key),
        FocusPane::Queue => handle_queue_key(app, key),
        FocusPane::Settings => handle_settings_key(app, key),
        FocusPane::Preview => handle_preview_key(app, key),
    }
}

fn handle_popup_key(app: &mut App, popup: PopupState, key: KeyEvent) {
    match popup {
        PopupState::ConfirmOverwrite { output_path } => match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.start_merge(output_path);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                app.popup = None;
            }
            _ => {}
        },
        PopupState::Merging { .. } => {
            if key.code == KeyCode::Esc {
                app.cancel_merge();
            }
        }
        PopupState::Completed(_) | PopupState::Error(_) | PopupState::Help => match key.code {
            KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') => {
                app.popup = None;
            }
            _ => {}
        },
    }
}

fn handle_edit_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => app.commit_edit(),
        KeyCode::Esc => {
            app.editing = None;
        }
        KeyCode::Backspace => {
            if let Some(edit) = &mut app.editing {
                edit.buffer.pop();
            }
        }
        KeyCode::Char(c) => {
            if let Some(edit) = &mut app.editing {
                if edit.target == EditTarget::HeaderRows && !c.is_ascii_digit() {
                    return;
                }
                edit.buffer.push(c);
            }
        }
        _ => {}
    }
}

fn handle_browser_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Down | KeyCode::Char('j') => app.browser_move(1),
        KeyCode::Up | KeyCode::Char('k') => app.browser_move(-1),
        KeyCode::PageDown => app.browser_move(10),
        KeyCode::PageUp => app.browser_move(-10),
        KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => app.browser_open_or_toggle(),
        KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => app.browser_go_parent(),
        KeyCode::Char(' ') => app.browser_toggle_selected(),
        KeyCode::Char('a') => app.browser_add_recursive(),
        _ => {}
    }
}

fn handle_queue_key(app: &mut App, key: KeyEvent) {
    match (key.code, key.modifiers) {
        (KeyCode::Char('J'), _) | (KeyCode::Down, KeyModifiers::SHIFT) => app.queue_reorder(1),
        (KeyCode::Char('K'), _) | (KeyCode::Up, KeyModifiers::SHIFT) => app.queue_reorder(-1),
        (KeyCode::Down | KeyCode::Char('j'), _) => app.queue_move(1),
        (KeyCode::Up | KeyCode::Char('k'), _) => app.queue_move(-1),
        (KeyCode::Char('d') | KeyCode::Delete | KeyCode::Backspace, _) => {
            app.queue_remove_selected();
        }
        (KeyCode::Char('c'), KeyModifiers::NONE) => app.queue_clear(),
        _ => {}
    }
}

fn handle_settings_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Down | KeyCode::Char('j') => app.settings_move(1),
        KeyCode::Up | KeyCode::Char('k') => app.settings_move(-1),
        KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') | KeyCode::Char('+') => {
            app.settings_adjust(true);
        }
        KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('-') => {
            app.settings_adjust(false);
        }
        KeyCode::Enter => app.settings_start_edit(),
        _ => {}
    }
}

fn handle_preview_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Down | KeyCode::Char('j') => app.preview_scroll_by(1),
        KeyCode::Up | KeyCode::Char('k') => app.preview_scroll_by(-1),
        KeyCode::PageDown => app.preview_scroll_by(10),
        KeyCode::PageUp => app.preview_scroll_by(-10),
        KeyCode::Home | KeyCode::Char('g') => app.preview_scroll = 0,
        _ => {}
    }
}

fn handle_mouse(app: &mut App, mouse: MouseEvent) {
    let pos = Position::new(mouse.column, mouse.row);

    match mouse.kind {
        MouseEventKind::Down(MouseButton::Left) => handle_left_click(app, pos),
        MouseEventKind::ScrollUp => handle_scroll(app, pos, -1),
        MouseEventKind::ScrollDown => handle_scroll(app, pos, 1),
        _ => {}
    }
}

fn handle_left_click(app: &mut App, pos: Position) {
    // Clicking outside a dismissible popup or edit modal closes it.
    if let Some(popup) = &app.popup {
        if let Some(popup_rect) = app.areas.popup
            && !popup_rect.contains(pos)
            && !matches!(popup, PopupState::Merging { .. })
        {
            app.popup = None;
        }
        return;
    }

    if app.editing.is_some() {
        if let Some(popup_rect) = app.areas.popup
            && !popup_rect.contains(pos)
        {
            app.editing = None;
        }
        return;
    }

    app.status_message = None;

    if app.areas.browser.contains(pos) {
        app.focus = FocusPane::Browser;
        if let Some(idx) = list_row_index(
            app.areas.browser,
            app.browser_state.offset(),
            pos.y,
            app.entries.len(),
        ) {
            let is_double = app.register_click(pos.x, pos.y);
            app.browser_state.select(Some(idx));
            if is_double {
                app.browser_open_or_toggle();
            }
        }
    } else if app.areas.queue.contains(pos) {
        app.focus = FocusPane::Queue;
        if let Some(idx) = list_row_index(
            app.areas.queue,
            app.queue_state.offset(),
            pos.y,
            app.queue.len(),
        ) {
            let _ = app.register_click(pos.x, pos.y);
            app.queue_state.select(Some(idx));
        }
    } else if app.areas.settings.contains(pos) {
        app.focus = FocusPane::Settings;
        if let Some(idx) = list_row_index(
            app.areas.settings,
            app.settings_state.offset(),
            pos.y,
            SettingsField::ALL.len(),
        ) {
            let is_double = app.register_click(pos.x, pos.y);
            app.settings_state.select(Some(idx));
            if is_double {
                app.settings_start_edit();
            }
        }
    } else if app.areas.preview.contains(pos) {
        app.focus = FocusPane::Preview;
    }
}

fn handle_scroll(app: &mut App, pos: Position, direction: isize) {
    if app.popup.is_some() || app.editing.is_some() {
        return;
    }

    if app.areas.browser.contains(pos) {
        app.browser_move(direction);
    } else if app.areas.queue.contains(pos) {
        app.queue_move(direction);
    } else if app.areas.settings.contains(pos) {
        app.settings_move(direction);
    } else if app.areas.preview.contains(pos) {
        app.preview_scroll_by(direction * 3);
    }
}

/// Converts a terminal row inside a bordered `List` pane into an item index.
fn list_row_index(area: Rect, scroll_offset: usize, row: u16, len: usize) -> Option<usize> {
    let inner_top = area.y.checked_add(1)?;
    let inner_bottom = area.y.saturating_add(area.height).saturating_sub(1);
    if row < inner_top || row >= inner_bottom {
        return None;
    }
    let idx = scroll_offset + (row - inner_top) as usize;
    (idx < len).then_some(idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_row_index_should_account_for_border_and_scroll_offset() {
        let area = Rect::new(0, 1, 30, 10); // inner rows: 2..10
        assert_eq!(list_row_index(area, 0, 1, 20), None); // top border
        assert_eq!(list_row_index(area, 0, 10, 20), None); // bottom border
        assert_eq!(list_row_index(area, 0, 2, 20), Some(0));
        assert_eq!(list_row_index(area, 5, 4, 20), Some(7));
        assert_eq!(list_row_index(area, 0, 5, 2), None); // past end of list
    }
}
