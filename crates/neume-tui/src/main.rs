//! Binary entry point for the `neume-tui` terminal interface.
//!
//! The binary owns the **process main thread** and dedicates it to the
//! native window manager (AppKit on macOS, no-op elsewhere). All TUI
//! work runs on a worker thread spawned by
//! [`neume_rt::run_main_thread`]; the worker receives a
//! [`neume_rt::WindowManagerHandle`] which the runtime later uses to
//! open / close native plugin GUI windows on the main thread.

use std::io::{Stdout, stdout};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossbeam_channel::{bounded, select, tick};
use crossterm::ExecutableCommand;
use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use neume_rt::{WindowManagerHandle, run_main_thread};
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
    // Park the process main thread on the platform window manager;
    // the TUI run loop lives on a worker thread spawned by
    // `run_main_thread`. Errors surface as the worker's return value.
    let result: Result<()> = run_main_thread(move |handle| worker_main(cli, handle));
    result
}

fn worker_main(cli: Cli, window_handle: WindowManagerHandle) -> Result<()> {
    let (tx, rx) = bounded::<InputEvent>(1024);
    let _reader = event_thread(tx);

    enable_raw_mode()?;
    let mut out: Stdout = stdout();
    out.execute(EnterAlternateScreen)?;
    out.execute(EnableMouseCapture)?;
    // Request the kitty keyboard protocol so the terminal disambiguates
    // chords the legacy xterm protocol collapses (Ctrl-I vs Tab,
    // Ctrl-M vs Enter, Ctrl-Shift-<letter>, Shift+function-keys, key
    // release events). Supported by kitty, WezTerm, foot, ghostty, and
    // iTerm2 >= 3.5. macOS Terminal.app and the VSCode integrated
    // terminal silently ignore the request and we fall back to the
    // F-key bindings the keymap already advertises.
    let keyboard_enhanced = out
        .execute(PushKeyboardEnhancementFlags(
            KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES,
        ))
        .is_ok();
    let mut terminal = Terminal::new(CrosstermBackend::new(out))?;

    let mut app = App::new_with_window_manager(window_handle);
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
    if keyboard_enhanced {
        let _ = out.execute(PopKeyboardEnhancementFlags);
    }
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
