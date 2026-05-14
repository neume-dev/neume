//! `neume play <file.neu>`: load a DSL program, start the live
//! runtime, and block on Ctrl-C.
//!
//! The CLI inspects the loaded session to pick a default audition
//! mode (see [`AuditionMode`]):
//!
//! - **Arrangement** files (with `section ...` declarations) play
//!   through their timeline and end naturally.
//! - **Session** files (with `loop ...` declarations) launch their
//!   first loop, which repeats until Ctrl-C.
//! - **Audition** files (just voices, no sections / loops) launch
//!   a synthetic `'default'` scene that holds every voice and
//!   loops.
//!
//! `--scene NAME`, `--loop`, `--no-loop` override these defaults.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use clap::Args;
use cpal::traits::{DeviceTrait, HostTrait};
use neume_live::{LaunchQuantize, LiveRuntime, RuntimeOptions, Session, from_program};

use crate::CliError;

/// Arguments for `neume play`.
#[derive(Args, Debug)]
pub struct PlayArgs {
    /// Path to a `.neu` source file.
    pub file: Option<PathBuf>,
    /// Additional external MIDI port substrings to open
    /// (case-insensitive). May be repeated.
    #[arg(long = "midi", value_name = "SUBSTRING")]
    pub midi_ports: Vec<String>,
    /// Override the BPM (otherwise `@bpm` from the file is used).
    #[arg(long, value_name = "BPM")]
    pub bpm: Option<f64>,
    /// List available cpal output devices and exit.
    #[arg(long = "list-devices")]
    pub list_devices: bool,
    /// Disable the built-in synth (use external MIDI only).
    #[arg(long)]
    pub no_synth: bool,
    /// Force looping playback. For arrangement files, the
    /// runtime schedules the entire arrangement a second time so
    /// the piece repeats once. For session / audition files,
    /// looping is already the default and the flag is a no-op.
    #[arg(long)]
    pub r#loop: bool,
    /// Force one-shot playback. For arrangement files, no effect
    /// (sections are already one-shot). For session / audition
    /// files, the launched scene plays once and ends rather than
    /// looping.
    #[arg(long = "no-loop")]
    pub no_loop: bool,
    /// Launch a specific scene by name or index on start. Without
    /// this flag, the CLI auto-detects the audition mode from the
    /// loaded session.
    #[arg(long, value_name = "NAME_OR_INDEX")]
    pub scene: Option<String>,
}

/// Resolved audition mode derived from a [`Session`] and the
/// CLI's loop flags.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum AuditionMode {
    /// Arrangement timeline plays through; nothing extra is launched
    /// on start. `LiveRuntime::start` pre-queues the arrangement.
    Arrangement,
    /// Arrangement plays through and then wraps once.
    ArrangementLoop,
    /// One named or indexed scene is launched and loops.
    SceneLoop { scene_index: usize },
    /// One named or indexed scene is launched and plays once.
    SceneOnce { scene_index: usize },
}

