//! Audio-clip playback and recorded-take WAV persistence (LIVE-02).
//!
//! Exercises the whole surface end to end against real, on-disk WAV
//! files: an `Audio`-track session with a launched `Clip::Audio` renders
//! a non-silent mix through the same `render_offline` path `neume play
//! --output` drives, and a recorded take round-trips through a WAV
//! asset on project save / load with matching frame count, channels, and
//! sample rate.

use std::path::PathBuf;

use neume_live::runtime::render_offline;
use neume_live::{
    ArrangementSection, Clip, LaunchQuantize, LivePlugins, Project, RuntimeOptions, Session, Track,
};

/// Scratch directory unique to a single test run.
fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "neume_live02_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A quarter-second 220 Hz sine at 48 kHz mono, scaled hot enough to be
/// unmistakably above the -60 dBFS non-silence floor.
fn sine_take(frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| ((i as f32 / 48_000.0) * 220.0 * std::f32::consts::TAU).sin() * 0.6)
        .collect()
}

/// Interleaved-stereo peak and RMS.
fn peak_rms(buf: &[f32]) -> (f32, f32) {
    let mut peak = 0.0f32;
    let mut sq = 0.0f64;
    for s in buf {
        peak = peak.max(s.abs());
        sq += f64::from(*s) * f64::from(*s);
    }
    let rms = if buf.is_empty() {
        0.0
    } else {
        (sq / buf.len() as f64).sqrt() as f32
    };
    (peak, rms)
}

fn audio_session(looping: bool, samples: Vec<f32>) -> Session {
    let mut s = Session::new("audio");
    s.launch_quantize = LaunchQuantize::None;
    s.add_scene("A");
    let mut t = Track::audio("take", 0);
    t.clip_slots = vec![Some(Clip::Audio {
        name: "take 1".into(),
        samples,
        channels: 1,
        sample_rate: 48_000,
        warp: false,
        looping,
        path: None,
    })];
    s.add_track(t);
    s.arrangement.push(ArrangementSection {
        name: "verse".into(),
        start_bar: 0,
        end_bar: 8,
        scene_index: 0,
        strategy: String::new(),
        scene_tag: String::new(),
        intensity: None,
        click: None,
    });
    s
}

