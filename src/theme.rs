//! Tokyo Night design tokens mapped directly from the Penpot
//! `Ratatui TUI Design Kit` (`01_Tokens & Colors`).

use ratatui::layout::Offset;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, BorderType, Borders, Shadow};

pub const BG_TERMINAL: Color = Color::Rgb(26, 27, 38); // #1A1B26
pub const BG_SURFACE: Color = Color::Rgb(36, 40, 59); // #24283B
pub const BG_HIGHLIGHT: Color = Color::Rgb(47, 53, 73); // #2F3549
pub const BG_TITLEBAR: Color = Color::Rgb(22, 22, 30); // #16161E

pub const BORDER_DEFAULT: Color = Color::Rgb(65, 72, 104); // #414868
pub const BORDER_FOCUSED: Color = Color::Rgb(122, 162, 247); // #7AA2F7

pub const FG_PRIMARY: Color = Color::Rgb(192, 202, 245); // #C0CAF5
pub const FG_SECONDARY: Color = Color::Rgb(169, 177, 214); // #A9B1D6
pub const FG_MUTED: Color = Color::Rgb(86, 95, 137); // #565F89

pub const ACCENT_BLUE: Color = Color::Rgb(122, 162, 247); // #7AA2F7
pub const ACCENT_CYAN: Color = Color::Rgb(125, 207, 255); // #7DCFFF
pub const ACCENT_GREEN: Color = Color::Rgb(158, 206, 106); // #9ECE6A
pub const ACCENT_YELLOW: Color = Color::Rgb(224, 175, 104); // #E0AF68
pub const ACCENT_RED: Color = Color::Rgb(247, 118, 142); // #F7768E
pub const ACCENT_PURPLE: Color = Color::Rgb(187, 154, 247); // #BB9AF7

pub fn base_style() -> Style {
    Style::new().fg(FG_PRIMARY).bg(BG_TERMINAL)
}

pub fn surface_style() -> Style {
    Style::new().fg(FG_PRIMARY).bg(BG_SURFACE)
}

pub fn titlebar_style() -> Style {
    Style::new().fg(FG_PRIMARY).bg(BG_TITLEBAR)
}

pub fn selected_style(focused: bool) -> Style {
    if focused {
        Style::new()
            .fg(FG_PRIMARY)
            .bg(BG_HIGHLIGHT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(FG_SECONDARY).bg(BG_SURFACE)
    }
}

pub fn pane_block<'a>(title: impl Into<ratatui::text::Line<'a>>, focused: bool) -> Block<'a> {
    let border_color = if focused {
        BORDER_FOCUSED
    } else {
        BORDER_DEFAULT
    };
    let title_style = if focused {
        Style::new().fg(ACCENT_BLUE).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(FG_SECONDARY)
    };

    Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(border_color))
        .title(title)
        .title_style(title_style)
        .style(Style::new().bg(BG_TERMINAL).fg(FG_PRIMARY))
}

pub fn popup_block<'a>(title: impl Into<ratatui::text::Line<'a>>, accent: Color) -> Block<'a> {
    Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(accent))
        .title(title)
        .title_style(Style::new().fg(accent).add_modifier(Modifier::BOLD))
        .style(surface_style())
        .shadow(Shadow::dark_shade().offset(Offset::new(2, 1)))
}
