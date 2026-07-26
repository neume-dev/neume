//! Diagnostic: load microhouse, dump the scheduled event count and
//! tick range per voice, and dump the session arrangement + per-
//! track output destinations. Surfaces issues that don't show up
//! in offline render summaries (peak / RMS).

use std::path::PathBuf;

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn dump_microhouse_schedule_and_session() {
    let src = std::fs::read_to_string(
        workspace_root().join("examples/compositions/microhouse_d_dorian.neu"),
    )
    .unwrap();
    let prog = neume_dsl::parse(&src).unwrap();
    let sched = neume_dsl::schedule(&prog).unwrap();
    eprintln!("== schedule ==");
    eprintln!("bpm: {}", sched.bpm);
    eprintln!("voices: {}", sched.voices.len());
    let mut names: Vec<_> = sched.voices.keys().cloned().collect();
    names.sort();
    for name in names {
        let pat = &sched.voices[&name];
        let events = pat.events();
        let last_tick = events.last().map_or(0, neume_core::MidiEvent::start_tick);
        let first_tick = events.first().map_or(0, neume_core::MidiEvent::start_tick);
        let channels: std::collections::BTreeSet<u8> =
            events.iter().map(neume_core::MidiEvent::channel).collect();
        let pitches: std::collections::BTreeSet<u8> =
            events.iter().map(neume_core::MidiEvent::pitch).collect();
        eprintln!(
            "  {:20} events={:5}  first_tick={:>6}  last_tick={:>8}  channels={:?}  distinct_pitches={}",
            name,
            events.len(),
            first_tick,
            last_tick,
            channels,
            pitches.len(),
        );
    }

    let session = neume_live::from_program(&prog, "microhouse").unwrap();
    eprintln!("\n== session.tracks ==");
    for (i, t) in session.tracks.iter().enumerate() {
        eprintln!(
            "  [{:>2}] {:20}  output={:30}  ch={}",
            i, t.name, t.output, t.midi_channel
        );
    }
    eprintln!("\n== session.arrangement ==");
    for s in &session.arrangement {
        eprintln!(
            "  {} bars {}..{} scene {}",
            s.name, s.start_bar, s.end_bar, s.scene_index
        );
    }
    eprintln!("\n== session.groups ==");
    for g in &session.groups {
        eprintln!(
            "  {} submix={} vol={} members={:?} sends={:?}",
            g.name, g.submix, g.volume_db, g.members, g.sends
        );
    }
    eprintln!("\n== per-track sends ==");
    for (i, t) in session.tracks.iter().enumerate() {
        if !t.sends.is_empty() {
            eprintln!("  [{i}] {} sends:", t.name);
            for s in &t.sends {
                eprintln!(
                    "    -> target={} amount_db={} mode={:?}",
                    s.target, s.amount_db, s.mode
                );
            }
        }
    }
}

#[test]
fn microhouse_gain_lfos_realize_the_documented_plain_ranges() {
    let src = std::fs::read_to_string(
        workspace_root().join("examples/compositions/microhouse_d_dorian.neu"),
    )
    .unwrap();
    let program = neume_dsl::parse(&src).unwrap();

    for (host, expected_min, expected_max) in [
        ("sub", 0.56_f32, 0.92_f32),
        ("pad", 0.45, 0.65),
        ("stab", 0.84, 1.00),
        ("air", 0.46, 0.54),
    ] {
        let expr = program
            .statements
            .iter()
            .find_map(|statement| match statement {
                neume_dsl::Stmt::ParamMapping {
                    host: candidate,
                    param,
                    expr,
                    ..
                } if candidate == host && param == "gain" => Some(expr),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {host}.gain mapping"));
        let evaluator =
            neume_live::ParamEvaluator::from_expr(expr, (0.0, 1.5)).expect("compile gain LFO");

        let mut actual_min = f32::INFINITY;
        let mut actual_max = f32::NEG_INFINITY;
        for step in 0..10_000 {
            let phase = f64::from(step) / 10_000.0;
            let value = evaluator.sample(phase / 2.033, (0.0, 1.5));
            actual_min = actual_min.min(value);
            actual_max = actual_max.max(value);
        }

        assert!(
            (actual_min - expected_min).abs() < 0.002,
            "{host}.gain min: expected {expected_min}, got {actual_min}",
        );
        assert!(
            (actual_max - expected_max).abs() < 0.002,
            "{host}.gain max: expected {expected_max}, got {actual_max}",
        );
    }

    let session = neume_live::from_program(&program, "microhouse").expect("build session");
    let pad = session
        .tracks
        .iter()
        .find(|track| track.name == "pad")
        .expect("pad track");
    let neume_live::EffectKind::Compressor(compressor) =
        &pad.effects.first().expect("pad swell compressor").kind
    else {
        panic!("pad's first insert is not a compressor");
    };
    assert!((compressor.threshold_db + 16.0).abs() < f32::EPSILON);
    assert!((compressor.ratio - 3.0).abs() < f32::EPSILON);
    assert!((compressor.knee_db - 8.0).abs() < f32::EPSILON);
    assert!((compressor.attack_ms - 80.0).abs() < f32::EPSILON);
    assert!((compressor.release_ms - 500.0).abs() < f32::EPSILON);

    let keys = session
        .groups
        .iter()
        .find(|group| group.name == "keys")
        .expect("chord-pad group");
    assert!((keys.volume_db + 6.0).abs() < f32::EPSILON);

    let attack = program
        .statements
        .iter()
        .find_map(|statement| match statement {
            neume_dsl::Stmt::ParamMapping {
                host, param, expr, ..
            } if host == "pad" && param == "amp_attack" => Some(expr),
            _ => None,
        })
        .expect("pad amplitude-attack mapping");
    let attack = neume_live::ParamEvaluator::from_expr(attack, (0.0, 10.0))
        .expect("compile pad amplitude attack")
        .sample(0.0, (0.0, 10.0));
    assert!((attack - 1.35).abs() < f32::EPSILON);
}
