//! Single-line status bar.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::theme::Role;

/// Render the status bar.
pub fn draw(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let theme = &app.theme;
    let stmts = app
        .snapshot
        .program
        .as_ref()
        .map_or(0, |p| p.statements.len());
    let voices = app.snapshot.schedule.as_ref().map_or(0, |s| s.voices.len());
    let msg = app.snapshot.last_message().cloned();
    let mut spans = vec![
        Span::styled(format!(" {stmts} stmts "), theme.style(Role::ForegroundDim)),
        Span::styled(format!(" {voices} voices "), theme.style(Role::Voice)),
        Span::styled(
            format!(" focus={} ", app.focus_label()),
            theme.style(Role::ForegroundDim),
        ),
    ];
    // Feature-count badges: surface the deeper DSL surface so a
    // glance at the status bar tells the operator what's live in the
    // current program. Each badge is suppressed when zero.
    if let Some(s) = app.snapshot.schedule.as_ref() {
        if !s.title.is_empty() {
            spans.push(Span::styled(
                format!(" \u{201C}{}\u{201D} ", s.title),
                theme.style(Role::Motif),
            ));
        }
        if !s.cues.is_empty() || !s.cue_triggers.is_empty() {
            spans.push(Span::styled(
                format!(" {} cues ({} auto) ", s.cues.len(), s.cue_triggers.len()),
                theme.style(Role::Section),
            ));
        }
        if !s.modulations.is_empty() {
            spans.push(Span::styled(
                format!(" {} LFOs ", s.modulations.len()),
                theme.style(Role::Transform),
            ));
        }
        if !s.automations.is_empty() {
            spans.push(Span::styled(
                format!(" {} autos ", s.automations.len()),
                theme.style(Role::Transform),
            ));
        }
    }
    if let Some(runtime) = app.runtime.as_ref() {
        let output = &runtime.audio_report().negotiated.output;
        let active = app.snapshot.runtime.voice_count;
        spans.push(Span::styled(
            format!(
                " audio {} Hz {}ch {}:{} ",
                output.sample_rate_hz,
                output.channels,
                output.device.backend,
                output.device.backend_device_id
            ),
            theme.style(Role::Clock),
        ));
        let fallback_count = runtime.audio_report().fallbacks.len();
        if fallback_count > 0 {
            spans.push(Span::styled(
                format!(" {fallback_count} audio fallback(s) "),
                theme.style(Role::Error),
            ));
        }
        let ports = runtime.external_midi_ports();
        let source = if ports.is_empty() {
            " synth ".to_owned()
        } else {
            format!(" synth + midi:{} ", ports.join(","))
        };
        spans.push(Span::styled(source, theme.style(Role::Device)));
        spans.push(Span::styled(
            format!(" {active} voices live "),
            theme.style(Role::Voice),
        ));
        let guis = runtime.plugin_gui_open_count();
        if guis > 0 {
            spans.push(Span::styled(
                format!(" [gui:{guis}] "),
                theme.style(Role::Transform),
            ));
        }
        // MIDI-clock badges. The master arrow points right (we drive
        // out); the slave arrow points left (we receive in). The
        // slave badge also surfaces the live PLL BPM estimate when
        // the loop is locked.
        if runtime.has_clock_master() {
            spans.push(Span::styled(
                " [MCK\u{2192}] ".to_owned(),
                theme.style(Role::Clock),
            ));
        }
        if let Some(snap) = runtime.clock_in_snapshot() {
            use std::sync::atomic::Ordering;
            let locked = snap.locked.load(Ordering::Relaxed);
            let bpm = snap.estimated_bpm();
            let badge = if locked && bpm > 1.0 {
                format!(" [MCK\u{2190} {bpm:5.1}] ")
            } else {
                " [MCK\u{2190} ---] ".to_owned()
            };
            spans.push(Span::styled(badge, theme.style(Role::Clock)));
        }
    } else {
        spans.push(Span::styled(
            " runtime: off ".to_owned(),
            theme.style(Role::ForegroundDim),
        ));
    }
    if app.runtime.is_some()
        || app.snapshot.runtime.audio_dropouts > 0
        || app.snapshot.runtime.audio_cpu_load > 0.0
    {
        let cpu_style = if app.snapshot.runtime.audio_cpu_load >= 0.8 {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::styled(
            format!(" cpu {:4.1}% ", app.snapshot.runtime.audio_cpu_load * 100.0),
            cpu_style,
        ));
        let dropout_style = if app.snapshot.runtime.audio_dropouts > 0 {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::styled(
            format!(" dropouts {} ", app.snapshot.runtime.audio_dropouts),
            dropout_style,
        ));
    }
    if app.snapshot.runtime.audio_recovery_active {
        spans.push(Span::styled(
            " AUDIO FAULT: stopped; recovery required ".to_owned(),
            theme.style(Role::Error),
        ));
    }
    if let Some(report) = app.snapshot.runtime.audio_recovery_report.as_ref() {
        spans.push(Span::styled(
            audio_recovery_report_label(report),
            if report.transport_and_session_revision_preserved {
                theme.style(Role::StatusOk)
            } else {
                theme.style(Role::Error)
            },
        ));
    }
    // Project drift marker: a `[*]` badge shows when the live state
    // has diverged from the last saved / loaded `.neume-project`.
    // Mirrors editor "modified since save" semantics; absent when no
    // project is bound.
    if app.project_path.is_some() {
        if app.project_drift {
            spans.push(Span::styled(
                " [*] project drift ".to_owned(),
                theme
                    .style(Role::Error)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                " project clean ".to_owned(),
                theme.style(Role::StatusOk),
            ));
        }
    }
    // Click-track indicator. Solid `[click]` when enabled, dimmed
    // `[click]` placeholder when off so the operator can see at a
    // glance whether `:click on` has taken effect.
    let click_style = if app.snapshot.click_enabled {
        theme
            .style(Role::Clock)
            .add_modifier(ratatui::style::Modifier::BOLD)
    } else {
        theme.style(Role::ForegroundDim)
    };
    spans.push(Span::styled(" [click] ", click_style));
    // Prompt: when the transport is stopped, surface the universal
    // play key so a fresh user has a one-glance answer to "how do I
    // hear this?". When playing, surface the rewind key instead.
    let prompt = if app.snapshot.effective_playing() {
        " F5 stop  F6 rewind "
    } else {
        " F5 play  F1 help "
    };
    spans.push(Span::styled(
        prompt,
        theme
            .style(Role::Section)
            .add_modifier(ratatui::style::Modifier::BOLD),
    ));
    if let Some(m) = msg {
        let style = if m.error {
            theme.style(Role::Error)
        } else {
            theme.style(Role::StatusOk)
        };
        spans.push(Span::styled(format!(" • {} ", m.text), style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn audio_recovery_report_label(report: &neume_rt::AudioRecoveryReport) -> String {
    recovery_report_label(
        report.gap_ns,
        report.operator_approved_change,
        report.transport_and_session_revision_preserved,
        report.stale_commands_discarded_before_report,
        report.stale_input_events_discarded_before_report,
    )
}

fn recovery_report_label(
    gap_ns: u64,
    operator_approved_change: bool,
    transport_and_session_revision_preserved: bool,
    stale_commands_discarded_before_report: usize,
    stale_input_events_discarded_before_report: usize,
) -> String {
    let configuration = if operator_approved_change {
        "approved-change"
    } else {
        "exact"
    };
    let transport_and_session_revision = if transport_and_session_revision_preserved {
        "preserved"
    } else {
        "changed"
    };
    format!(
        " audio last-gap={:.3}ms config={configuration} transport_and_session_revision={transport_and_session_revision} stale_commands_before_report={} stale_input_events_before_report={} ",
        gap_ns as f64 / 1_000_000.0,
        stale_commands_discarded_before_report,
        stale_input_events_discarded_before_report,
    )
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
        let s = rendered(&app, 120, 1);
        assert!(s.contains("stmts"));
        assert!(s.contains("voices"));
    }

    #[test]
    fn shows_play_prompt_when_stopped() {
        let app = App::new();
        let s = rendered(&app, 120, 1);
        assert!(s.contains("F5 play"));
        assert!(s.contains("F1 help"));
    }

    #[test]
    fn shows_stop_prompt_when_playing() {
        let mut app = App::new();
        app.snapshot.request_playing(true);
        let s = rendered(&app, 120, 1);
        assert!(s.contains("F5 stop"));
        assert!(s.contains("F6 rewind"));
    }

    #[test]
    fn shows_published_audio_health() {
        let mut app = App::new();
        let mut runtime = app.snapshot.runtime.clone();
        runtime.audio_cpu_load = 0.375;
        runtime.audio_dropouts = 4;
        app.snapshot.install_runtime(runtime);
        let s = rendered(&app, 240, 1);
        assert!(s.contains("cpu 37.5%"));
        assert!(s.contains("dropouts 4"));
    }

    #[test]
    fn active_audio_fault_is_visible_without_color() {
        let mut app = App::new();
        app.snapshot.runtime.audio_recovery_active = true;
        let s = rendered(&app, 240, 1);
        assert!(s.contains("AUDIO FAULT"));
        assert!(s.contains("recovery required"));
    }

    #[test]
    fn recovery_report_label_names_exact_preservation_evidence_and_drained_input() {
        let label = recovery_report_label(2_500_000, true, true, 3, 4);
        assert_eq!(
            label,
            " audio last-gap=2.500ms config=approved-change transport_and_session_revision=preserved stale_commands_before_report=3 stale_input_events_before_report=4 "
        );
    }
}
