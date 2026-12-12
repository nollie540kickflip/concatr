use std::time::Duration;

use color_eyre::eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::app::{App, EditTarget, FocusPane, PopupState};

const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Polls for terminal events and processes background merge updates.
pub fn handle_events(app: &mut App) -> Result<()> {
    app.poll_merge_events();

    if event::poll(POLL_INTERVAL)?
        && let Event::Key(key) = event::read()?
        && key.kind == KeyEventKind::Press
    {
        handle_key(app, key);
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
