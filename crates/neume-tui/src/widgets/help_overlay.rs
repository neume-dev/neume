//! Tabbed, scrollable help overlay.
//!
//! Switched to a multi-section reference that organises commands and
//! key bindings by intent (Getting Started, Composition, Improv,
//! Mixer, Sends, Inspection, Cheat sheet). Navigation:
//!
//! - **←/→** : previous / next tab
//! - **↑/↓** or **j/k** : scroll the body
//! - **F1 / Esc** : close
//!
//! The active tab and scroll offset live on the [`App`] so the user
//! can dismiss + reopen and resume where they left off.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Tabs};

use crate::app::App;
use crate::keymap::{
    COMMAND_BAR, COUNT_IN, DIAGNOSTIC, EFFECT_PICKER, FOCUS, HELP, INSTRUMENT_PICKER, MODE,
    PACKAGE_COMPLETION, PANIC, PLAY_STOP, PLUGIN_PANE, PRESET_PICKER,
};
use crate::theme::Role;

/// Tab labels in left-to-right order. Index matches `App.help_tab`.
pub const TAB_TITLES: &[&str] = &[
    "Getting Started",
    "Composition",
    "Improv",
    "Mixer",
    "Sends & Returns",
    "Inspection",
    "MIDI",
    "Keymap & Terminals",
    "Cheat Sheet",
];

/// Render the help overlay centred in `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let centred = centre(area, 80, 22);
    frame.render_widget(Clear, centred);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(" help - F1/Esc to close, ←/→ tabs, ↑/↓ scroll ")
        .title_style(theme.style(Role::Kernel));
    let inner = block.inner(centred);
    frame.render_widget(block, centred);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(0)])
        .split(inner);

    let tabs = Tabs::new(
        TAB_TITLES
            .iter()
            .map(|t| Line::from(*t))
            .collect::<Vec<_>>(),
    )
    .select(app.help_tab.min(TAB_TITLES.len() - 1))
    .divider(Span::raw("│"))
    .style(theme.style(Role::ForegroundDim))
    .highlight_style(
        theme
            .style(Role::Voice)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
    );
    frame.render_widget(tabs, layout[0]);

    let body = body_for(app.help_tab, theme);
    let max_scroll = body.len().saturating_sub(layout[1].height as usize) as u16;
    let scroll = app.help_scroll.min(max_scroll);
    let para = Paragraph::new(body)
        .style(theme.style(Role::Help))
        .scroll((scroll, 0));
    frame.render_widget(para, layout[1]);
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
}

fn body_for(tab: usize, theme: &crate::theme::Theme) -> Vec<Line<'static>> {
    match tab {
        0 => getting_started(theme),
        1 => composition(theme),
        2 => improv(theme),
        3 => mixer(theme),
        4 => sends(theme),
        5 => inspection(theme),
        6 => midi(theme),
        7 => keymap_and_terminals(theme),
        _ => cheat_sheet(theme),
    }
}

fn midi(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("MIDI Clock (master / slave)", t),
        blank(),
        body("neume can drive an external clock receiver or follow an", t),
        body("external master via a 2nd-order software PLL.", t),
        blank(),
        header("DSL", t),
        kv(
            "@midi-clock master on '<port>'",
            "send 24 PPQ + transport",
            t,
        ),
        kv("@midi-clock slave on '<port>'", "follow incoming clock", t),
        kv(
            "@midi-clock send-transport (on|off)",
            "FA/FB/FC/F2 toggle",
            t,
        ),
        kv(
            "@midi-clock pll-bandwidth <n>",
            "0.01..1.0 (default 0.1)",
            t,
        ),
        kv("@midi-clock offset-ms <n>", "latency compensation", t),
        blank(),
        header("Commands", t),
        kv(":midi-clock", "report current binding + PLL status", t),
        kv(":mck master on '<port>'", "set master in source buffer", t),
        kv(":mck slave on '<port>'", "set slave in source buffer", t),
        kv(":midi-clock off", "remove every @midi-clock decl", t),
        blank(),
        header("Status bar", t),
        body("[MCK\u{2192}] master is sending clock + transport", t),
        body("[MCK\u{2190} ###] slave is locked at the displayed BPM", t),
        body(
            "[MCK\u{2190} ---] slave is acquiring lock (no signal yet)",
            t,
        ),
        blank(),
        header("CLI", t),
        body("neume play --midi-clock-master '<port>'", t),
        body("neume play --midi-clock-slave '<port>'", t),
    ]
}

