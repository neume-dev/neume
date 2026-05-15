//! Binary entry point for the `neume-tui` terminal interface.

use std::io::{Stdout, stdout};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossbeam_channel::{bounded, select, tick};
use crossterm::ExecutableCommand;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use neume_tui::app::App;
use neume_tui::event::{InputEvent, event_thread};

#[derive(Parser, Debug)]
#[command(
    name = "neume-tui",
    about = "Terminal user interface for neume",
    version
)]
struct Cli {
    /// Optional `.neu` source file to open.
    file: Option<PathBuf>,
    /// Start the interactive tutorial overlay at step 0.
    #[arg(long)]
    tutorial: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (tx, rx) = bounded::<InputEvent>(1024);
    let _reader = event_thread(tx);

    enable_raw_mode()?;
    let mut out: Stdout = stdout();
    out.execute(EnterAlternateScreen)?;
    out.execute(EnableMouseCapture)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(out))?;

    let mut app = App::new();
    if let Some(path) = cli.file {
        if let Err(err) = app.open(&path) {
            app.snapshot.push_message(err.to_string(), true);
        }
    }
    if cli.tutorial {
        app.start_tutorial();
    }

    let result = run_loop(&mut app, &mut terminal, &rx);

    let out = terminal.backend_mut();
    let _ = out.execute(DisableMouseCapture);
    let _ = out.execute(LeaveAlternateScreen);
    let _ = disable_raw_mode();
    drop(terminal);

    result
}

fn run_loop<B: ratatui::backend::Backend>(
    app: &mut App,
    terminal: &mut Terminal<B>,
    rx: &crossbeam_channel::Receiver<InputEvent>,
) -> Result<()> {
    let ticker = tick(Duration::from_millis(33));
    while !app.should_quit {
        app.render(terminal)?;
        select! {
            recv(rx) -> msg => {
                if let Ok(ev) = msg {
                    app.handle_event(&ev);
                } else {
                    break;
                }
            }
            recv(ticker) -> _ => {
                // Forward queued UI commands to the live runtime, pull
                // the latest transport / meter snapshot, and pick up
                // any finished `:rec` takes. Without this drain,
                // pressing Space / F5 enqueues a Command::Play but
                // nothing ever calls runtime.play() and the transport
                // stays stopped.
                app.pump_runtime_commands();
                app.refresh_runtime_snapshot();
                app.collect_finished_recordings();
                app.pump_plugin_discovery();
                app.pump_instrument_picker();
            }
        }
    }
    Ok(())
}