#[test]
fn audio_clip_renders_non_silent_wav() {
    // The `--output` end-to-end check: a session with a launched
    // audio clip, rendered offline to a real WAV, is non-silent.
    let dir = scratch_dir("render");
    let session = audio_session(true, sine_take(12_000));
    let options = RuntimeOptions {
        auto_start_arrangement: true,
        enable_builtin_synth: false,
        ..RuntimeOptions::default()
    };
    // Two seconds at 48 kHz.
    let plugins = LivePlugins::empty_for(session.tracks.len());
    let buf = render_offline(session, plugins, &options, 48_000, 512, 96_000).unwrap();
    let (peak, rms) = peak_rms(&buf);
    eprintln!("audio-clip render: peak {peak:.6}, rms {rms:.6}");
    assert!(
        peak > 0.001,
        "rendered audio clip is silent: peak {peak}, rms {rms}"
    );

    // Write the render to a real WAV asset and confirm the file itself
    // is non-silent when read back.
    let wav = dir.join("render.wav");
    let mut rendered = Clip::Audio {
        name: "render".into(),
        samples: buf,
        channels: 2,
        sample_rate: 48_000,
        warp: false,
        looping: false,
        path: None,
    };
    rendered.persist_take(&wav).unwrap();
    assert!(wav.exists(), "render WAV not written");
    let back = Clip::from_take_wav("render", &wav).unwrap();
    match back {
        Clip::Audio { samples, .. } => {
            let (peak_back, _) = peak_rms(&samples);
            assert!(peak_back > 0.001, "WAV read back silent: {peak_back}");
        }
        other => panic!("expected audio clip, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_shot_audio_clip_is_quieter_over_a_long_render() {
    // A one-shot clip plays once and stops; a looping clip fills the
    // whole render. Over four seconds the looping clip carries strictly
    // more energy, confirming looping repeats past the clip length.
    let short = sine_take(4_000); // ~83 ms
    let one_shot = audio_session(false, short.clone());
    let looping = audio_session(true, short);
    let options = RuntimeOptions {
        auto_start_arrangement: true,
        enable_builtin_synth: false,
        ..RuntimeOptions::default()
    };
    let one_shot_plugins = LivePlugins::empty_for(one_shot.tracks.len());
    let looping_plugins = LivePlugins::empty_for(looping.tracks.len());
    let a = render_offline(
        one_shot,
        one_shot_plugins,
        &options,
        48_000,
        512,
        192_000,
    )
    .unwrap();
    let b = render_offline(
        looping,
        looping_plugins,
        &options,
        48_000,
        512,
        192_000,
    )
    .unwrap();
    let (_, rms_one_shot) = peak_rms(&a);
    let (_, rms_loop) = peak_rms(&b);
    eprintln!("one-shot rms {rms_one_shot:.6} vs looping rms {rms_loop:.6}");
    assert!(
        rms_loop > rms_one_shot * 2.0,
        "looping clip must carry more sustained energy: loop {rms_loop}, one-shot {rms_one_shot}"
    );
}

#[test]
fn recorded_take_persists_to_wav_and_reloads_matching_metadata() {
    // A recorded take written to a WAV on save and reloaded from that
    // WAV on load matches frame count, channels, and sample rate, and
    // the reloaded clip renders non-silent audio.
    let dir = scratch_dir("persist");
    let frames = 8_000usize;
    let samples = sine_take(frames);

    // Build a session whose audio track carries an in-RAM take, persist
    // the take to a WAV asset beside the project.
    let assets = dir.join("audio.assets");
    let wav = assets.join("take.wav");
    let mut take = Clip::Audio {
        name: "take 1".into(),
        samples: samples.clone(),
        channels: 1,
        sample_rate: 48_000,
        warp: false,
        looping: false,
        path: None,
    };
    take.persist_take(&wav).unwrap();
    assert!(wav.exists(), "take WAV asset was not written on save");

    let mut session = Session::new("audio");
    session.add_scene("A");
    let mut t = Track::audio("take", 0);
    t.clip_slots = vec![Some(take)];
    session.add_track(t);

    // Capture the project; it references the WAV rather than embedding
    // the samples, so the take shows up as an `AudioTakeState`.
    let project = Project::from_session(&session, &LivePlugins::empty(), "audio.neu", "sha");
    let ts = project
        .tracks
        .iter()
        .find(|t| t.name == "take")
        .expect("take track captured");
    assert_eq!(ts.takes.len(), 1, "take not captured into the project");
    assert_eq!(ts.takes[0].channels, 1);
    assert_eq!(ts.takes[0].sample_rate, 48_000);
    assert_eq!(ts.takes[0].frame_count, frames);

    // Round-trip the project through JSON so the take reference survives
    // serialization, then reload the samples into a fresh session built
    // without the take (as a `.neu` reparse would produce).
    let json = serde_json::to_string_pretty(&project).unwrap();
    let reloaded: Project = serde_json::from_str(&json).unwrap();

    let mut fresh = Session::new("audio");
    fresh.add_scene("A");
    fresh.add_track(Track::audio("take", 1));
    let diagnostics = reloaded.inject_takes(&mut fresh, &dir);
    assert!(
        diagnostics.is_empty(),
        "take reload failed: {diagnostics:?}"
    );

    match &fresh.tracks[0].clip_slots[0] {
        Some(Clip::Audio {
            samples: back,
            channels,
            sample_rate,
            ..
        }) => {
            assert_eq!(*channels, 1, "channel count drifted on reload");
            assert_eq!(*sample_rate, 48_000, "sample rate drifted on reload");
            assert_eq!(back.len(), frames, "frame count drifted on reload");
        }
        other => panic!("expected reloaded audio clip, got {other:?}"),
    }

    // The reloaded clip actually plays: launch it in an arrangement and
    // confirm the render is non-silent.
    fresh.arrangement.push(ArrangementSection {
        name: "verse".into(),
        start_bar: 0,
        end_bar: 8,
        scene_index: 0,
        strategy: String::new(),
        scene_tag: String::new(),
        intensity: None,
        click: None,
    });
    let options = RuntimeOptions {
        auto_start_arrangement: true,
        enable_builtin_synth: false,
        ..RuntimeOptions::default()
    };
    let plugins = LivePlugins::empty_for(fresh.tracks.len());
    let buf = render_offline(fresh, plugins, &options, 48_000, 512, 48_000).unwrap();
    let (peak, _) = peak_rms(&buf);
    assert!(peak > 0.001, "reloaded take rendered silent: {peak}");
    let _ = std::fs::remove_dir_all(&dir);
}