fn header(text: &'static str, theme: &crate::theme::Theme) -> Line<'static> {
    Line::from(Span::styled(
        format!(" {text} "),
        theme
            .style(Role::Section)
            .add_modifier(Modifier::BOLD | Modifier::REVERSED),
    ))
}

fn body(text: &'static str, theme: &crate::theme::Theme) -> Line<'static> {
    Line::from(Span::styled(
        format!("   {text}"),
        theme.style(Role::Foreground),
    ))
}

fn kv(key: &'static str, val: &'static str, theme: &crate::theme::Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("   {key:<22}"),
            theme.style(Role::Voice).add_modifier(Modifier::BOLD),
        ),
        Span::styled(val, theme.style(Role::Foreground)),
    ])
}

fn blank() -> Line<'static> {
    Line::from("")
}

fn getting_started(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Welcome to neume", t),
        blank(),
        body(
            "neume edits a .neu source on the left and runs it through",
            t,
        ),
        body("a live audio session on the right. The basic flow:", t),
        blank(),
        kv(
            "1. Load",
            "Pass a file on the command line, or :open FILE.",
            t,
        ),
        kv(
            "2. Switch to Improv",
            "F2  - the right-side session grid appears.",
            t,
        ),
        kv(
            "3. Play (universal)",
            "F5 toggles play / stop in any mode, any focus.",
            t,
        ),
        kv(
            "3a. Play (improv)",
            "Space also toggles when not editing source.",
            t,
        ),
        kv(
            "4. Stop / Rewind",
            "F5 stops; F6 (or Backspace) rewinds to tick 0.",
            t,
        ),
        kv(
            "",
            "Session-view files auto-launch scene 0 on first play.",
            t,
        ),
        blank(),
        body("The command bar (`:`) accepts dozens of commands.", t),
        body("Type `:help` (or press F1) for this overlay.", t),
        body("Press `Esc` to dismiss any overlay or popup.", t),
        blank(),
        header("Quick demo", t),
        body("1. neume-tui examples/book/fugue/04-complete-fugue.neu", t),
        body("2. F2 to enter Improv mode", t),
        body("3. F5 to play (works from any mode / focus)", t),
        body("4. :meta to see the program's title & composer", t),
        body("5. :sends to see the mixer routing", t),
    ]
}

fn composition(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Composition mode (F2 to switch out)", t),
        blank(),
        kv(":", "open the command bar", t),
        kv("Esc", "leave command bar / dismiss overlay", t),
        kv("F1", "toggle this help overlay", t),
        kv("F2", "switch to Improv mode", t),
        kv("F5", "play / stop (universal, ignores focus)", t),
        kv("F6", "rewind to tick 0", t),
        kv(PACKAGE_COMPLETION.label, PACKAGE_COMPLETION.description, t),
        kv(
            crate::keymap::SAVE.label,
            crate::keymap::SAVE.description,
            t,
        ),
        kv(
            crate::keymap::REPARSE.label,
            crate::keymap::REPARSE.description,
            t,
        ),
        kv(
            crate::keymap::FOCUS.label,
            crate::keymap::FOCUS.description,
            t,
        ),
        kv("[ / ]", "previous / next bar", t),
        blank(),
        header("File commands", t),
        kv(":open FILE / :e", "load a .neu source", t),
        kv(":save / :w", "write to disk", t),
        kv(
            ":export -f FMT FILE",
            "render as midi / lilypond / musicxml / rpp",
            t,
        ),
        blank(),
        header("Inspection", t),
        kv(":schedule", "summary: voices, sections, automations", t),
        kv(":denote", "panproto Theory + Model summary", t),
        kv(
            ":theory AXIS",
            "current theory on AXIS (pitch, rhythm, ...)",
            t,
        ),
        kv(
            ":eval EXPR",
            "evaluate persistently; music becomes a live clip",
            t,
        ),
        kv(
            ":olog concepts / :olog path QUERY",
            "inspect generalized structure and named relationships",
            t,
        ),
    ]
}

