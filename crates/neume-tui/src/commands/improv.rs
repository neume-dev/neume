//! Improv-mode commands: transport, launch, mixer, kernel.

use std::sync::Arc;

use anyhow::{anyhow, bail};
use neume_live::LaunchQuantize;

use crate::bridge::live::Command;
use crate::commands::registry::{CommandContext, CommandRegistry};

/// Install every improv command into `r`.
pub fn install(r: &mut CommandRegistry) {
    r.register("play", &[], Arc::new(|ctx, _| {
        ctx.app.snapshot.transport.playing = true;
        ctx.app.push_command(Command::Play);
        ctx.app.snapshot.push_message("play", false);
        Ok(())
    }));
    r.register("stop", &[], Arc::new(|ctx, _| {
        ctx.app.snapshot.transport.playing = false;
        ctx.app.push_command(Command::Stop);
        ctx.app.snapshot.push_message("stop", false);
        Ok(())
    }));
    r.register("rewind", &[], Arc::new(|ctx, _| {
        ctx.app.snapshot.transport.tick = 0;
        ctx.app.push_command(Command::Rewind);
        Ok(())
    }));
    r.register("bpm", &[], Arc::new(|ctx, args| {
        let bpm: f64 = args
            .first()
            .ok_or_else(|| anyhow!("usage: :bpm N"))?
            .parse()
            .map_err(|e| anyhow!("bpm parse: {e}"))?;
        ctx.app.snapshot.transport.bpm = bpm;
        ctx.app.push_command(Command::SetBpm(bpm));
        Ok(())
    }));
    r.register("meter", &[], Arc::new(|ctx, args| {
        let spec = args.first().ok_or_else(|| anyhow!("usage: :meter N/M"))?;
        let (n, d) = spec
            .split_once('/')
            .ok_or_else(|| anyhow!("meter must be like 4/4"))?;
        let n: u32 = n.parse().map_err(|e| anyhow!("meter parse: {e}"))?;
        let d: u32 = d.parse().map_err(|e| anyhow!("meter parse: {e}"))?;
        ctx.app.snapshot.transport.beats_per_bar = n;
        ctx.app.snapshot.transport.beat_unit = d;
        ctx.app.push_command(Command::SetMeter(n, d));
        Ok(())
    }));
    r.register("quantize", &[], Arc::new(|ctx, args| {
        let raw = args
            .first()
            .ok_or_else(|| anyhow!("usage: :quantize none|1/16|1/4|1/2|1"))?;
        let q = parse_quantize(raw)?;
        ctx.app.improv.quantize = q;
        ctx.app.push_command(Command::SetLaunchQuantize(q));
        Ok(())
    }));
    r.register("launch", &[], Arc::new(launch));
    r.register("rec", &[], Arc::new(rec));
    r.register("mute", &[], Arc::new(|ctx, args| {
        let track = parse_track(args, ctx)?;
        ctx.app.push_command(Command::ToggleMute { track });
        Ok(())
    }));
    r.register("solo", &[], Arc::new(|ctx, args| {
        let track = parse_track(args, ctx)?;
        ctx.app.push_command(Command::ToggleSolo { track });
        Ok(())
    }));
    r.register("vol", &[], Arc::new(|ctx, args| {
        if args.len() < 2 {
            bail!("usage: :vol TRACK DB");
        }
        let track = parse_track(&args[..1], ctx)?;
        let db: f32 = args[1].parse().map_err(|e| anyhow!("db parse: {e}"))?;
        ctx.app.push_command(Command::SetVolume { track, db });
        Ok(())
    }));
    r.register("pan", &[], Arc::new(|ctx, args| {
        if args.len() < 2 {
            bail!("usage: :pan TRACK PAN");
        }
        let track = parse_track(&args[..1], ctx)?;
        let pan: f32 = args[1].parse().map_err(|e| anyhow!("pan parse: {e}"))?;
        ctx.app.push_command(Command::SetPan {
            track,
            pan: pan.clamp(-1.0, 1.0),
        });
        Ok(())
    }));
    r.register("send", &[], Arc::new(|ctx, args| {
        // Three forms:
        //   :send TRACK SEND_INDEX AMOUNT_DB           (adjust)
        //   :send-add TRACK TARGET AMOUNT_DB [pre|post] (insert)
        //   :send-mode TRACK SEND_INDEX pre|post
        //   :send-enable TRACK SEND_INDEX on|off
        //   :send-remove TRACK SEND_INDEX
        // This single registration handles the "adjust" form.
        if args.len() < 3 {
            bail!("usage: :send TRACK SEND_INDEX AMOUNT_DB");
        }
        let track = parse_track(&args[..1], ctx)?;
        let send_index: usize = args[1]
            .parse()
            .map_err(|e| anyhow!("send index parse: {e}"))?;
        let amount_db: f32 = if args[2].eq_ignore_ascii_case("off")
            || args[2].eq_ignore_ascii_case("-inf")
        {
            f32::NEG_INFINITY
        } else {
            args[2].parse().map_err(|e| anyhow!("dB parse: {e}"))?
        };
        ctx.app.push_command(Command::SetSendAmount {
            track,
            send_index,
            amount_db,
        });
        Ok(())
    }));
    r.register("send-add", &[], Arc::new(|ctx, args| {
        if args.len() < 3 {
            bail!("usage: :send-add TRACK TARGET AMOUNT_DB [pre|post]");
        }
        let track = parse_track(&args[..1], ctx)?;
        let target = parse_track(&args[1..2], ctx)?;
        let amount_db: f32 = args[2].parse().map_err(|e| anyhow!("dB parse: {e}"))?;
        let mode = if args.len() >= 4 {
            parse_send_mode(&args[3])?
        } else {
            neume_live::SendMode::Post
        };
        ctx.app.push_command(Command::AddSend {
            track,
            target,
            amount_db,
            mode,
        });
        Ok(())
    }));
    r.register("send-remove", &[], Arc::new(|ctx, args| {
        if args.len() < 2 {
            bail!("usage: :send-remove TRACK SEND_INDEX");
        }
        let track = parse_track(&args[..1], ctx)?;
        let send_index: usize = args[1]
            .parse()
            .map_err(|e| anyhow!("send index parse: {e}"))?;
        ctx.app.push_command(Command::RemoveSend { track, send_index });
        Ok(())
    }));
    r.register("send-mode", &[], Arc::new(|ctx, args| {
        if args.len() < 3 {
            bail!("usage: :send-mode TRACK SEND_INDEX pre|post");
        }
        let track = parse_track(&args[..1], ctx)?;
        let send_index: usize = args[1]
            .parse()
            .map_err(|e| anyhow!("send index parse: {e}"))?;
        let mode = parse_send_mode(&args[2])?;
        ctx.app.push_command(Command::SetSendMode {
            track,
            send_index,
            mode,
        });
        Ok(())
    }));
    r.register("send-enable", &[], Arc::new(|ctx, args| {
        if args.len() < 3 {
            bail!("usage: :send-enable TRACK SEND_INDEX on|off");
        }
        let track = parse_track(&args[..1], ctx)?;
        let send_index: usize = args[1]
            .parse()
            .map_err(|e| anyhow!("send index parse: {e}"))?;
        let enabled = match args[2].to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => true,
            "off" | "false" | "0" => false,
            other => bail!("expected on|off, got `{other}`"),
        };
        ctx.app.push_command(Command::SetSendEnabled {
            track,
            send_index,
            enabled,
        });
        Ok(())
    }));
    r.register("stop-track", &[], Arc::new(|ctx, args| {
        let track = parse_track(args, ctx)?;
        ctx.app.push_command(Command::StopTrack { track });
        Ok(())
    }));
    r.register("tap", &[], Arc::new(|ctx, _| {
        let now = elapsed_seconds();
        if let Some(bpm) = ctx.app.improv.record_tap(now) {
            ctx.app.snapshot.transport.bpm = bpm;
            ctx.app.push_command(Command::SetBpm(bpm));
            ctx.app
                .snapshot
                .push_message(format!("tap: {bpm:.2} BPM"), false);
        } else {
            ctx.app.snapshot.push_message("tap recorded", false);
        }
        Ok(())
    }));
    r.register("save-snapshot", &[], Arc::new(|ctx, args| {
        save_snapshot(ctx, args)
    }));
    r.register("load-snapshot", &[], Arc::new(|ctx, args| {
        load_snapshot(ctx, args)
    }));
    r.register("audio-device", &["dev"], Arc::new(audio_device));
    r.register("synth-program", &["prog"], Arc::new(synth_program));
    r.register("cue", &[], Arc::new(fire_cue));
}

