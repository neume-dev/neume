//! `:midi-clock` command. Reports the current binding and rewrites
//! the source buffer to set / unset `@midi-clock` declarations.
//!
//! Forms:
//!
//! - `:midi-clock` - print the current status (master/slave port +
//!   live PLL BPM when slaved).
//! - `:midi-clock master on '<port>'` - rewrite the source buffer to
//!   bind master mode on `<port>`.
//! - `:midi-clock slave on '<port>'` - rewrite the source buffer to
//!   bind slave mode on `<port>`.
//! - `:midi-clock off` - remove every `@midi-clock` line from the
//!   source buffer.
//!
//! Changes affect the source buffer immediately and the live runtime
//! on the next `:run` / restart. Hot-swapping the underlying midir
//! connection without a runtime restart isn't currently supported.

use std::sync::Arc;

use anyhow::{anyhow, bail};

use neume_app::actions::ActionId;

use crate::commands::registry::{CommandContext, CommandRegistry};

/// Install the `:midi-clock` command into `r`.
pub fn install(r: &mut CommandRegistry) {
    r.register_action(ActionId::MidiClock, Arc::new(handle));
}

fn handle(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.is_empty() {
        return status(ctx);
    }
    match args[0].as_str() {
        "off" | "none" => {
            set_lines(ctx, &[]);
            Ok(())
        }
        "master" | "slave" => {
            // expected form: <role> on '<port>'
            let on_kw = args
                .get(1)
                .ok_or_else(|| anyhow!("usage: :midi-clock {} on '<port>'", args[0]))?;
            if on_kw != "on" {
                bail!("usage: :midi-clock {} on '<port>'", args[0]);
            }
            let port = args
                .get(2)
                .ok_or_else(|| anyhow!("usage: :midi-clock {} on '<port>'", args[0]))?;
            let role = &args[0];
            let line = format!("@midi-clock {role} on '{port}'");
            set_lines(ctx, &[line]);
            Ok(())
        }
        other => bail!("unknown :midi-clock sub-command `{other}`"),
    }
}

fn status(ctx: &mut CommandContext<'_>) -> Result<(), anyhow::Error> {
    let runtime = ctx
        .app
        .runtime
        .as_ref()
        .ok_or_else(|| anyhow!("runtime not running; press F5 to start"))?;
    let mut parts: Vec<String> = Vec::new();
    if runtime.has_clock_master() {
        parts.push("master active".to_owned());
    }
    if let Some(snap) = runtime.clock_in_snapshot() {
        use std::sync::atomic::Ordering;
        let locked = snap.locked.load(Ordering::Relaxed);
        let bpm = snap.estimated_bpm();
        if locked && bpm > 1.0 {
            parts.push(format!("slave locked at {bpm:.2} BPM"));
        } else {
            parts.push("slave acquiring lock".to_owned());
        }
    }
    if parts.is_empty() {
        parts.push("no MIDI-clock binding".to_owned());
    }
    ctx.app.snapshot.push_message(parts.join("; "), false);
    Ok(())
}

/// Rewrite the source buffer: strip every existing `@midi-clock`
/// line, then insert `lines` immediately after the leading directive
/// block (or at the top if there are none). The source is left as
/// the user-editable buffer; the user can `:save` and `:parse` to
/// apply.
fn set_lines(ctx: &mut CommandContext<'_>, lines: &[String]) {
    let buffer = ctx.app.source.lines().to_vec();
    let mut out: Vec<String> = Vec::with_capacity(buffer.len() + lines.len());
    let mut inserted = false;
    // Find the first non-blank, non-comment, non-@-directive line so
    // we know where to inject the new @midi-clock decls; injecting at
    // the top would shadow the user's `@bpm` block visually.
    let inject_at = buffer
        .iter()
        .position(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && !t.starts_with('@')
        })
        .unwrap_or(buffer.len());

    for (i, line) in buffer.iter().enumerate() {
        if line.trim_start().starts_with("@midi-clock") {
            continue;
        }
        if i == inject_at && !inserted {
            for new_line in lines {
                out.push(new_line.clone());
            }
            inserted = true;
        }
        out.push(line.clone());
    }
    if !inserted {
        for new_line in lines {
            out.push(new_line.clone());
        }
    }

    ctx.app.replace_source_text(&out.join("\n"));
    let msg = if lines.is_empty() {
        "midi-clock: cleared (restart runtime to apply)".to_owned()
    } else {
        format!(
            "midi-clock: set {} (save + restart runtime to apply)",
            lines.join("; ")
        )
    };
    ctx.app.snapshot.push_message(msg, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::commands::registry::CommandRegistry;

    fn registry_with_midi_clock() -> CommandRegistry {
        let mut r = CommandRegistry::new();
        install(&mut r);
        r
    }

    #[test]
    fn off_with_no_existing_decls_is_noop() {
        let mut app = App::new();
        app.source = tui_textarea::TextArea::new(vec!["@bpm 120".into()]);
        let mut ctx = CommandContext { app: &mut app };
        registry_with_midi_clock()
            .dispatch("midi-clock off", &mut ctx)
            .unwrap();
        let lines = ctx.app.source.lines();
        assert_eq!(lines, ["@bpm 120"]);
    }

    #[test]
    fn off_strips_existing_midi_clock_lines() {
        let mut app = App::new();
        app.source = tui_textarea::TextArea::new(vec![
            "@bpm 120".into(),
            "@midi-clock master on 'IAC'".into(),
            "voice k on d = \"bd\"".into(),
        ]);
        let mut ctx = CommandContext { app: &mut app };
        registry_with_midi_clock()
            .dispatch("midi-clock off", &mut ctx)
            .unwrap();
        let lines: Vec<String> = ctx.app.source.lines().to_vec();
        assert!(lines.iter().all(|l| !l.contains("@midi-clock")));
    }

    #[test]
    fn master_command_injects_decl_before_first_body_line() {
        let mut app = App::new();
        app.source =
            tui_textarea::TextArea::new(vec!["@bpm 120".into(), "voice k on d = \"bd\"".into()]);
        let mut ctx = CommandContext { app: &mut app };
        registry_with_midi_clock()
            .dispatch("midi-clock master on 'IAC Driver Bus 1'", &mut ctx)
            .unwrap();
        let lines: Vec<String> = ctx.app.source.lines().to_vec();
        assert!(
            lines
                .iter()
                .any(|l| l == "@midi-clock master on 'IAC Driver Bus 1'"),
            "expected master decl in buffer, got {lines:?}",
        );
    }

    #[test]
    fn slave_command_replaces_master_decl() {
        let mut app = App::new();
        app.source = tui_textarea::TextArea::new(vec![
            "@bpm 120".into(),
            "@midi-clock master on 'IAC'".into(),
            "voice k on d = \"bd\"".into(),
        ]);
        let mut ctx = CommandContext { app: &mut app };
        registry_with_midi_clock()
            .dispatch("midi-clock slave on 'Octa'", &mut ctx)
            .unwrap();
        let lines: Vec<String> = ctx.app.source.lines().to_vec();
        assert!(
            lines.iter().any(|l| l == "@midi-clock slave on 'Octa'"),
            "expected slave decl in buffer, got {lines:?}",
        );
        assert!(
            !lines.iter().any(|l| l.contains("master")),
            "master decl should have been removed, got {lines:?}",
        );
    }

    #[test]
    fn missing_role_args_errors() {
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry_with_midi_clock()
            .dispatch("midi-clock master", &mut ctx)
            .unwrap_err();
        assert!(err.to_string().contains("usage"));
    }
}