fn improv(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Improv mode (F2 to switch out)", t),
        blank(),
        kv(
            "Space / F5",
            "play / stop (F5 works in any mode / focus)",
            t,
        ),
        kv("Backspace / F6", "rewind to tick 0", t),
        kv("Enter", "launch the clip at the grid cursor", t),
        kv("Shift-Enter", "launch every clip in the current scene", t),
        kv("Ctrl-Enter", "stop the current track", t),
        kv("Arrows", "move the grid cursor", t),
        kv("1-9", "launch scenes 1-9 directly", t),
        kv("q", "cycle the launch quantize (none/16/4/2/1)", t),
        kv("m / s / r", "toggle mute / solo / record-arm", t),
        kv(COUNT_IN.label, COUNT_IN.description, t),
        kv(PANIC.label, PANIC.description, t),
        kv("[ / ]", "BPM -/+ (Shift = ×10, Ctrl = ÷10)", t),
        kv("+ / -", "track volume +/- 1 dB", t),
        kv(", / .", "pan L / R by 0.05", t),
        blank(),
        header("Commands", t),
        kv(":play / :stop / :rewind", "transport", t),
        kv(":bpm N / :meter N/M", "set tempo / time signature", t),
        kv(":launch SCENE [TRACK]", "fire a scene or one clip", t),
        kv(":stop-track TRACK", "stop a single track's loops", t),
        kv(":tap", "tap-tempo (4 taps → BPM)", t),
        kv(":cue NAME", "fire an `on cue 'NAME'` handler", t),
    ]
}

fn mixer(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Per-track mixer", t),
        blank(),
        kv(":mute TRACK", "toggle mute (Ableton-style)", t),
        kv(
            ":solo TRACK",
            "toggle solo; any solo silences non-solo tracks",
            t,
        ),
        kv(
            ":vol TRACK DB",
            "set track fader in dB (0 = unity, -inf = off)",
            t,
        ),
        kv(":pan TRACK PAN", "set pan in [-1, 1]", t),
        kv(
            ":synth-program TRACK PRESET",
            "swap the built-in synth preset",
            t,
        ),
        blank(),
        body("Each track has its own effect chain + fader + pan; the", t),
        body("master track (TrackKind::Master) applies its own chain", t),
        body("before a final -1 dB lookahead limiter.", t),
        blank(),
        body("TRACK can be the track index (0-based) or a substring", t),
        body("of the track name (\":vol kick -3\" is fine).", t),
    ]
}

fn sends(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Sends & return tracks", t),
        blank(),
        body("Sends route a copy of a track's signal to a Send-kind", t),
        body("(return) track. Pre-fader sends tap after effects but", t),
        body("before the fader; post-fader sends tap after the fader.", t),
        body("Returns can themselves send to higher-indexed returns.", t),
        blank(),
        kv(":sends", "list every per-track send", t),
        kv(
            ":send TRACK IDX DB",
            "set send #IDX's amount in dB ('off' = -inf)",
            t,
        ),
        kv(":send-add SRC DST DB [pre|post]", "add a new send slot", t),
        kv(":send-remove TRACK IDX", "remove send slot #IDX", t),
        kv(":send-mode TRACK IDX pre|post", "switch tap point", t),
        kv(":send-enable TRACK IDX on|off", "engage / bypass", t),
    ]
}

fn inspection(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("What's in this program?", t),
        blank(),
        kv(
            ":meta",
            "title / composer / album / key / scale / meter / root",
            t,
        ),
        kv(":cues", "declared cue names (auto-fire vs manual)", t),
        kv(":mods", "every `mod = lfo` declaration", t),
        kv(":automation", "every `automate` voice", t),
        kv(":tracks", "per-track kind, fader, pan, M/S/R flags", t),
        kv(":constraints", "declared `constraint` decls", t),
        kv(":macros", "declared `macro` decls", t),
        kv(":theory-overrides", "section-scope theory overrides", t),
        kv(":genres / :recipes", "library browser overlay", t),
        kv(
            ":audio-profile ACTION",
            "status, list, reopen, or select PATH",
            t,
        ),
        blank(),
        header("Snapshots", t),
        kv(
            ":save-snapshot FILE",
            "freeze the current session to disk",
            t,
        ),
        kv(":load-snapshot FILE", "restore a session snapshot", t),
    ]
}

