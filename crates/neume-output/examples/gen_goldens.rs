//! One-shot generator for `tests/golden/*` files. Run with
//! `cargo run -p neume-output --example gen_goldens` whenever the
//! fixture or any writer's output format changes.

use std::path::PathBuf;

use neume_core::ticks::{BAR, QUARTER};
use neume_core::{Event, Pattern};
use neume_output::{
    LilyPondOptions, MusicXmlOptions, RppOptions, write_lilypond, write_midi,
    write_multi_voice_musicxml, write_rpp,
};

fn fixture_voices() -> [(&'static str, Pattern); 4] {
    let soprano = Pattern::from_events(
        [
            Event::new(0, QUARTER, 72, 100, 0).unwrap(),
            Event::new(QUARTER, QUARTER, 74, 100, 0).unwrap(),
        ],
        "soprano",
    );
    let alto = Pattern::from_events(
        [Event::new(0, 2 * QUARTER, 64, 90, 1).unwrap()],
        "alto",
    );
    let tenor = Pattern::from_events(
        [Event::new(0, 2 * QUARTER, 55, 80, 2).unwrap()],
        "tenor",
    );
    let bass = Pattern::from_events(
        [Event::new(0, 4 * QUARTER, 48, 70, 3).unwrap()],
        "bass",
    );
    [
        ("soprano", soprano),
        ("alto", alto),
        ("tenor", tenor),
        ("bass", bass),
    ]
}

fn fixture_merged() -> Pattern {
    let voices = fixture_voices();
    let mut out = Pattern::empty("fugue4");
    for (_, p) in &voices {
        out = out.merge(p);
    }
    out
}

fn golden_dir() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.join("tests").join("golden")
}

fn main() {
    let dir = golden_dir();
    std::fs::create_dir_all(&dir).unwrap();

    let merged = fixture_merged();
    write_midi(&merged, dir.join("midi.mid"), 120.0, 480, "fugue4", &[]).unwrap();

    let ly_opts = LilyPondOptions {
        staff_name: "fugue4",
        bpm: 120.0,
        ppq: 480,
        bar_ticks: BAR,
        title: "Fugue Fixture",
    };
    write_lilypond(&merged, dir.join("lilypond.ly"), &ly_opts).unwrap();

    let voices = fixture_voices();
    let refs: Vec<(&str, &Pattern)> = voices.iter().map(|(n, p)| (*n, p)).collect();

    let mxl_opts = MusicXmlOptions {
        part_name: "fugue4",
        part_id: "P1",
        divisions: 480,
        ppq: 480,
        bar_ticks: BAR,
        work_title: "Fugue Fixture",
    };
    write_multi_voice_musicxml(&refs, dir.join("musicxml.musicxml"), &mxl_opts).unwrap();

    let rpp_opts = RppOptions {
        bpm: 120.0,
        ppq: 480,
        bar_ticks: BAR,
        project_title: "Fugue Fixture",
    };
    write_rpp(&refs, dir.join("reaper.rpp"), &rpp_opts).unwrap();

    eprintln!("wrote goldens to {}", dir.display());
}
