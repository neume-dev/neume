use std::collections::{HashMap, VecDeque};

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use panproto_schema::Schema;

use super::schema::score_schema;
use super::{BendData, ImportError, NoteData, VoiceData};

const TARGET_PPQ: i64 = 480;

#[derive(Clone, Copy)]
struct OpenNote {
    start: i64,
    velocity: u8,
}

fn remap_tick(tick: u64, source_ppq: u16) -> Result<i64, ImportError> {
    let scaled = i128::from(tick) * i128::from(TARGET_PPQ);
    let source = i128::from(source_ppq);
    let rounded = (scaled + source / 2) / source;
    i64::try_from(rounded)
        .map_err(|_| ImportError::invalid("SMF", "tick position exceeds the i64 timeline"))
}

/// Parse Standard MIDI File bytes into a canonical `neume_core` schema.
///
/// Metric timing is remapped to 480 PPQ using integer rational arithmetic.
/// SMPTE timing is rejected because it has no score-relative quarter-note
/// unit.
pub fn parse_smf(bytes: &[u8]) -> Result<Schema, ImportError> {
    let smf = Smf::parse(bytes).map_err(|error| ImportError::invalid("SMF", error.to_string()))?;
    let source_ppq = match smf.header.timing {
        Timing::Metrical(value) => value.as_int(),
        Timing::Timecode(_, _) => {
            return Err(ImportError::invalid(
                "SMF",
                "SMPTE timecode timing cannot be remapped to score PPQ",
            ));
        }
    };
    if source_ppq == 0 {
        return Err(ImportError::invalid("SMF", "metric PPQ must be positive"));
    }

    let mut voices = Vec::with_capacity(smf.tracks.len());
    for (track_index, track) in smf.tracks.iter().enumerate() {
        let mut absolute = 0_u64;
        let mut name = format!("track {}", track_index + 1);
        let mut open: HashMap<(u8, u8), VecDeque<OpenNote>> = HashMap::new();
        let mut notes = Vec::new();
        let mut bends = Vec::new();

        for event in track {
            absolute = absolute
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| ImportError::invalid("SMF", "track tick position overflowed"))?;
            match event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(raw)) => {
                    name = String::from_utf8_lossy(raw).into_owned();
                }
                TrackEventKind::Midi { channel, message } => {
                    let channel = channel.as_int();
                    match message {
                        MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                            open.entry((channel, key.as_int()))
                                .or_default()
                                .push_back(OpenNote {
                                    start: remap_tick(absolute, source_ppq)?,
                                    velocity: vel.as_int(),
                                });
                        }
                        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                            if let Some(started) = open
                                .get_mut(&(channel, key.as_int()))
                                .and_then(VecDeque::pop_front)
                            {
                                let end = remap_tick(absolute, source_ppq)?;
                                notes.push(NoteData {
                                    start: started.start,
                                    duration: (end - started.start).max(0),
                                    pitch: key.as_int(),
                                    velocity: started.velocity,
                                    channel,
                                });
                            }
                        }
                        MidiMessage::PitchBend { bend } => {
                            bends.push(BendData {
                                start: remap_tick(absolute, source_ppq)?,
                                duration: 0,
                                value: bend.as_int(),
                                channel,
                            });
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        if !open.values().all(VecDeque::is_empty) {
            return Err(ImportError::invalid(
                "SMF",
                format!("track {} ends with sounding notes", track_index + 1),
            ));
        }
        notes.sort_by_key(|note| (note.start, note.channel, note.pitch));
        bends.sort_by_key(|bend| (bend.start, bend.channel));
        if !notes.is_empty() || !bends.is_empty() {
            voices.push(VoiceData { name, notes, bends });
        }
    }
    if voices.is_empty() {
        voices.push(VoiceData {
            name: "empty".to_owned(),
            notes: Vec::new(),
            bends: Vec::new(),
        });
    }
    score_schema("smf", &voices, bytes)
}