/// Dispatch entry point.
pub fn run(args: &PlayArgs) -> Result<(), CliError> {
    if args.list_devices {
        list_devices();
        return Ok(());
    }
    let file = args.file.as_ref().ok_or_else(|| {
        CliError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "missing <FILE>: pass a .neu source file or use --list-devices",
        ))
    })?;

    if args.r#loop && args.no_loop {
        return Err(CliError::Io(std::io::Error::other(
            "--loop and --no-loop are mutually exclusive",
        )));
    }

    let source = std::fs::read_to_string(file)?;
    let program = neume_dsl::parse(&source).map_err(|_| CliError::ParseFailure)?;
    let session_name = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("session")
        .to_owned();
    let mut session = from_program(&program, &session_name).map_err(|e| match e {
        neume_live::FromProgramError::Schedule(s) => CliError::Schedule(s),
    })?;

    let mode = resolve_mode(&session, args)?;
    // Apply --no-loop / --loop to the in-memory session before
    // moving it into the runtime. For scene-loop overrides we flip
    // each clip's `loop_ticks` so the launcher's self-requeue does
    // (or does not) fire.
    apply_loop_override(&mut session, mode);

    // Schedule once before runtime start so we can surface metadata
    // and feature counts in the banner. The runtime re-schedules
    // internally; this is a cheap second pass over the same program.
    let sched = neume_dsl::schedule(&program).ok();
    let file_bpm = sched.as_ref().map_or(0.0, |s| s.bpm);
    let options = RuntimeOptions {
        external_midi_ports: args.midi_ports.clone(),
        enable_builtin_synth: !args.no_synth,
        initial_bpm: args.bpm.unwrap_or(file_bpm),
        auto_start_arrangement: matches!(
            mode,
            AuditionMode::Arrangement | AuditionMode::ArrangementLoop
        ),
        loop_arrangement: matches!(mode, AuditionMode::ArrangementLoop),
        enable_audio_input: false,
        audio_input_buffer_frames: 8192,
    };
    let runtime = LiveRuntime::start(session, &options).map_err(|e| map_runtime_err(&e))?;

    println!(
        "neume play: device sample rate {} Hz, {} channels, built-in synth {}",
        runtime.sample_rate(),
        runtime.channels(),
        if args.no_synth { "off" } else { "on" }
    );
    let ports = runtime.external_midi_ports();
    if ports.is_empty() {
        println!("neume play: external MIDI ports: (none)");
    } else {
        println!("neume play: external MIDI ports: {}", ports.join(", "));
    }
    println!("neume play: mode {}", describe_mode(mode));
    #[allow(clippy::similar_names)]
    if let Some(plan) = &sched {
        if !plan.title.is_empty() || !plan.composer.is_empty() || !plan.album.is_empty() {
            let mut meta_parts: Vec<String> = Vec::new();
            if !plan.title.is_empty() {
                meta_parts.push(format!("\u{201C}{}\u{201D}", plan.title));
            }
            if !plan.composer.is_empty() {
                meta_parts.push(format!("by {}", plan.composer));
            }
            if !plan.album.is_empty() {
                meta_parts.push(format!("({})", plan.album));
            }
            println!("neume play: {}", meta_parts.join(" "));
        }
        let auto_cues = plan.cue_triggers.len();
        let manual_cues = plan.cues.len();
        let lfo_count = plan.modulations.len();
        let auto_count = plan.automations.len();
        let overrides = plan
            .sections
            .iter()
            .filter(|p| p.theory_override.is_some())
            .count();
        if auto_cues + manual_cues + lfo_count + auto_count + overrides > 0 {
            println!(
                "neume play: cues {manual_cues} ({auto_cues} auto-fire), modulations {lfo_count}, automations {auto_count}, theory overrides {overrides}",
            );
        }
    }
    println!("neume play: press Ctrl-C to stop");

    // Drop quantize so a scene-launch fires at tick 0 rather than
    // waiting for the next bar boundary. Arrangement clips have
    // exact-tick scheduling already.
    runtime.set_launch_quantize(LaunchQuantize::None);
    runtime.play();

    match mode {
        AuditionMode::Arrangement | AuditionMode::ArrangementLoop => {
            // Auto-scheduled by LiveRuntime::start.
        }
        AuditionMode::SceneLoop { scene_index } | AuditionMode::SceneOnce { scene_index } => {
            runtime.launch_scene(scene_index);
            println!("neume play: launched scene {scene_index}");
        }
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_handler = stop_flag.clone();
    ctrlc::set_handler(move || {
        stop_handler.store(true, Ordering::SeqCst);
    })
    .map_err(|e| CliError::Io(std::io::Error::other(format!("ctrl-c handler: {e}"))))?;

    let mut last_block_count = 0_usize;
    while !stop_flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(250));
        let snap = runtime.snapshot();
        if snap.block_count != last_block_count {
            last_block_count = snap.block_count;
            println!(
                "  tick {:>8} | bpm {:>6.2} | voices {:>2} | peak L {:.2} R {:.2}",
                snap.transport_tick, snap.bpm, snap.voice_count, snap.peak_l, snap.peak_r,
            );
        }
    }

    println!("\nneume play: stopping...");
    runtime.stop();
    std::thread::sleep(Duration::from_millis(150));
    runtime.shutdown();
    Ok(())
}

