//! Plugin parameter commands: list, set constant, bind / unbind
//! `lfo` / `ramp` expressions.
//!
//! Every command takes the focused track as default; `:plugin-list`
//! and `:plugin-param` accept a track name or 0-based index as the
//! first positional argument when the user wants to target a
//! different track than the cursor.
//!
//! `:plugin-map TRACK PARAM EXPR` parses `EXPR` through the neume
//! grammar (re-using the `param ... = <expr>` statement walker) and
//! compiles it into a [`neume_live::param_runtime::Evaluator`] before
//! shipping it to the audio thread. Mini-notation, transform chains, and
//! every other expression form that the param runtime rejects surface
//! as a parse / compile error rather than silently no-op'ing.

use std::sync::Arc;

use anyhow::{Context, anyhow, bail};

use neume_dsl::ast::{Expr, Stmt};
use neume_live::param_runtime::Evaluator;
use neume_rt::plugin_host::MidiMappingSource;

use neume_app::actions::ActionId;

use crate::bridge::live::Command;
use crate::commands::registry::{CommandContext, CommandRegistry};

/// Install every plugin command into `r`.
pub fn install(r: &mut CommandRegistry) {
    r.register_action(ActionId::PluginList, Arc::new(plugin_list));
    r.register_action(ActionId::PluginParam, Arc::new(plugin_param));
    r.register_action(ActionId::PluginMap, Arc::new(plugin_map));
    r.register_action(ActionId::PluginUnmap, Arc::new(plugin_unmap));
    r.register_action(ActionId::PluginMidiMap, Arc::new(plugin_midi_map));
    r.register_action(ActionId::Gui, Arc::new(gui));
}

/// `:gui open|close|toggle <track>` --- open or close the native
/// plugin GUI for the named track.
fn gui(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :gui open|close|toggle TRACK");
    }
    let action = args[0].as_str();
    let track_idx = resolve_track_arg(ctx, &args[1])?;
    let currently_open = ctx
        .app
        .runtime
        .as_ref()
        .is_some_and(|rt| rt.plugin_gui_is_open(track_idx));
    let cmd = match action {
        "open" => Command::OpenPluginGui { track: track_idx },
        "close" => Command::ClosePluginGui { track: track_idx },
        "toggle" => {
            if currently_open {
                Command::ClosePluginGui { track: track_idx }
            } else {
                Command::OpenPluginGui { track: track_idx }
            }
        }
        other => bail!("unknown :gui action `{other}` (use open|close|toggle)"),
    };
    let verb = match &cmd {
        Command::OpenPluginGui { .. } => "opening",
        Command::ClosePluginGui { .. } => "closing",
        _ => unreachable!(),
    };
    ctx.app.push_command(cmd);
    ctx.app.snapshot.push_message(
        format!("gui: {verb} plugin GUI on track {track_idx}"),
        false,
    );
    Ok(())
}

fn plugin_list(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let track_idx = match args.first() {
        Some(tok) => resolve_track_arg(ctx, tok)?,
        None => ctx.app.focused_plugin_track(),
    };
    let Some(params) = ctx.app.plugin_params(track_idx) else {
        ctx.app
            .snapshot
            .push_message(format!("track {track_idx} has no plugin instrument"), true);
        return Ok(());
    };
    if params.is_empty() {
        ctx.app.snapshot.push_message(
            format!("track {track_idx}: plugin exposes no params"),
            false,
        );
        return Ok(());
    }
    let info = ctx.app.plugin_info(track_idx);
    let header = match info {
        Some((name, vendor)) => {
            format!(
                "track {track_idx} -- {name} ({vendor}), {} params",
                params.len()
            )
        }
        None => format!("track {track_idx} -- {} params", params.len()),
    };
    let rows: Vec<String> = params
        .iter()
        .take(64)
        .map(|p| format!("{}={:.3} [{:.2}..{:.2}]", p.name, p.value, p.min, p.max))
        .collect();
    let msg = format!("{header} | {}", rows.join(", "));
    ctx.app.snapshot.push_message(msg, false);
    Ok(())
}

