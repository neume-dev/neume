//! Single source of truth for the chords the TUI advertises.
//!
//! Widget titles, hint strings, and the help overlay all draw the chord
//! names they display from the [`KEYMAP`] table instead of hardcoding
//! them, so a rendered hint can never drift away from the chord the
//! dispatcher in [`crate::app`] actually handles. The table is the
//! naming authority, not a rebinding engine: it names the canonical
//! chord(s) for each action; the dispatcher's `match` still owns the
//! behaviour.
//!
//! Each [`KeyBinding`] carries a display `label` (what the UI shows), the
//! machine-checkable `chords` that trigger the action, and the
//! `description` used in help rows. The `tests/keymap.rs` suite
//! enumerates every chord in [`KEYMAP`] and asserts each one is live in
//! the dispatcher, so adding a hint for an unbound chord fails the build.
//!
//! Chord grammar (the string forms in `chords`):
//!
//! - `F1`..`F12`: a function key.
//! - `Tab` / `BackTab`: the focus-cycle keys.
//! - `:`: the bare command-bar key.
//! - `M-<letter>`: Alt + the lowercase letter (a Meta chord).
//! - `M-S-<letter>`: Alt + Shift + the uppercase letter.
//! - `:name`: the ex-command registered under `name`.

use neume_app::actions::ActionId;

/// One advertised action.
///
/// `label` is the human-facing display string (for example `"M-s / :w"`),
/// `chords` are the individual chord strings the dispatcher handles for
/// this action, and `description` is the help-row text.
#[derive(Clone, Copy, Debug)]
pub struct KeyBinding {
    /// Display string shown in titles, hints, and help rows.
    pub label: &'static str,
    /// Machine-checkable chord forms that trigger this action.
    pub chords: &'static [&'static str],
    /// Help-row description of what the action does.
    pub description: &'static str,
}

/// Toggle the help overlay.
pub const HELP: KeyBinding = KeyBinding {
    label: "F1",
    chords: ActionId::Help.definition().default_shortcuts,
    description: "help overlay",
};

/// Toggle composition / improv mode.
pub const MODE: KeyBinding = KeyBinding {
    label: "F2",
    chords: ActionId::Run.definition().default_shortcuts,
    description: "toggle composition / improv",
};

/// Toggle the diagnostic pane.
pub const DIAGNOSTIC: KeyBinding = KeyBinding {
    label: "F3",
    chords: ActionId::Errors.definition().default_shortcuts,
    description: "diagnostic pane",
};

/// Open the instrument picker.
pub const INSTRUMENT_PICKER: KeyBinding = KeyBinding {
    label: "F4 / M-i",
    chords: &["F4", "M-i"],
    description: "instrument picker",
};

/// Toggle play / stop (universal).
pub const PLAY_STOP: KeyBinding = KeyBinding {
    label: "F5",
    chords: &["F5"],
    description: "play / stop",
};

/// Open the effect picker.
pub const EFFECT_PICKER: KeyBinding = KeyBinding {
    label: "F7 / M-e",
    chords: &["F7", "M-e"],
    description: "effect picker",
};

/// Open the preset picker for the bus at the cursor.
pub const PRESET_PICKER: KeyBinding = KeyBinding {
    label: "F8 / M-S-p",
    chords: &["F8", "M-S-p"],
    description: "preset picker",
};

/// Toggle the plugin parameter pane.
pub const PLUGIN_PANE: KeyBinding = KeyBinding {
    label: "F9",
    chords: &["F9"],
    description: "plugin parameter pane",
};

/// Toggle the master spectrum analyser overlay.
pub const SPECTRUM: KeyBinding = KeyBinding {
    label: "F10 / M-S-s",
    chords: &["F10", "M-S-s"],
    description: "spectrum analyser",
};

/// Toggle the master LUFS / true-peak overlay.
pub const LUFS: KeyBinding = KeyBinding {
    label: "F11 / M-S-l",
    chords: &["F11", "M-S-l"],
    description: "LUFS / true-peak",
};

/// Toggle the waveform scope.
pub const SCOPE: KeyBinding = KeyBinding {
    label: "F12 / M-S-w",
    chords: &["F12", "M-S-w"],
    description: "waveform scope",
};

/// Toggle the live MIDI / plugin event monitor.
pub const MIDI_MONITOR: KeyBinding = KeyBinding {
    label: "M-S-m",
    chords: &["M-S-m"],
    description: "MIDI / plugin monitor",
};

/// Open the language-view picker.
pub const LANGUAGE_VIEW: KeyBinding = KeyBinding {
    label: "M-S-v",
    chords: ActionId::Language.definition().default_shortcuts,
    description: "language-view picker",
};

/// Open the command bar.
pub const COMMAND_BAR: KeyBinding = KeyBinding {
    label: "M-x / :",
    chords: &["M-x", ":"],
    description: "command bar",
};

/// Open typed package completion at the source cursor.
pub const PACKAGE_COMPLETION: KeyBinding = KeyBinding {
    label: "M-/",
    chords: &["M-/"],
    description: "typed package completion",
};

/// Save the source buffer to disk.
pub const SAVE: KeyBinding = KeyBinding {
    label: "M-s / :w",
    chords: ActionId::Save.definition().default_shortcuts,
    description: "save source to disk",
};

/// Reparse and reschedule the current buffer.
pub const REPARSE: KeyBinding = KeyBinding {
    label: "M-r / :parse",
    chords: ActionId::Parse.definition().default_shortcuts,
    description: "reparse & reschedule (with diagnostics)",
};

/// Reload the buffer from disk.
pub const RELOAD: KeyBinding = KeyBinding {
    label: "M-o",
    chords: &["M-o"],
    description: "reload from disk",
};

/// Toggle the log pane.
pub const LOG: KeyBinding = KeyBinding {
    label: "M-l",
    chords: &["M-l"],
    description: "toggle log pane",
};

/// Cycle pane focus forward / backward.
pub const FOCUS: KeyBinding = KeyBinding {
    label: "Tab (panes) / BackTab",
    chords: &["Tab", "BackTab"],
    description: "cycle focus; Tab edits source",
};

/// Arm a one-bar count-in before the next play.
pub const COUNT_IN: KeyBinding = KeyBinding {
    label: "M-c / :count-in",
    chords: ActionId::CountIn.definition().default_shortcuts,
    description: "arm a count-in before the next play",
};

/// Silence every sounding note without stopping the transport.
pub const PANIC: KeyBinding = KeyBinding {
    label: "M-k / :panic",
    chords: ActionId::Panic.definition().default_shortcuts,
    description: "MIDI panic: cut all notes, keep rolling",
};

/// Every advertised binding, in help-tab order. Titles, hints, and the
/// help overlay read their chord names from these entries.
pub const KEYMAP: &[KeyBinding] = &[
    HELP,
    MODE,
    DIAGNOSTIC,
    INSTRUMENT_PICKER,
    PLAY_STOP,
    EFFECT_PICKER,
    PRESET_PICKER,
    PLUGIN_PANE,
    SPECTRUM,
    LUFS,
    SCOPE,
    MIDI_MONITOR,
    LANGUAGE_VIEW,
    COMMAND_BAR,
    PACKAGE_COMPLETION,
    SAVE,
    REPARSE,
    RELOAD,
    LOG,
    FOCUS,
    COUNT_IN,
    PANIC,
];