fn resolve_mode(session: &Session, args: &PlayArgs) -> Result<AuditionMode, CliError> {
    let explicit_scene = match &args.scene {
        Some(s) => Some(resolve_scene(session, s)?),
        None => None,
    };
    if let Some(idx) = explicit_scene {
        return Ok(if args.no_loop {
            AuditionMode::SceneOnce { scene_index: idx }
        } else {
            AuditionMode::SceneLoop { scene_index: idx }
        });
    }
    // No explicit scene. Pick mode from the session shape.
    if !session.arrangement.is_empty() {
        return Ok(if args.r#loop {
            AuditionMode::ArrangementLoop
        } else {
            AuditionMode::Arrangement
        });
    }
    if !session.scenes.is_empty() {
        let scene_index = 0;
        return Ok(if args.no_loop {
            AuditionMode::SceneOnce { scene_index }
        } else {
            AuditionMode::SceneLoop { scene_index }
        });
    }
    Err(CliError::Io(std::io::Error::other(
        "session has no arrangement and no scenes; nothing to play",
    )))
}

fn resolve_scene(session: &Session, token: &str) -> Result<usize, CliError> {
    if let Ok(n) = token.parse::<usize>() {
        if n < session.scenes.len() {
            return Ok(n);
        }
        return Err(CliError::Io(std::io::Error::other(format!(
            "scene index {n} out of range (have {} scene(s))",
            session.scenes.len()
        ))));
    }
    session
        .scenes
        .iter()
        .position(|s| s.name == token)
        .ok_or_else(|| {
            CliError::Io(std::io::Error::other(format!(
                "no scene named `{token}` (available: {})",
                session
                    .scenes
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )))
        })
}

fn apply_loop_override(session: &mut Session, mode: AuditionMode) {
    let target = match mode {
        AuditionMode::SceneLoop { scene_index } => Some((scene_index, true)),
        AuditionMode::SceneOnce { scene_index } => Some((scene_index, false)),
        _ => None,
    };
    let Some((scene_index, should_loop)) = target else {
        return;
    };
    for t in &mut session.tracks {
        let Some(slot) = t.clip_slots.get_mut(scene_index) else {
            continue;
        };
        let Some(clip) = slot else { continue };
        match clip {
            neume_live::Clip::Midi {
                pattern,
                loop_ticks,
                ..
            } => {
                if should_loop {
                    let period = pattern.duration_ticks().max(neume_core::ticks::BAR);
                    *loop_ticks = Some(period);
                } else {
                    *loop_ticks = None;
                }
            }
            neume_live::Clip::Audio { looping, .. } => {
                *looping = should_loop;
            }
            neume_live::Clip::Automation {
                loop_ticks,
                span_ticks,
                ..
            } => {
                if should_loop {
                    *loop_ticks = Some(*span_ticks);
                } else {
                    *loop_ticks = None;
                }
            }
        }
    }
}

fn describe_mode(mode: AuditionMode) -> &'static str {
    match mode {
        AuditionMode::Arrangement => "arrangement (plays once, then transport idles)",
        AuditionMode::ArrangementLoop => "arrangement (loops once after the first pass)",
        AuditionMode::SceneLoop { .. } => "scene loop",
        AuditionMode::SceneOnce { .. } => "scene one-shot",
    }
}

fn list_devices() {
    let host = cpal::default_host();
    println!("default host: {}", host.id().name());
    if let Some(default) = host.default_output_device() {
        let name = default
            .description()
            .map_or_else(|_| "<unnamed>".to_owned(), |d| d.to_string());
        println!("default output: {name}");
    } else {
        println!("default output: (none)");
    }
    println!("\navailable output devices:");
    match host.output_devices() {
        Ok(devices) => {
            for d in devices {
                match d.description() {
                    Ok(n) => println!("  - {n}"),
                    Err(e) => println!("  - <error: {e}>"),
                }
            }
        }
        Err(e) => println!("  <error listing devices: {e}>"),
    }
}

