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
        let last_tick = events.last().map(|e| e.start_tick()).unwrap_or(0);
        let first_tick = events.first().map(|e| e.start_tick()).unwrap_or(0);
        let channels: std::collections::BTreeSet<u8> = events.iter().map(|e| e.channel()).collect();
        let pitches: std::collections::BTreeSet<u8> = events.iter().map(|e| e.pitch()).collect();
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