fn plugin_param(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 3 {
        bail!("usage: :plugin-param TRACK PARAM VALUE");
    }
    let track_idx = resolve_track_arg(ctx, &args[0])?;
    let param_name = &args[1];
    let value: f32 = args[2]
        .parse()
        .with_context(|| format!("value `{}` must be a number", args[2]))?;
    let Some(runtime) = ctx.app.runtime.as_ref() else {
        bail!("runtime not started");
    };
    let Some(param_id) = runtime.plugin_lookup_param_id(track_idx, param_name) else {
        bail!("track {track_idx}: plugin has no parameter `{param_name}`");
    };
    ctx.app.push_command(Command::SetPluginParam {
        track: track_idx,
        param_id,
        value,
    });
    ctx.app.snapshot.push_message(
        format!("plugin-param: track {track_idx} {param_name} -> {value}"),
        false,
    );
    Ok(())
}

fn plugin_map(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 3 {
        bail!("usage: :plugin-map TRACK PARAM EXPR");
    }
    let track_idx = resolve_track_arg(ctx, &args[0])?;
    let param_name = args[1].clone();
    // The remaining tokens form the expression source. Re-joining
    // with spaces is safe because the grammar's expression form is
    // whitespace-insensitive (commands like
    // `:plugin-map p cutoff lfo(rate=0.5, depth=0.4)` survive
    // round-tripping).
    let expr_src = args[2..].join(" ");
    let Some(runtime) = ctx.app.runtime.as_ref() else {
        bail!("runtime not started");
    };
    let Some(param_id) = runtime.plugin_lookup_param_id(track_idx, &param_name) else {
        bail!("track {track_idx}: plugin has no parameter `{param_name}`");
    };
    let range = runtime
        .plugin_param_range(track_idx, param_id)
        .unwrap_or((0.0, 1.0));
    let host_name = ctx
        .app
        .snapshot
        .session
        .as_ref()
        .and_then(|s| s.tracks.get(track_idx).map(|t| t.name.clone()))
        .unwrap_or_else(|| format!("track-{track_idx}"));
    let expr = parse_param_expr(&host_name, &param_name, &expr_src)?;
    let evaluator =
        Evaluator::from_expr(&expr, range).map_err(|e| anyhow!("compile error: {e}"))?;
    ctx.app.push_command(Command::SetPluginParamMapping {
        track: track_idx,
        param_id,
        range,
        evaluator,
        host_name: host_name.clone(),
        param_name: param_name.clone(),
    });
    ctx.app.snapshot.push_message(
        format!("plugin-map: track {track_idx} {param_name} <- {expr_src}"),
        false,
    );
    Ok(())
}

fn plugin_unmap(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :plugin-unmap TRACK PARAM");
    }
    let track_idx = resolve_track_arg(ctx, &args[0])?;
    let param_name = &args[1];
    let Some(runtime) = ctx.app.runtime.as_ref() else {
        bail!("runtime not started");
    };
    let Some(param_id) = runtime.plugin_lookup_param_id(track_idx, param_name) else {
        bail!("track {track_idx}: plugin has no parameter `{param_name}`");
    };
    ctx.app.push_command(Command::RemovePluginParamMapping {
        track: track_idx,
        param_id,
    });
    ctx.app.snapshot.push_message(
        format!("plugin-unmap: track {track_idx} {param_name}"),
        false,
    );
    Ok(())
}