fn fire_cue(
    ctx: &mut crate::commands::registry::CommandContext<'_>,
    args: &[String],
) -> Result<(), anyhow::Error> {
    let name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :cue NAME"))?
        .clone();
    let Some(runtime) = ctx.app.runtime.as_ref() else {
        bail!("runtime not started");
    };
    runtime.fire_cue(name.clone());
    ctx.app
        .snapshot
        .push_message(format!("cue fired: {name}"), false);
    Ok(())
}

fn audio_device(
    ctx: &mut crate::commands::registry::CommandContext<'_>,
    args: &[String],
) -> Result<(), anyhow::Error> {
    // `:audio-device` or `:audio-device list` -> print devices.
    // `:audio-device <name>` -> currently a placeholder: cpal lets us
    // select a device at open time only; switching at runtime requires
    // a runtime restart, which we do not yet expose through the
    // command channel.
    use cpal::traits::{DeviceTrait, HostTrait};
    let listing = args.first().is_none_or(|s| s == "list");
    if listing {
        let host = cpal::default_host();
        let mut lines = Vec::new();
        lines.push(format!("host: {}", host.id().name()));
        if let Some(default) = host.default_output_device() {
            let name = default
                .description()
                .map_or_else(|_| "<unnamed>".to_owned(), |d| d.to_string());
            lines.push(format!("default output: {name}"));
        }
        lines.push("output devices:".to_owned());
        match host.output_devices() {
            Ok(devices) => {
                for d in devices {
                    let name = d
                        .description()
                        .map_or_else(|_| "<unnamed>".to_owned(), |d| d.to_string());
                    lines.push(format!("  - {name}"));
                }
            }
            Err(e) => lines.push(format!("  (error listing: {e})")),
        }
        ctx.app.snapshot.popup = Some(lines.join("\n"));
        ctx.app
            .snapshot
            .push_message(format!("audio devices ({} entries)", lines.len() - 3), false);
        return Ok(());
    }
    // Future: support `:audio-device <name>` by restarting the
    // runtime against the requested device.
    bail!("device-switching not yet supported; use `:audio-device list`")
}