fn map_runtime_err(err: &neume_live::RuntimeError) -> CliError {
    CliError::Io(std::io::Error::other(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Pattern;
    use neume_live::track::Track;
    use neume_live::{ArrangementSection, Clip, Scene, Session};

    fn empty_args() -> PlayArgs {
        PlayArgs {
            file: None,
            midi_ports: Vec::new(),
            bpm: None,
            list_devices: false,
            no_synth: false,
            r#loop: false,
            no_loop: false,
            scene: None,
        }
    }

    fn session_with_scenes(scene_names: &[&str]) -> Session {
        let mut s = Session::new("test");
        for name in scene_names {
            s.add_scene(name);
        }
        let track = Track::midi("v", s.scene_count());
        s.add_track(track);
        s
    }

    fn session_with_arrangement() -> Session {
        let mut s = Session::new("test");
        s.add_scene("arr0");
        s.add_track(Track::midi("v", s.scene_count()));
        s.arrangement.push(ArrangementSection {
            name: "A".into(),
            start_bar: 0,
            end_bar: 4,
            scene_index: 0,
            strategy: String::new(),
            scene_tag: String::new(),
            intensity: None,
        });
        s
    }

    #[test]
    fn resolve_mode_arrangement_default_is_arrangement() {
        let s = session_with_arrangement();
        let args = empty_args();
        assert_eq!(resolve_mode(&s, &args).unwrap(), AuditionMode::Arrangement);
    }

    #[test]
    fn resolve_mode_arrangement_with_loop_flag_loops() {
        let s = session_with_arrangement();
        let mut args = empty_args();
        args.r#loop = true;
        assert_eq!(
            resolve_mode(&s, &args).unwrap(),
            AuditionMode::ArrangementLoop,
        );
    }

    #[test]
    fn resolve_mode_session_default_is_scene_loop_first_scene() {
        let s = session_with_scenes(&["a", "b"]);
        let args = empty_args();
        assert_eq!(
            resolve_mode(&s, &args).unwrap(),
            AuditionMode::SceneLoop { scene_index: 0 },
        );
    }

    #[test]
    fn resolve_mode_session_with_no_loop_becomes_scene_once() {
        let s = session_with_scenes(&["a"]);
        let mut args = empty_args();
        args.no_loop = true;
        assert_eq!(
            resolve_mode(&s, &args).unwrap(),
            AuditionMode::SceneOnce { scene_index: 0 },
        );
    }

    #[test]
    fn resolve_mode_named_scene_resolves_to_its_index() {
        let s = session_with_scenes(&["intro", "verse", "chorus"]);
        let mut args = empty_args();
        args.scene = Some("verse".to_owned());
        assert_eq!(
            resolve_mode(&s, &args).unwrap(),
            AuditionMode::SceneLoop { scene_index: 1 },
        );
    }

    #[test]
    fn resolve_mode_numeric_scene_index_resolves() {
        let s = session_with_scenes(&["a", "b", "c"]);
        let mut args = empty_args();
        args.scene = Some("2".to_owned());
        assert_eq!(
            resolve_mode(&s, &args).unwrap(),
            AuditionMode::SceneLoop { scene_index: 2 },
        );
    }

    #[test]
    fn resolve_mode_missing_named_scene_errors() {
        let s = session_with_scenes(&["a", "b"]);
        let mut args = empty_args();
        args.scene = Some("ghost".to_owned());
        let err = resolve_mode(&s, &args).expect_err("missing scene errors");
        let msg = err.to_string();
        assert!(msg.contains("ghost"), "{msg}");
        assert!(msg.contains("no scene named"), "{msg}");
    }

    #[test]
    fn resolve_mode_numeric_out_of_range_errors() {
        let s = session_with_scenes(&["a"]);
        let mut args = empty_args();
        args.scene = Some("9".to_owned());
        let err = resolve_mode(&s, &args).expect_err("out-of-range errors");
        let msg = err.to_string();
        assert!(msg.contains("out of range"), "{msg}");
    }

    #[test]
    fn resolve_mode_empty_session_errors() {
        let s = Session::new("test");
        let args = empty_args();
        let err = resolve_mode(&s, &args).expect_err("empty session errors");
        let msg = err.to_string();
        assert!(msg.contains("no arrangement and no scenes"), "{msg}");
    }

    #[test]
    fn describe_mode_returns_documented_strings() {
        assert_eq!(
            describe_mode(AuditionMode::Arrangement),
            "arrangement (plays once, then transport idles)",
        );
        assert_eq!(
            describe_mode(AuditionMode::ArrangementLoop),
            "arrangement (loops once after the first pass)",
        );
        assert_eq!(
            describe_mode(AuditionMode::SceneLoop { scene_index: 0 }),
            "scene loop",
        );
        assert_eq!(
            describe_mode(AuditionMode::SceneOnce { scene_index: 0 }),
            "scene one-shot",
        );
    }

    /// Build a single-track, single-scene session whose lone clip
    /// is the given variant. The caller picks `is_loop` to know
    /// what `apply_loop_override` should produce.
    fn single_clip_session(clip: Clip) -> Session {
        let mut s = Session::new("t");
        s.scenes.push(Scene { name: "s".into() });
        let mut track = Track::midi("v", 1);
        track.clip_slots[0] = Some(clip);
        s.tracks.push(track);
        s
    }

    #[test]
    fn apply_loop_override_midi_scene_loop_sets_loop_ticks() {
        let pattern =
            Pattern::from_events([neume_core::Event::new(0, 240, 60, 100, 0).unwrap()], "v");
        let mut s = single_clip_session(Clip::Midi {
            name: "v".into(),
            pattern,
            loop_ticks: None,
        });
        apply_loop_override(&mut s, AuditionMode::SceneLoop { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Midi { loop_ticks, .. }) => assert!(loop_ticks.is_some()),
            other => panic!("expected MIDI clip, got {other:?}"),
        }
    }

    #[test]
    fn apply_loop_override_midi_scene_once_clears_loop_ticks() {
        let pattern =
            Pattern::from_events([neume_core::Event::new(0, 240, 60, 100, 0).unwrap()], "v");
        let mut s = single_clip_session(Clip::Midi {
            name: "v".into(),
            pattern,
            loop_ticks: Some(1920),
        });
        apply_loop_override(&mut s, AuditionMode::SceneOnce { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Midi { loop_ticks, .. }) => assert_eq!(*loop_ticks, None),
            other => panic!("expected MIDI clip, got {other:?}"),
        }
    }

    #[test]
    fn apply_loop_override_audio_flips_looping_flag() {
        let mut s = single_clip_session(Clip::Audio {
            name: "a".into(),
            samples: vec![0.0; 32],
            channels: 1,
            sample_rate: 48_000,
            warp: false,
            looping: false,
        });
        apply_loop_override(&mut s, AuditionMode::SceneLoop { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Audio { looping, .. }) => assert!(*looping),
            other => panic!("expected Audio clip, got {other:?}"),
        }
        apply_loop_override(&mut s, AuditionMode::SceneOnce { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Audio { looping, .. }) => assert!(!*looping),
            other => panic!("expected Audio clip, got {other:?}"),
        }
    }

    #[test]
    fn apply_loop_override_automation_sets_and_clears_loop_ticks() {
        let mut s = single_clip_session(Clip::Automation {
            name: "auto".into(),
            channel: 0,
            cc: 74,
            points: vec![(0, 0), (480, 127)],
            span_ticks: 1920,
            loop_ticks: None,
        });
        apply_loop_override(&mut s, AuditionMode::SceneLoop { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Automation {
                loop_ticks,
                span_ticks,
                ..
            }) => {
                assert_eq!(*loop_ticks, Some(*span_ticks));
            }
            other => panic!("expected Automation clip, got {other:?}"),
        }
        apply_loop_override(&mut s, AuditionMode::SceneOnce { scene_index: 0 });
        match &s.tracks[0].clip_slots[0] {
            Some(Clip::Automation { loop_ticks, .. }) => assert_eq!(*loop_ticks, None),
            other => panic!("expected Automation clip, got {other:?}"),
        }
    }

    #[test]
    fn apply_loop_override_arrangement_mode_is_noop() {
        let pattern =
            Pattern::from_events([neume_core::Event::new(0, 240, 60, 100, 0).unwrap()], "v");
        let mut s = single_clip_session(Clip::Midi {
            name: "v".into(),
            pattern,
            loop_ticks: Some(1920),
        });
        let before = s.clone();
        apply_loop_override(&mut s, AuditionMode::Arrangement);
        assert_eq!(s, before);
        apply_loop_override(&mut s, AuditionMode::ArrangementLoop);
        assert_eq!(s, before);
    }
}
