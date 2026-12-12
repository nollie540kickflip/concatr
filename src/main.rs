mod app;
mod core;
mod event;
mod theme;
mod ui;

use std::env;
use std::path::PathBuf;

use clap::Parser;
use color_eyre::eyre::{Result, WrapErr};

use crate::app::App;

#[derive(Debug, Parser)]
#[command(
    name = "concatr",
    version,
    about = "Interactive TUI tool to merge multiple text/CSV/TSV files"
)]
struct Cli {
    /// Initial directory to browse (defaults to current working directory)
    #[arg(value_name = "DIR")]
    dir: Option<PathBuf>,
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();
    let initial_dir = match cli.dir {
        Some(dir) => {
            if !dir.is_dir() {
                color_eyre::eyre::bail!("Not a directory: {}", dir.display());
            }
            dir
        }
        None => env::current_dir().wrap_err("Failed to determine current directory")?,
    };

    let mut app = App::new(initial_dir);

    ratatui::run(|terminal| -> Result<()> {
        while !app.should_quit {
            terminal.draw(|frame| ui::render(frame, &mut app))?;
            event::handle_events(&mut app)?;
        }
        Ok(())
    })
}
