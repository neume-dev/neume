//! LilyPond `.ly` emitter.
//!
//! Produces a single-staff or multi-staff LilyPond source from a
//! [`Pattern`] (or several voices). The output uses the absolute-pitch
//! style with `\\fixed c''` so MIDI note numbers round-trip without
//! octave guesswork. Time signatures, key signatures, articulations,
//! slurs, and dynamics are not emitted; the goal is a valid `.ly`
//! file that compiles to a readable score.

use std::io::Write;
use std::path::Path;

use neume_core::Pattern;
use neume_core::ticks::{BAR, Ticks};

const PITCH_NAMES: [&str; 12] = [
    "c", "cis", "d", "dis", "e", "f", "fis", "g", "gis", "a", "ais", "b",
];

fn midi_to_lilypond(midi: u8) -> String {
    let name = PITCH_NAMES[(midi % 12) as usize];
    let octave_delta = i32::from(midi) / 12 - 5;
    match octave_delta.cmp(&0) {
        std::cmp::Ordering::Greater => format!("{name}{}", "'".repeat(octave_delta as usize)),
        std::cmp::Ordering::Less => format!("{name}{}", ",".repeat((-octave_delta) as usize)),
        std::cmp::Ordering::Equal => name.to_owned(),
    }
}

fn ticks_to_lilypond_duration(ticks: Ticks, ppq: u32) -> &'static str {
    if ticks <= 0 {
        return "8";
    }
    let fraction = 4.0 * f64::from(ppq) / ticks.max(1) as f64;
    match fraction {
        f if f >= 32.0 => "32",
        f if f >= 16.0 => "16",
        f if f >= 8.0 => "8",
        f if f >= 4.0 => "4",
        f if f >= 2.0 => "2",
        _ => "1",
    }
}

fn bar_ticks_to_time_signature(bar_ticks: Ticks, ppq: u32) -> String {
    let quarters = ((bar_ticks as f64) / f64::from(ppq)).round() as i64;
    let q = quarters.max(1);
    format!("{q}/4")
}

fn events_to_tokens(pattern: &Pattern, ppq: u32) -> Vec<String> {
    let mut tokens = Vec::with_capacity(pattern.len() * 2);
    let mut cursor: Ticks = 0;
    for ev in pattern.events() {
        if ev.start_tick > cursor {
            let rest_dur = ticks_to_lilypond_duration(ev.start_tick - cursor, ppq);
            tokens.push(format!("r{rest_dur}"));
        }
        let note = midi_to_lilypond(ev.pitch);
        let dur = ticks_to_lilypond_duration(ev.duration_ticks, ppq);
        tokens.push(format!("{note}{dur}"));
        cursor = ev.start_tick + ev.duration_ticks;
    }
    tokens
}

/// Settings shared by both `write_lilypond` and the multi-staff form.
#[derive(Clone, Debug)]
pub struct LilyPondOptions<'a> {
    /// Display name of the staff or instrument.
    pub staff_name: &'a str,
    /// Embedded tempo, in beats per minute (`\\tempo 4 = N`).
    pub bpm: f64,
    /// Source pattern PPQ.
    pub ppq: u32,
    /// Tick length of one bar; used for the time signature.
    pub bar_ticks: Ticks,
    /// Optional `\\header { title = "..." }` value.
    pub title: &'a str,
}

impl Default for LilyPondOptions<'_> {
    fn default() -> Self {
        Self {
            staff_name: "neume",
            bpm: 120.0,
            ppq: 480,
            bar_ticks: BAR,
            title: "",
        }
    }
}

fn write_header(out: &mut Vec<u8>, opts: &LilyPondOptions<'_>) -> std::io::Result<()> {
    writeln!(out, "\\version \"2.24.0\"")?;
    writeln!(out)?;
    if !opts.title.is_empty() {
        writeln!(out, "\\header {{")?;
        writeln!(out, "  title = \"{}\"", opts.title)?;
        writeln!(out, "}}")?;
        writeln!(out)?;
    }
    Ok(())
}