fn cheat_sheet(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("One-line cheat sheet", t),
        blank(),
        body("F1 help • F2 mode • F5 play • F6 rewind • M-x commands", t),
        blank(),
        body("composition: M-s save • M-r reparse • Tab focus", t),
        body("improv:      Space play • Bkspc rewind • Enter launch", t),
        body("             1-9 scene • m/s/r flags • [ / ] BPM", t),
        body("pickers:     F4 instrument • F7 effect • F8 preset", t),
        body("mixer:       :vol / :pan / :mute / :solo", t),
        body(
            "sends:       :send / :send-add / :send-mode / :send-enable",
            t,
        ),
        body(
            "inspect:     :meta :cues :mods :automation :tracks :sends",
            t,
        ),
        blank(),
        body("Run with `--tutorial` for an interactive walkthrough.", t),
    ]
}

fn keymap_and_terminals(t: &crate::theme::Theme) -> Vec<Line<'static>> {
    vec![
        header("Keymap (emacs-aligned)", t),
        blank(),
        body("Ctrl-* chords inside the source editor are reserved for", t),
        body("emacs cursor commands (C-a/b/d/e/f/h/k/n/p/t/v/w/y).", t),
        body("Neume commands use F-keys and Meta- (Alt-) chords.", t),
        blank(),
        kv(HELP.label, HELP.description, t),
        kv(MODE.label, "toggle composition / improv", t),
        kv(DIAGNOSTIC.label, DIAGNOSTIC.description, t),
        kv(INSTRUMENT_PICKER.label, INSTRUMENT_PICKER.description, t),
        kv(PLAY_STOP.label, PLAY_STOP.description, t),
        kv("F6", "rewind", t),
        kv(EFFECT_PICKER.label, EFFECT_PICKER.description, t),
        kv(PRESET_PICKER.label, PRESET_PICKER.description, t),
        kv(PLUGIN_PANE.label, PLUGIN_PANE.description, t),
        kv(COMMAND_BAR.label, COMMAND_BAR.description, t),
        kv("M-s / M-r / M-o / M-l", "save / reparse / reload / log", t),
        kv("Ctrl-Space", "play / stop (alt)", t),
        kv(FOCUS.label, "cycle focus", t),
        blank(),
        header("Terminal compatibility", t),
        blank(),
        body(
            "neume requests the kitty keyboard protocol at startup so",
            t,
        ),
        body("Ctrl-I stays distinct from Tab, Ctrl-Shift-<letter> is", t),
        body("decoded, and key release events arrive. Supported by:", t),
        body("  - kitty, WezTerm, foot, ghostty", t),
        body("  - iTerm2 >= 3.5 (must enable in Profile > Keys)", t),
        body("  - Alacritty >= 0.14", t),
        blank(),
        body("Terminals that ignore the protocol fall back to F-keys", t),
        body("(F4/F7/F8) and the Meta- chords above. Confirmed:", t),
        body("  - macOS Terminal.app: ignores kitty protocol;", t),
        body("    Option must be set to `Meta` in Profile > Keyboard", t),
        body("    for M-* chords to send Esc-prefix.", t),
        body("  - VSCode integrated terminal: intercepts Alt and many", t),
        body("    Ctrl chords for the command palette. Add the chords", t),
        body("    you want neume to receive to the setting", t),
        body("    `terminal.integrated.commandsToSkipShell`.", t),
        body("  - tmux: forward escape sequences with `set -g", t),
        body("    extended-keys on` (tmux >= 3.2).", t),
        blank(),
        body("If your terminal eats a chord, the F-key primary always", t),
        body(
            "works -- they are picked precisely so neume stays usable",
            t,
        ),
        body("on macOS Terminal.app and a stock VSCode terminal.", t),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn rendered(app: &App, w: u16, h: u16) -> String {
        let backend = TestBackend::new(w, h);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, f.area(), app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area().height {
            for x in 0..buf.area().width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn renders_without_panic() {
        let app = App::new();
        let s = rendered(&app, 120, 40);
        assert!(s.contains("help"));
        assert!(s.contains("Getting Started"));
    }

    #[test]
    fn renders_every_tab() {
        for i in 0..TAB_TITLES.len() {
            let mut app = App::new();
            app.help_tab = i;
            let s = rendered(&app, 120, 40);
            // Tabs row should always appear regardless of selection.
            assert!(s.contains(TAB_TITLES[0]), "tab {i} missing header");
        }
    }

    #[test]
    fn cheat_sheet_tab_renders_key_line() {
        let mut app = App::new();
        app.help_tab = TAB_TITLES.len() - 1;
        let s = rendered(&app, 120, 40);
        assert!(s.contains("cheat sheet") || s.contains("Cheat") || s.contains("F1 help"));
    }
}
