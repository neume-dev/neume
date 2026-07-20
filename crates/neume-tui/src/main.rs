//! Binary entry point for the `neume-tui` terminal interface.
//!
//! The binary owns the **process main thread** and dedicates it to the
//! native window manager (AppKit on macOS, no-op elsewhere). All TUI
//! work runs on a worker thread spawned by
//! [`neume_rt::run_main_thread`]; the worker receives a
//! [`neume_rt::WindowManagerHandle`] which the runtime later uses to
//! open / close native plugin GUI windows on the main thread.

use std::io::{Stdout, Write, stdout};
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use crossbeam_channel::bounded;
use crossterm::ExecutableCommand;
use crossterm::event::{
    DisableMouseCapture, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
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

/// Best-effort emit the escape sequences that undo the terminal setup done
/// in [`worker_main`]: leave the alternate screen, disable mouse capture, and
/// pop the kitty keyboard-enhancement flags. Each write ignores its error so a
/// caller (in particular the panic hook) cannot itself panic while restoring.
fn emit_terminal_restore<W: Write>(out: &mut W) {
    let _ = out.execute(LeaveAlternateScreen);
    let _ = out.execute(DisableMouseCapture);
    let _ = out.execute(PopKeyboardEnhancementFlags);
}

/// Install a panic hook that restores the terminal before the panic message
/// prints. A panic on this worker thread would otherwise unwind past the
/// normal-return restore sequence and leave the terminal in raw mode inside the
/// alternate screen, hiding the message. The hook disables raw mode first so the
/// escape sequences that follow are interpreted by a cooked terminal, emits the
/// restore sequences against `stdout`, then delegates to the previously
/// installed hook so the message still prints. Every step ignores its error so
/// the hook cannot panic.
fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        emit_terminal_restore(&mut stdout());
        prev(info);
    }));
}

fn worker_main(cli: Cli, window_handle: WindowManagerHandle) -> Result<()> {
    let (tx, rx) = bounded::<InputEvent>(1024);
    let _reader = event_thread(tx);

    install_panic_hook();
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

    let result = app.run(&mut terminal, &rx).map_err(anyhow::Error::from);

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn emit_terminal_restore_writes_leave_and_pop_sequences() {
        let mut buf: Vec<u8> = Vec::new();
        emit_terminal_restore(&mut buf);
        let out = String::from_utf8_lossy(&buf);
        // Leave-alternate-screen switches back to the primary buffer.
        assert!(
            out.contains("1049"),
            "leave-alternate-screen sequence missing: {out:?}"
        );
        // Pop-keyboard-enhancement-flags emits the CSI `<1u` progressive-
        // enhancement pop.
        assert!(
            out.contains("<1u"),
            "pop-keyboard-enhancement sequence missing: {out:?}"
        );
        // Disable-mouse-capture emits the normal-tracking `?1000l` reset.
        assert!(
            out.contains("1000"),
            "disable-mouse-capture sequence missing: {out:?}"
        );
        // Disable-mouse-capture emits at least one further escape sequence, so
        // the buffer holds more than the two sequences asserted above.
        assert!(
            out.matches('\u{1b}').count() >= 3,
            "expected three restore escape sequences: {out:?}"
        );
    }

    #[test]
    fn panic_hook_delegates_to_previous_hook() {
        static PREV_CALLED: AtomicBool = AtomicBool::new(false);
        let original = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| PREV_CALLED.store(true, Ordering::SeqCst)));
        // `install_panic_hook` captures the marker hook above as its delegate.
        install_panic_hook();
        let result = std::panic::catch_unwind(|| panic!("induced panic for hook test"));
        // Restore the harness's hook before asserting so a failed assertion
        // does not run under our terminal-restoring hook.
        let _ours = std::panic::take_hook();
        std::panic::set_hook(original);
        assert!(result.is_err(), "the induced panic must unwind");
        assert!(
            PREV_CALLED.load(Ordering::SeqCst),
            "the panic hook must delegate to the previously installed hook"
        );
    }
}
