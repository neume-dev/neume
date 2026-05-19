//! Reaper project (`.rpp`) emitter.
//!
//! Reaper's project file is plain text built from `<TAG ...>` blocks.
//! This module emits a minimal but functional project: one `TRACK`
//! per voice, each holding a single in-project MIDI item with the
//! source pattern's events encoded as Reaper's
//! `E offset stat data1 data2` lines.
//!
//! Device chains, automation, and routing are out of scope. The goal
//! is round-trip of the note data into Reaper for further editing.

use std::io::Write;
use std::path::Path;

use neume_core::{MidiEvent, Pattern};
use neume_core::ticks::{BAR, Ticks};

const REAPER_PPQ: u32 = 960;

fn ticks_to_seconds(ticks: Ticks, ppq: u32, bpm: f64) -> f64 {
    (ticks as f64) / f64::from(ppq) / bpm * 60.0
}

fn ticks_to_rppq(ticks: Ticks, ppq: u32) -> i64 {
    ((ticks as f64) * f64::from(REAPER_PPQ) / f64::from(ppq)).round() as i64
}

/// Settings for [`write_rpp`].
#[derive(Clone, Debug)]
pub struct RppOptions<'a> {
    /// Tempo embedded in the project header.
    pub bpm: f64,
    /// Source pattern PPQ.
    pub ppq: u32,
    /// Tick length of one bar; used to anchor the empty-pattern fallback.
    pub bar_ticks: Ticks,
    /// `PROJTITLE` value.
    pub project_title: &'a str,
}

impl Default for RppOptions<'_> {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            ppq: 480,
            bar_ticks: BAR,
            project_title: "neume",
        }
    }
}

fn pattern_to_midi_events(pat: &Pattern<MidiEvent>, ppq: u32) -> Vec<String> {
    #[derive(Copy, Clone)]
    struct Msg {
        tick: i64,
        priority: u8,
        status: u8,
        data1: u8,
        data2: u8,
    }
    let mut msgs: Vec<Msg> = Vec::with_capacity(pat.len() * 2);
    for ev in pat.events() {
        let on_status = 0x90 | (ev.channel & 0x0F);
        let off_status = 0x80 | (ev.channel & 0x0F);
        msgs.push(Msg {
            tick: ticks_to_rppq(ev.start_tick, ppq),
            priority: 0,
            status: on_status,
            data1: ev.pitch,
            data2: ev.velocity,
        });
        msgs.push(Msg {
            tick: ticks_to_rppq(ev.start_tick + ev.duration_ticks, ppq),
            priority: 1,
            status: off_status,
            data1: ev.pitch,
            data2: 0,
        });
    }
    msgs.sort_by_key(|m| (m.tick, m.priority));
    let mut out: Vec<String> = Vec::with_capacity(msgs.len());
    let mut cursor: i64 = 0;
    for m in msgs {
        let delta = (m.tick - cursor).max(0);
        out.push(format!(
            "        E {delta} {:02x} {:02x} {:02x}",
            m.status, m.data1, m.data2
        ));
        cursor = m.tick;
    }
    out
}

fn end_ticks(pat: &Pattern<MidiEvent>, fallback: Ticks) -> Ticks {
    pat.events()
        .iter()
        .map(|e| e.start_tick + e.duration_ticks)
        .max()
        .unwrap_or(fallback)
}

