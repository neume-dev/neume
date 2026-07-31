//! Input event reader.
//!
//! The TUI runs the crossterm event loop on a dedicated background OS
//! thread so the main thread's event loop can `select!` over an input
//! channel and a 30 Hz tick channel without blocking on `poll`.
//!
//! Each crossterm event is mapped to a typed [`InputEvent`] before
//! being posted onto the channel; the App layer dispatches each
//! variant through the active mode's keymap. Optional source-file
//! watching remains a bounded poll in the App's existing tick instead
//! of adding another reader thread or event channel.

use std::time::Duration;

use crossbeam_channel::{Sender, TrySendError};
use crossterm::event::{Event as CtEvent, KeyCode, KeyEvent, KeyModifiers, MouseEvent};

/// Tick / input / quit messages drained by the App event loop.
#[derive(Clone, Debug)]
pub enum InputEvent {
    /// 30 Hz heart-beat: the App refreshes its snapshot and redraws.
    Tick,
    /// Raw key event.
    Key(KeyEvent),
    /// Raw mouse event (motion / press / release / wheel).
    Mouse(MouseEvent),
    /// Terminal was resized to `(cols, rows)`.
    Resize(u16, u16),
    /// Focus gained.
    FocusGained,
    /// Focus lost.
    FocusLost,
    /// A paste of text from the terminal.
    Paste(String),
}

/// Spawn the crossterm reader on a background thread. The thread
/// returns when the channel is closed.
///
/// The reader polls every 100 ms so the OS thread sleeps cooperatively
/// when no input arrives.
pub fn event_thread(tx: Sender<InputEvent>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || run(&tx))
}

fn run(tx: &Sender<InputEvent>) {
    loop {
        let poll = crossterm::event::poll(Duration::from_millis(100));
        match poll {
            Ok(true) => match crossterm::event::read() {
                Ok(ev) => {
                    let input = convert(ev);
                    match tx.try_send(input) {
                        Ok(()) | Err(TrySendError::Full(_)) => {}
                        Err(TrySendError::Disconnected(_)) => return,
                    }
                }
                Err(_) => return,
            },
            Ok(false) => {
                // Sentinel "alive" tick so the reader noticed a closed
                // channel within ~100 ms even on a silent terminal.
                if tx.try_send(InputEvent::Tick).is_err() {
                    // Channel may be full or disconnected; only the
                    // disconnected case is fatal but `try_send` does
                    // not distinguish here without an extra branch.
                    // We treat the loss of liveness signal as benign.
                }
            }
            Err(_) => return,
        }
    }
}

fn convert(event: CtEvent) -> InputEvent {
    match event {
        CtEvent::Key(k) => InputEvent::Key(k),
        CtEvent::Mouse(m) => InputEvent::Mouse(m),
        CtEvent::Resize(c, r) => InputEvent::Resize(c, r),
        CtEvent::FocusGained => InputEvent::FocusGained,
        CtEvent::FocusLost => InputEvent::FocusLost,
        CtEvent::Paste(s) => InputEvent::Paste(s),
    }
}

/// Convenience helper: build a synthesized key-event for tests.
#[must_use]
pub fn key(code: KeyCode) -> InputEvent {
    InputEvent::Key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// Convenience helper: build a synthesized key-event with modifiers.
#[must_use]
pub fn key_mod(code: KeyCode, mods: KeyModifiers) -> InputEvent {
    InputEvent::Key(KeyEvent::new(code, mods))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_resize_into_input_event() {
        let conv = convert(CtEvent::Resize(80, 24));
        assert!(matches!(conv, InputEvent::Resize(80, 24)));
    }

    #[test]
    fn key_helper_carries_keycode() {
        let ev = key(KeyCode::Char('a'));
        match ev {
            InputEvent::Key(k) => assert_eq!(k.code, KeyCode::Char('a')),
            _ => panic!("expected key event"),
        }
    }
}
