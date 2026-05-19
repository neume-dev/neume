//! Standard MIDI File (Type 0) writer.

use std::path::Path;

use midly::num::{u4, u7, u15, u24, u28};
use midly::{
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind,
};
use neume_core::{Event, MidiEvent, Pattern};
use neume_core::ticks::Ticks;

use crate::control::ControlPattern;

/// Errors raised while writing a MIDI file.
#[derive(Debug, thiserror::Error)]
pub enum MidiWriteError {
    /// The supplied tempo did not fit into the 24-bit microseconds-per-
    /// quarter-note field of a `MetaMessage::Tempo`.
    #[error("tempo {bpm} BPM is out of the MIDI tempo range")]
    TempoOutOfRange {
        /// The offending tempo, in beats per minute.
        bpm: f64,
    },
    /// `ppq` did not fit into the 15-bit ticks-per-quarter-note field
    /// of an SMF metric `Timing`.
    #[error("PPQ {ppq} does not fit into a 15-bit metric SMF timing field")]
    PpqOutOfRange {
        /// The offending PPQ value.
        ppq: u32,
    },
    /// I/O error while creating directories or writing the file.
    #[error("MIDI write I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Priority {
    NoteOff = 0,
    ControlChange = 1,
    NoteOn = 2,
}

#[derive(Debug)]
struct AbsoluteEvent<'a> {
    tick: Ticks,
    priority: Priority,
    kind: TrackEventKind<'a>,
}

fn bpm_to_tempo_us(bpm: f64) -> Result<u24, MidiWriteError> {
    let tempo = 60_000_000.0 / bpm;
    if !tempo.is_finite() || tempo <= 0.0 || tempo > f64::from(0x00FF_FFFFu32) {
        return Err(MidiWriteError::TempoOutOfRange { bpm });
    }
    Ok(u24::from(tempo as u32))
}

/// Write `pattern` (and any optional `controls`) as a Type 0 SMF at
/// `path`.
///
/// `track_name` overrides the MIDI track name; an empty string falls
/// back to `pattern.name` and finally to `"neume"`. The tempo is
/// embedded as a `MetaMessage::Tempo`; consumers that honour embedded
/// tempo (most DAWs) will play the file back at `bpm`.
pub fn write_midi(
    pattern: &Pattern<MidiEvent>,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
) -> Result<(), MidiWriteError> {
    if ppq == 0 || ppq > 0x7FFF {
        return Err(MidiWriteError::PpqOutOfRange { ppq });
    }

    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let header = Header::new(Format::SingleTrack, Timing::Metrical(u15::from(ppq as u16)));

    let resolved_name = if !track_name.is_empty() {
        track_name.to_owned()
    } else if !pattern.name.is_empty() {
        pattern.name.clone()
    } else {
        "neume".to_owned()
    };

    let tempo = bpm_to_tempo_us(bpm)?;

    let mut events: Vec<AbsoluteEvent<'_>> = Vec::with_capacity(pattern.len() * 2);
    for ev in pattern.events() {
        if ev.velocity == 0 {
            continue;
        }
        events.push(AbsoluteEvent {
            tick: ev.start_tick,
            priority: Priority::NoteOn,
            kind: TrackEventKind::Midi {
                channel: u4::from(ev.channel),
                message: MidiMessage::NoteOn {
                    key: u7::from(ev.pitch),
                    vel: u7::from(ev.velocity),
                },
            },
        });
        events.push(AbsoluteEvent {
            tick: ev.end_tick(),
            priority: Priority::NoteOff,
            kind: TrackEventKind::Midi {
                channel: u4::from(ev.channel),
                message: MidiMessage::NoteOff {
                    key: u7::from(ev.pitch),
                    vel: u7::from(0),
                },
            },
        });
    }

    for cp in controls {
        for cc in &cp.events {
            events.push(AbsoluteEvent {
                tick: cc.start_tick,
                priority: Priority::ControlChange,
                kind: TrackEventKind::Midi {
                    channel: u4::from(cc.channel.min(15)),
                    message: MidiMessage::Controller {
                        controller: u7::from(cc.cc_number.min(127)),
                        value: u7::from(cc.value.min(127)),
                    },
                },
            });
        }
    }

    events.sort_by_key(|e| (e.tick, e.priority as u8));

    let mut track: Track<'_> = Track::new();
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::TrackName(resolved_name.as_bytes())),
    });
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::Tempo(tempo)),
    });

    let mut current: Ticks = 0;
    for ev in events {
        let delta = (ev.tick - current).max(0) as u32;
        track.push(TrackEvent {
            delta: u28::from(delta),
            kind: ev.kind,
        });
        current = ev.tick;
    }
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });

    let smf = Smf {
        header,
        tracks: vec![track],
    };
    smf.save(path_ref)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{Event, MidiEvent, Pattern};

    #[test]
    fn ppq_out_of_range_is_rejected() {
        let p = Pattern::empty("p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        let err = write_midi(&p, &path, 120.0, 0, "", &[]).unwrap_err();
        assert!(matches!(err, MidiWriteError::PpqOutOfRange { .. }));
    }

    #[test]
    fn negative_or_zero_bpm_is_rejected() {
        let p = Pattern::empty("p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        let err = write_midi(&p, &path, 0.0, 480, "", &[]).unwrap_err();
        assert!(matches!(err, MidiWriteError::TempoOutOfRange { .. }));
    }

    #[test]
    fn empty_pattern_writes_a_valid_smf_with_meta_only() {
        let p = Pattern::empty("solo");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        write_midi(&p, &path, 120.0, 480, "", &[]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"MThd"));
    }

    #[test]
    fn pattern_round_trips_note_count() {
        let pat = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * 480, 240, 60 + i as u8, 100, 0).unwrap()),
            "p",
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        write_midi(&pat, &path, 120.0, 480, "p", &[]).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let track = &smf.tracks[0];
        let note_ons = track
            .iter()
            .filter(|e| matches!(
                e.kind,
                TrackEventKind::Midi { message: MidiMessage::NoteOn { vel, .. }, .. } if vel.as_int() > 0
            ))
            .count();
        assert_eq!(note_ons, 4);
    }
}