/// Write `voices` as a single Reaper `.rpp` project file.
///
/// Each `(name, pattern)` becomes one `TRACK` with a single MIDI
/// item starting at project time 0. The item's length is the
/// pattern's last event-end converted to seconds at `bpm`.
pub fn write_rpp(
    voices: &[(&str, &Pattern<MidiEvent>)],
    path: impl AsRef<Path>,
    opts: &RppOptions<'_>,
) -> std::io::Result<()> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let mut out: Vec<u8> = Vec::new();
    writeln!(out, "<REAPER_PROJECT 0.1 \"7.0/neume\" 1700000000")?;
    writeln!(out, "  RIPPLE 0")?;
    writeln!(out, "  GROUPOVERRIDE 0 0 0")?;
    writeln!(out, "  TEMPO {:.6} 4 4", opts.bpm)?;
    writeln!(out, "  PROJTITLE \"{}\"", opts.project_title)?;
    writeln!(out, "  PROJOFFS 0 0")?;

    for (name, pat) in voices {
        writeln!(out, "  <TRACK")?;
        writeln!(out, "    NAME \"{name}\"")?;
        writeln!(out, "    PEAKCOL 16576 1")?;
        writeln!(out, "    BEAT -1")?;
        writeln!(out, "    AUTOMODE 0")?;
        writeln!(out, "    VOLPAN 1 0 -1 -1 1")?;
        writeln!(out, "    MUTESOLO 0 0 0")?;
        writeln!(out, "    IPHASE 0")?;
        writeln!(out, "    ISBUS 0 0")?;
        writeln!(out, "    BUSCOMP 0 0 0 0 0")?;
        writeln!(out, "    SHOWINMIX 1 0.6667 0.5 1 0.5 0 -1")?;
        writeln!(out, "    FREEMODE 0")?;
        writeln!(out, "    REC 0 0 1 0 0 0 0 0")?;
        writeln!(out, "    VU 2")?;
        writeln!(out, "    TRACKHEIGHT 0 0 0 0 0 0 0")?;
        writeln!(out, "    INQ 0 0 0 0.5 100 0 0 100")?;
        writeln!(out, "    NCHAN 2")?;
        writeln!(out, "    FX 1")?;
        writeln!(out, "    TRACKID {{{}}}", name.to_uppercase())?;
        writeln!(out, "    PERF 0")?;
        writeln!(out, "    MIDIOUT -1")?;
        writeln!(out, "    MAINSEND 1 0")?;

        let item_end_ticks = end_ticks(pat, opts.bar_ticks);
        let item_end_seconds = ticks_to_seconds(item_end_ticks, opts.ppq, opts.bpm);

        writeln!(out, "    <ITEM")?;
        writeln!(out, "      POSITION 0")?;
        writeln!(out, "      LENGTH {item_end_seconds:.10}")?;
        writeln!(out, "      LOOP 1")?;
        writeln!(out, "      ALLTAKES 0")?;
        writeln!(out, "      FADEIN 1 0 0 1 0 0 0")?;
        writeln!(out, "      FADEOUT 1 0 0 1 0 0 0")?;
        writeln!(out, "      MUTE 0 0")?;
        writeln!(out, "      SEL 0")?;
        writeln!(out, "      IGUID {{{}-ITEM}}", name.to_uppercase())?;
        writeln!(out, "      IID 1")?;
        writeln!(out, "      NAME \"{name}\"")?;
        writeln!(out, "      VOLPAN 1 0 1 -1")?;
        writeln!(out, "      SOFFS 0")?;
        writeln!(out, "      PLAYRATE 1 1 0 -1 0 0.0025")?;
        writeln!(out, "      CHANMODE 0")?;
        writeln!(out, "      GUID {{{}-GUID}}", name.to_uppercase())?;
        writeln!(out, "      <SOURCE MIDI")?;
        writeln!(out, "        HASDATA 1 {REAPER_PPQ} QN")?;
        for line in pattern_to_midi_events(pat, opts.ppq) {
            writeln!(out, "{line}")?;
        }
        writeln!(out, "        E 0 b0 7b 00")?;
        writeln!(out, "      >")?;
        writeln!(out, "    >")?;
        writeln!(out, "  >")?;
    }

    writeln!(out, ">")?;
    std::fs::write(path_ref, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::MidiEvent;

    #[test]
    fn writes_reaper_project_header() {
        let p = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.rpp");
        write_rpp(&[("voice", &p)], &path, &RppOptions::default()).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.starts_with("<REAPER_PROJECT"));
        assert!(body.contains("TEMPO 120.000000 4 4"));
        assert!(body.contains("HASDATA 1 960 QN"));
    }

    #[test]
    fn each_voice_gets_its_own_track_block() {
        let a = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "a");
        let b = Pattern::from_events([MidiEvent::new(0, 240, 64, 100, 0).unwrap()], "b");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("multi.rpp");
        write_rpp(
            &[("alpha", &a), ("beta", &b)],
            &path,
            &RppOptions::default(),
        )
        .unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert_eq!(body.matches("<TRACK").count(), 2);
        assert!(body.contains("NAME \"alpha\""));
        assert!(body.contains("NAME \"beta\""));
    }
}