fn synth_program(
    ctx: &mut crate::commands::registry::CommandContext<'_>,
    args: &[String],
) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :synth-program TRACK PRESET");
    }
    let track = parse_track(&args[..1], ctx)?;
    let preset = args[1].clone();
    let Some(session) = ctx.app.snapshot.session.as_ref() else {
        bail!("no session loaded");
    };
    let Some(t) = session.tracks.get(track) else {
        bail!("track {track} out of range");
    };
    let channel = t.midi_channel;
    let Some(runtime) = ctx.app.runtime.as_ref() else {
        bail!("runtime not started");
    };
    runtime.set_synth_program(channel, &preset);
    ctx.app
        .snapshot
        .push_message(format!("synth program: track {track} -> '{preset}'"), false);
    Ok(())
}

fn parse_send_mode(raw: &str) -> Result<neume_live::SendMode, anyhow::Error> {
    match raw.to_ascii_lowercase().as_str() {
        "pre" => Ok(neume_live::SendMode::Pre),
        "post" => Ok(neume_live::SendMode::Post),
        other => bail!("expected pre|post, got `{other}`"),
    }
}

fn parse_quantize(raw: &str) -> Result<LaunchQuantize, anyhow::Error> {
    Ok(match raw {
        "none" => LaunchQuantize::None,
        "1/16" => LaunchQuantize::Sixteenth,
        "1/4" => LaunchQuantize::Beat,
        "1/2" => LaunchQuantize::HalfBar,
        "1" => LaunchQuantize::Bar,
        other => bail!("unknown quantize `{other}`"),
    })
}

