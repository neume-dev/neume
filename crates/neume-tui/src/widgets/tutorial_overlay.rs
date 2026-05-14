//! Step-by-step tutorial overlay.
//!
//! Activated by passing `--tutorial` to `neume-tui`. The overlay
//! presents a sequence of [`TutorialStep`]s, each a titled card with
//! a body paragraph and a "next action" hint. Navigation:
//!
//! - **Enter** / **→** : advance
//! - **←** : go back
//! - **Esc** : dismiss (the tutorial state is dropped)
//!
//! The card is rendered as a centred bordered box, with progress
//! pips along the bottom. The tutorial does not block ordinary
//! input: the user can drive the actual UI between steps, and the
//! card stays visible until they advance or dismiss it.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::App;
use crate::theme::Role;

/// One tutorial card.
#[derive(Clone, Debug)]
pub struct TutorialStep {
    /// Step title (rendered as the card's bordered title).
    pub title: &'static str,
    /// Body paragraph. Lines are wrapped to the card's width.
    pub body: &'static str,
    /// Optional one-line "try this now" call-to-action.
    pub action: Option<&'static str>,
}

/// The canonical tutorial sequence. Steps are deliberately short so
/// the card never overflows the centred overlay.
#[must_use]
pub fn steps() -> Vec<TutorialStep> {
    vec![
        TutorialStep {
            title: "Welcome to neume",
            body:
                "neume is a live-coding environment with a typed DSL on the left and a real-time \
                 audio session on the right. This walkthrough takes about a minute. Press Enter \
                 to advance, Backspace to go back, or Esc to dismiss.",
            action: Some("Press Enter to begin."),
        },
        TutorialStep {
            title: "1 of 7 - Two modes",
            body:
                "neume-tui has two modes: Composition (source editor) and Improv (session grid + \
                 transport). Press F2 to toggle between them. Try it now: you'll see the layout \
                 swap. The current mode is shown in the status bar.",
            action: Some("Press F2 to switch modes. Press Enter to continue."),
        },
        TutorialStep {
            title: "2 of 7 - The command bar",
            body:
                "Almost every action is reachable from a Vim-style command bar. Press `:` to open \
                 it, type a command, then Enter. Pressing Escape closes the bar without running \
                 anything.",
            action: Some("Try `:help` then Enter. Press Enter here to continue."),
        },
        TutorialStep {
            title: "3 of 7 - Playing a program",
            body:
                "Press F5 to start the transport from any mode and any focus. (In Improv mode, \
                 Space also works.) For session-view files (those with `loop` declarations), \
                 scene 0 auto-launches on the first play so you hear sound immediately. F6 \
                 rewinds the play head to tick 0.",
            action: Some("Press F5 to play. Press Enter to continue."),
        },
        TutorialStep {
            title: "4 of 7 - The mixer",
            body:
                "Each track has a fader, pan, mute, solo, and a per-track effect chain. From the \
                 command bar: `:vol kick -3`  lowers track `kick` by 3 dB; `:pan hat 0.5` pans \
                 right; `:mute kick` toggles mute. Use the track name or 0-based index.",
            action: Some("Try `:tracks` to list every track. Enter to continue."),
        },
        TutorialStep {
            title: "5 of 7 - Sends and returns",
            body:
                "Add a return track to your source with `bus rev : synth 'reverb'`. Then route a \
                 send from the TUI: `:send-add kick rev -12`. Pre/post-fader is selectable with \
                 `:send-mode kick 0 pre`. `:sends` shows the matrix.",
            action: Some("Run `:sends` to see the current matrix. Enter to continue."),
        },
        TutorialStep {
            title: "6 of 7 - Inspecting the program",
            body:
                "neume tells you exactly what it sees: `:meta` shows title/composer/album, \
                 `:cues` lists auto-fire triggers, `:mods` lists LFOs, `:automation` lists \
                 automation voices, `:constraints` and `:macros` list those decls, \
                 `:theory-overrides` lists section axis overrides.",
            action: Some("Try one of those commands. Enter to continue."),
        },
        TutorialStep {
            title: "7 of 7 - Errors are friendly",
            body:
                "When a .neu source has a parse or schedule error, neume shows a Rust-style \
                 diagnostic with the offending line, a caret marker, and (where it can) a \
                 \"did you mean …?\" hint. `Ctrl-R` re-parses; `:parse` does the same from the \
                 command bar.",
            action: Some("That's it! Press Enter or Esc to close the tutorial."),
        },
    ]
}

/// Render the tutorial overlay over `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let Some(idx) = app.tutorial_step else {
        return;
    };
    let steps = steps();
    let step_idx = idx.min(steps.len().saturating_sub(1));
    let step = &steps[step_idx];
    let theme = &app.theme;

    let centred = centre(area, 64, 18);
    frame.render_widget(Clear, centred);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.style(Role::BorderActive))
        .title(format!(" tutorial - {} ", step.title))
        .title_style(
            theme
                .style(Role::Kernel)
                .add_modifier(Modifier::BOLD),
        );
    let inner = block.inner(centred);
    frame.render_widget(block, centred);

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let body = Paragraph::new(step.body)
        .wrap(Wrap { trim: true })
        .style(theme.style(Role::Foreground));
    frame.render_widget(body, layout[0]);

    if let Some(action) = step.action {
        let line = Line::from(Span::styled(
            format!("→ {action}"),
            theme.style(Role::Voice).add_modifier(Modifier::BOLD),
        ));
        frame.render_widget(Paragraph::new(line), layout[1]);
    }

    let pips: Vec<Span<'_>> = steps
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let glyph = if i == step_idx { "●" } else { "○" };
            let style = if i == step_idx {
                theme.style(Role::Section)
            } else {
                theme.style(Role::ForegroundDim)
            };
            Span::styled(format!("{glyph} "), style)
        })
        .collect();
    frame.render_widget(Paragraph::new(Line::from(pips)), layout[2]);

    let footer = Line::from(Span::styled(
        " Enter/→ next   ←/Backspace prev   Esc dismiss ",
        theme.style(Role::ForegroundDim),
    ));
    frame.render_widget(Paragraph::new(footer), layout[3]);
}

fn centre(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let x = area.x + (area.width - w) / 2;
    let y = area.y + (area.height - h) / 2;
    Rect::new(x, y, w, h)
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
    fn renders_nothing_when_inactive() {
        let app = App::new();
        let s = rendered(&app, 120, 40);
        assert!(!s.contains("tutorial"));
    }

    #[test]
    fn renders_without_panic() {
        let mut app = App::new();
        app.tutorial_step = Some(0);
        let s = rendered(&app, 120, 40);
        assert!(s.contains("tutorial"));
        assert!(s.contains("Welcome"));
        assert!(s.contains("Esc dismiss"));
    }

    #[test]
    fn renders_every_step() {
        let steps_len = steps().len();
        assert!(steps_len >= 7);
        for i in 0..steps_len {
            let mut app = App::new();
            app.tutorial_step = Some(i);
            let s = rendered(&app, 120, 40);
            assert!(s.contains("tutorial"), "step {i} missing tutorial title");
        }
    }
}