fn write_staff(
    out: &mut Vec<u8>,
    pattern: &Pattern,
    opts: &LilyPondOptions<'_>,
    indent: &str,
) -> std::io::Result<()> {
    let body_tokens = events_to_tokens(pattern, opts.ppq);
    let body = if body_tokens.is_empty() {
        "r1".to_owned()
    } else {
        body_tokens.join(" ")
    };
    let bpm = opts.bpm.round() as i64;
    let time_sig = bar_ticks_to_time_signature(opts.bar_ticks, opts.ppq);
    writeln!(out, "{indent}\\new Staff {{")?;
    writeln!(
        out,
        "{indent}  \\set Staff.instrumentName = \"{}\"",
        opts.staff_name
    )?;
    writeln!(out, "{indent}  \\tempo 4 = {bpm}")?;
    writeln!(out, "{indent}  \\time {time_sig}")?;
    writeln!(out, "{indent}  \\fixed c'' {{")?;
    writeln!(out, "{indent}    {body}")?;
    writeln!(out, "{indent}  }}")?;
    writeln!(out, "{indent}}}")?;
    Ok(())
}

/// Write `pattern` as a single-staff LilyPond `.ly` file.
pub fn write_lilypond(
    pattern: &Pattern,
    path: impl AsRef<Path>,
    opts: &LilyPondOptions<'_>,
) -> std::io::Result<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut out: Vec<u8> = Vec::new();
    write_header(&mut out, opts)?;
    writeln!(out, "\\score {{")?;
    write_staff(&mut out, pattern, opts, "  ")?;
    writeln!(out, "  \\layout {{ }}")?;
    writeln!(out, "  \\midi {{ }}")?;
    writeln!(out, "}}")?;
    writeln!(out)?;
    std::fs::write(path_ref, out)
}

/// Write multiple voices as one LilyPond file with a `\\new
/// StaffGroup` containing one `\\new Staff` per voice.
pub fn write_multi_staff_lilypond(
    voices: &[(&str, &Pattern)],
    path: impl AsRef<Path>,
    opts: &LilyPondOptions<'_>,
) -> std::io::Result<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut out: Vec<u8> = Vec::new();
    write_header(&mut out, opts)?;
    writeln!(out, "\\score {{")?;
    writeln!(out, "  \\new StaffGroup <<")?;
    for (name, pat) in voices {
        let voice_opts = LilyPondOptions {
            staff_name: name,
            ..opts.clone()
        };
        write_staff(&mut out, pat, &voice_opts, "    ")?;
    }
    writeln!(out, "  >>")?;
    writeln!(out, "  \\layout {{ }}")?;
    writeln!(out, "  \\midi {{ }}")?;
    writeln!(out, "}}")?;
    writeln!(out)?;
    std::fs::write(path_ref, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Event;

    #[test]
    fn middle_c_is_c_apostrophe_apostrophe() {
        assert_eq!(midi_to_lilypond(60), "c");
        assert_eq!(midi_to_lilypond(72), "c'");
        assert_eq!(midi_to_lilypond(48), "c,");
    }

    #[test]
    fn duration_lookup_matches_buckets() {
        assert_eq!(ticks_to_lilypond_duration(60, 480), "32");
        assert_eq!(ticks_to_lilypond_duration(120, 480), "16");
        assert_eq!(ticks_to_lilypond_duration(240, 480), "8");
        assert_eq!(ticks_to_lilypond_duration(480, 480), "4");
        assert_eq!(ticks_to_lilypond_duration(960, 480), "2");
        assert_eq!(ticks_to_lilypond_duration(1920, 480), "1");
    }

    #[test]
    fn write_lilypond_emits_score_block() {
        let p = Pattern::from_events([Event::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.ly");
        write_lilypond(&p, &path, &LilyPondOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("\\score"));
        assert!(body.contains("\\new Staff"));
        assert!(body.contains("\\fixed c''"));
        assert!(body.contains("c8"));
    }

    #[test]
    fn multi_staff_groups_each_voice() {
        let a = Pattern::from_events([Event::new(0, 240, 60, 100, 0).unwrap()], "a");
        let b = Pattern::from_events([Event::new(0, 240, 64, 100, 0).unwrap()], "b");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi.ly");
        write_multi_staff_lilypond(
            &[("alpha", &a), ("beta", &b)],
            &path,
            &LilyPondOptions::default(),
        )
        .unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("\\new StaffGroup"));
        assert!(body.contains("instrumentName = \"alpha\""));
        assert!(body.contains("instrumentName = \"beta\""));
    }
}
