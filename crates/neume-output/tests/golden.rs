//! Golden-file round-trip tests for the four `neume-output` writers.
//!
//! Each writer is exercised against a small, hand-verifiable fixture
//! and compared byte-for-byte (or text-for-text) against a pinned
//! file under `tests/golden/`.
//!
//! All four formats are deterministic given a fixed pattern, so no
//! normalisation is required.

use neume_core::ticks::{BAR, QUARTER};
use neume_core::{Event, Pattern};
use neume_output::{
    LilyPondOptions, MusicXmlOptions, RppOptions, write_lilypond, write_midi,
    write_multi_voice_musicxml, write_musicxml, write_rpp,
};

/// Canonical four-voice fixture used by the golden tests.
///
/// Voice 0 (soprano): C5 quarter, D5 quarter.
/// Voice 1 (alto):    E4 half.
/// Voice 2 (tenor):   G3 half.
/// Voice 3 (bass):    C3 whole.
///
/// Each voice sits on its own MIDI channel so the multi-track
/// behaviour can be verified.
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

/// Flatten the four-voice fixture into one Pattern (preserves
/// per-voice channel assignments).
fn fixture_merged() -> Pattern {
    let voices = fixture_voices();
    let mut out = Pattern::empty("fugue4");
    for (_, p) in &voices {
        out = out.merge(p);
    }
    out
}

#[test]
fn midi_golden_round_trip() {
    let pat = fixture_merged();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.mid");
    write_midi(&pat, &path, 120.0, 480, "fugue4", &[]).unwrap();
    let actual = std::fs::read(&path).unwrap();
    let expected: &[u8] = include_bytes!("golden/midi.mid");
    assert_eq!(actual, expected, "MIDI golden mismatch");
}

#[test]
fn lilypond_golden_round_trip() {
    let pat = fixture_merged();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.ly");
    let opts = LilyPondOptions {
        staff_name: "fugue4",
        bpm: 120.0,
        ppq: 480,
        bar_ticks: BAR,
        title: "Fugue Fixture",
    };
    write_lilypond(&pat, &path, &opts).unwrap();
    let actual = std::fs::read_to_string(&path).unwrap();
    let expected: &str = include_str!("golden/lilypond.ly");
    assert_eq!(actual, expected, "LilyPond golden mismatch");
}

#[test]
fn musicxml_golden_round_trip() {
    let voices = fixture_voices();
    let refs: Vec<(&str, &Pattern)> = voices.iter().map(|(n, p)| (*n, p)).collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.musicxml");
    let opts = MusicXmlOptions {
        part_name: "fugue4",
        part_id: "P1",
        divisions: 480,
        ppq: 480,
        bar_ticks: BAR,
        work_title: "Fugue Fixture",
    };
    write_multi_voice_musicxml(&refs, &path, &opts).unwrap();
    let actual = std::fs::read_to_string(&path).unwrap();
    let expected: &str = include_str!("golden/musicxml.musicxml");
    assert_eq!(actual, expected, "MusicXML golden mismatch");
}

#[test]
fn rpp_golden_round_trip() {
    let voices = fixture_voices();
    let refs: Vec<(&str, &Pattern)> = voices.iter().map(|(n, p)| (*n, p)).collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.rpp");
    let opts = RppOptions {
        bpm: 120.0,
        ppq: 480,
        bar_ticks: BAR,
        project_title: "Fugue Fixture",
    };
    write_rpp(&refs, &path, &opts).unwrap();
    let actual = std::fs::read_to_string(&path).unwrap();
    let expected: &str = include_str!("golden/reaper.rpp");
    assert_eq!(actual, expected, "Reaper RPP golden mismatch");
}

// Edge cases ----------------------------------------------------------------

#[test]
fn empty_voice_midi_produces_meta_only_smf() {
    let p = Pattern::empty("solo");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.mid");
    write_midi(&p, &path, 120.0, 480, "solo", &[]).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"MThd"));
    // Track name + tempo + EOT = 3 meta events; no NoteOn bytes (0x90..=0x9F).
    let has_note_on = bytes.windows(1).any(|w| (0x90..=0x9F).contains(&w[0]));
    assert!(!has_note_on, "empty pattern should not emit NoteOn bytes");
}

#[test]
fn empty_voice_lilypond_uses_whole_rest() {
    let p = Pattern::empty("solo");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.ly");
    write_lilypond(&p, &path, &LilyPondOptions::default()).unwrap();
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("r1"));
    assert!(body.contains("\\score"));
}

#[test]
fn multi_voice_midi_keeps_both_channels() {
    // Two-voice pattern: voice 0 on channel 0, voice 1 on channel 5.
    let a = Pattern::from_events([Event::new(0, QUARTER, 60, 100, 0).unwrap()], "a");
    let b = Pattern::from_events([Event::new(0, QUARTER, 64, 100, 5).unwrap()], "b");
    let merged = a.merge(&b);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("twovoice.mid");
    write_midi(&merged, &path, 120.0, 480, "two", &[]).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    // Single-track SMF embeds channel in the low nibble of the status byte.
    // Expect NoteOn on both channel 0 (0x90) and channel 5 (0x95).
    let saw_ch0 = bytes.windows(1).any(|w| w[0] == 0x90);
    let saw_ch5 = bytes.windows(1).any(|w| w[0] == 0x95);
    assert!(saw_ch0, "expected NoteOn on channel 0");
    assert!(saw_ch5, "expected NoteOn on channel 5");
}

#[test]
fn lilypond_title_metadata_propagates() {
    let p = Pattern::from_events([Event::new(0, QUARTER, 60, 100, 0).unwrap()], "p");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("titled.ly");
    let opts = LilyPondOptions {
        title: "My Special Piece",
        ..LilyPondOptions::default()
    };
    write_lilypond(&p, &path, &opts).unwrap();
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("\\header {"));
    assert!(body.contains("title = \"My Special Piece\""));
}

#[test]
fn musicxml_title_metadata_propagates() {
    let p = Pattern::from_events([Event::new(0, QUARTER, 60, 100, 0).unwrap()], "p");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("titled.musicxml");
    let opts = MusicXmlOptions {
        work_title: "My Special Piece",
        ..MusicXmlOptions::default()
    };
    write_musicxml(&p, &path, &opts).unwrap();
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("<work>"));
    assert!(body.contains("<work-title>My Special Piece</work-title>"));
}