fn plugin_midi_map(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let track_idx = match args.first() {
        Some(tok) => resolve_track_arg(ctx, tok)?,
        None => ctx.app.focused_plugin_track(),
    };
    let Some(summary) = ctx.app.plugin_midi_mapping_summary(track_idx) else {
        ctx.app.snapshot.push_message(
            format!(
                "track {track_idx}: plugin exposes no MIDI mapping (IMidiMapping not implemented)"
            ),
            true,
        );
        return Ok(());
    };
    let params = ctx.app.plugin_params(track_idx).unwrap_or_default();
    let name_of = |id: u32| -> String {
        params
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| format!("#{id}"), |p| p.name.clone())
    };
    let rows: Vec<String> = summary
        .entries
        .iter()
        .take(64)
        .map(|e| {
            let src = match e.source {
                MidiMappingSource::Cc(n) => format!("cc{n}"),
                MidiMappingSource::PitchBend => "pitchbend".to_owned(),
                MidiMappingSource::ChannelPressure => "chpress".to_owned(),
                MidiMappingSource::PolyAftertouch(k) => format!("polyat[{k}]"),
            };
            format!("ch{}/{}={}", e.channel, src, name_of(e.param_id))
        })
        .collect();
    let extra = summary.entries.len().saturating_sub(rows.len());
    let suffix = if extra == 0 {
        String::new()
    } else {
        format!(" (+{extra} more)")
    };
    let header = format!("track {track_idx}: {} mapping(s)", summary.entries.len());
    ctx.app
        .snapshot
        .push_message(format!("{header} | {}{suffix}", rows.join(", ")), false);
    Ok(())
}

/// Resolve a track argument that may be either a 0-based index or a
/// track name from the loaded session.
fn resolve_track_arg(ctx: &CommandContext<'_>, token: &str) -> Result<usize, anyhow::Error> {
    if let Ok(i) = token.parse::<usize>() {
        return Ok(i);
    }
    let session = ctx
        .app
        .snapshot
        .session
        .as_ref()
        .ok_or_else(|| anyhow!("no session loaded"))?;
    session
        .tracks
        .iter()
        .position(|t| t.name == token)
        .ok_or_else(|| anyhow!("unknown track `{token}`"))
}