fn launch(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let scene_name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :launch SCENE [TRACK]"))?;
    let session = ctx
        .app
        .snapshot
        .session
        .as_ref()
        .ok_or_else(|| anyhow!("no session loaded"))?;
    let scene = resolve_scene(session, scene_name)?;
    if let Some(track_tok) = args.get(1) {
        let track = resolve_track(session, track_tok)?;
        ctx.app.push_command(Command::LaunchClip { track, scene });
    } else {
        ctx.app.push_command(Command::LaunchScene { scene });
    }
    Ok(())
}

fn rec(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let sub = args
        .first()
        .ok_or_else(|| anyhow!("usage: :rec arm|disarm TRACK"))?;
    let track = parse_track(&args[1..], ctx)?;
    match sub.as_str() {
        "arm" | "disarm" => {
            ctx.app.push_command(Command::ToggleArm { track });
            Ok(())
        }
        other => bail!("unknown rec subcommand `{other}`"),
    }
}

fn parse_track(args: &[String], ctx: &CommandContext<'_>) -> Result<usize, anyhow::Error> {
    let tok = args.first().ok_or_else(|| anyhow!("expected TRACK"))?;
    let session = ctx
        .app
        .snapshot
        .session
        .as_ref()
        .ok_or_else(|| anyhow!("no session loaded"))?;
    resolve_track(session, tok)
}

fn resolve_track(session: &neume_live::Session, token: &str) -> Result<usize, anyhow::Error> {
    if let Ok(i) = token.parse::<usize>() {
        return Ok(i);
    }
    session
        .tracks
        .iter()
        .position(|t| t.name == token)
        .ok_or_else(|| anyhow!("unknown track `{token}`"))
}

fn resolve_scene(session: &neume_live::Session, token: &str) -> Result<usize, anyhow::Error> {
    if let Ok(i) = token.parse::<usize>() {
        return Ok(i);
    }
    session
        .scenes
        .iter()
        .position(|s| s.name == token)
        .ok_or_else(|| anyhow!("unknown scene `{token}`"))
}

fn elapsed_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn save_snapshot(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let path = args.first().ok_or_else(|| anyhow!("usage: :save-snapshot PATH"))?;
    let snap = crate::commands::improv::SnapshotFile {
        bpm: ctx.app.snapshot.transport.bpm,
        beats_per_bar: ctx.app.snapshot.transport.beats_per_bar,
        beat_unit: ctx.app.snapshot.transport.beat_unit,
        quantize: ctx.app.improv.quantize,
    };
    let toml = toml::to_string_pretty(&snap).map_err(|e| anyhow!("toml serialize: {e}"))?;
    std::fs::write(path, toml)?;
    ctx.app
        .snapshot
        .push_message(format!("saved snapshot -> {path}"), false);
    Ok(())
}

fn load_snapshot(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let path = args.first().ok_or_else(|| anyhow!("usage: :load-snapshot PATH"))?;
    let raw = std::fs::read_to_string(path)?;
    let snap: SnapshotFile = toml::from_str(&raw).map_err(|e| anyhow!("toml parse: {e}"))?;
    ctx.app.snapshot.transport.bpm = snap.bpm;
    ctx.app.snapshot.transport.beats_per_bar = snap.beats_per_bar;
    ctx.app.snapshot.transport.beat_unit = snap.beat_unit;
    ctx.app.improv.quantize = snap.quantize;
    ctx.app.push_command(Command::SetBpm(snap.bpm));
    ctx.app
        .push_command(Command::SetMeter(snap.beats_per_bar, snap.beat_unit));
    ctx.app.push_command(Command::SetLaunchQuantize(snap.quantize));
    ctx.app
        .snapshot
        .push_message(format!("loaded snapshot {path}"), false);
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SnapshotFile {
    bpm: f64,
    beats_per_bar: u32,
    beat_unit: u32,
    quantize: LaunchQuantize,
}