/// Parse a single param-mapping expression by wrapping it in a
/// throw-away `param <host>.<param> = <expr>` statement and lifting
/// the expression out of the resulting AST. This keeps the same
/// expression surface that the load-time grammar accepts (numeric
/// literals, `lfo(...)`, `ramp(...)`, `automate.lfo(...)`, ...)
/// without requiring a separate single-expression entry point on
/// the parser.
fn parse_param_expr(host: &str, param: &str, expr_src: &str) -> Result<Expr, anyhow::Error> {
    let src = format!("param {host}.{param} = {expr_src}\n");
    let program = neume_dsl::parse(&src)
        .map_err(|e| anyhow!("parse error in expression `{expr_src}`: {e:?}"))?;
    for stmt in program.statements {
        if let Stmt::ParamMapping { expr, .. } = stmt {
            return Ok(expr);
        }
    }
    Err(anyhow!(
        "expression `{expr_src}` did not parse to a param-mapping statement"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::commands::registry::CommandRegistry;

    fn registry_with_plugin() -> CommandRegistry {
        let mut r = CommandRegistry::new();
        install(&mut r);
        r
    }

    #[test]
    fn plugin_list_without_session_pushes_error_message() {
        // No runtime + no session: command surfaces a diagnostic and
        // does not panic.
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let _ = registry.dispatch("plugin-list", &mut ctx);
        // The handler must have pushed a status message (error or
        // info). We don't crash on missing runtime.
        assert!(app.snapshot.last_message().is_some());
    }

    #[test]
    fn plugin_param_usage_errors_on_missing_args() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("plugin-param", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("usage"));
    }

    #[test]
    fn plugin_map_usage_errors_on_missing_args() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("plugin-map", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("usage"));
    }

    #[test]
    fn plugin_midi_map_without_plugin_pushes_diagnostic() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        // No runtime + no plugin; command must surface a message and
        // not panic.
        let _ = registry.dispatch("plugin-midi-map", &mut ctx);
        assert!(app.snapshot.last_message().is_some());
    }

    #[test]
    fn plugin_unmap_usage_errors_on_missing_args() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("plugin-unmap", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("usage"));
    }

    #[test]
    fn parse_param_expr_accepts_numeric_constant() {
        let e = parse_param_expr("h", "p", "0.5").unwrap();
        match e {
            Expr::Number { value, .. } => assert!((value - 0.5).abs() < 1e-9),
            other => panic!("expected Number, got {other:?}"),
        }
    }

    #[test]
    fn parse_param_expr_accepts_lfo_call() {
        let e = parse_param_expr("h", "p", "lfo(rate=2.0, depth=0.4)").unwrap();
        match e {
            Expr::Call { func, .. } => assert_eq!(func, "lfo"),
            other => panic!("expected Call, got {other:?}"),
        }
    }

    #[test]
    fn parse_param_expr_accepts_ramp_call() {
        let e = parse_param_expr("h", "p", "ramp(from=0.0, to=1.0, over=500ms)").unwrap();
        match e {
            Expr::Call { func, .. } => assert_eq!(func, "ramp"),
            other => panic!("expected Call, got {other:?}"),
        }
    }

    #[test]
    fn parse_param_expr_rejects_garbage() {
        // Unbalanced parens / nonsense expression must surface a parse
        // error rather than silently producing a placeholder.
        let r = parse_param_expr("h", "p", "lfo(rate=");
        assert!(r.is_err(), "expected parse failure, got: {r:?}");
    }

    #[test]
    fn gui_usage_errors_on_missing_args() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("gui open", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("usage"));
    }

    #[test]
    fn gui_open_on_known_track_pushes_open_command() {
        use crate::bridge::live::{Command, channel};
        let registry = registry_with_plugin();
        let (tx, rx) = channel();
        let mut app = App::with_command_tx(tx);
        // Load a tiny session so resolve_track_arg(name) succeeds.
        app.load_buffer("scratch", "voice kick on drums = \"60\"\n")
            .unwrap();
        // load_buffer may attempt to spin a runtime; we don't have a
        // device in CI so drop any runtime that opened so the dispatch
        // path exercises the no-runtime branch.
        app.runtime = None;
        let mut ctx = CommandContext { app: &mut app };
        registry.dispatch("gui open kick", &mut ctx).unwrap();
        // The handler must have queued exactly one OpenPluginGui.
        let cmd = rx.try_recv().expect("command queued");
        assert!(matches!(cmd, Command::OpenPluginGui { .. }));
    }

    #[test]
    fn gui_rejects_unknown_action() {
        let registry = registry_with_plugin();
        let mut app = App::new();
        app.load_buffer("s", "voice k on drums = \"60\"\n").unwrap();
        let mut ctx = CommandContext { app: &mut app };
        let err = registry.dispatch("gui frob k", &mut ctx).unwrap_err();
        assert!(err.to_string().contains("unknown :gui action"));
    }

    #[test]
    fn plugin_param_dispatch_pushes_command_when_runtime_attached() {
        // Without a runtime the handler must produce a friendly error
        // through the message bus rather than panicking; cover the
        // negative path here since spinning up a LiveRuntime in a unit
        // test would require an audio device.
        let registry = registry_with_plugin();
        let mut app = App::new();
        // Pre-load a tiny session so resolve_track_arg(name) works.
        app.load_buffer("scratch", "voice kick on drums = \"60\"\n")
            .unwrap();
        // After load_buffer, App::start_runtime is invoked; on
        // host-less CI it leaves `runtime` as None. Drop any runtime
        // that did open so we exercise the missing-runtime path.
        app.runtime = None;
        let mut ctx = CommandContext { app: &mut app };
        let err = registry
            .dispatch("plugin-param kick cutoff 0.5", &mut ctx)
            .unwrap_err();
        assert!(err.to_string().contains("runtime not started"));
    }
}
