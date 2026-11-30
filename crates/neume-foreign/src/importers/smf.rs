use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use panproto_schema::Schema;

use super::schema::score_schema;
use super::{BendData, ImportError, NoteData, ScoreData, TimelineData, VoiceData};
use neume_core::Meter;

const TARGET_PPQ: i64 = 480;

#[derive(Clone, Copy)]
struct OpenNote {
    start: i64,
    velocity: u8,
}

fn insert_tempo(changes: &mut BTreeMap<i64, f64>, tick: i64, bpm: f64) -> Result<(), ImportError> {
    if let Some(existing) = changes.get(&tick)
        && (*existing - bpm).abs() > f64::EPSILON
    {
        return Err(ImportError::invalid(
            "SMF",
            format!("conflicting tempo metas at canonical tick {tick}"),
        ));
    }
    changes.insert(tick, bpm);
    Ok(())
}

fn insert_meter(
    changes: &mut BTreeMap<i64, Meter>,
    tick: i64,
    meter: Meter,
) -> Result<(), ImportError> {
    if let Some(existing) = changes.get(&tick)
        && *existing != meter
    {
        return Err(ImportError::invalid(
            "SMF",
            format!("conflicting time-signature metas at canonical tick {tick}"),
        ));
    }
    changes.insert(tick, meter);
    Ok(())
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
    let mut title = String::new();
    let mut extent = 0_i64;
    let mut tempo_changes = BTreeMap::<i64, f64>::new();
    let mut meter_changes = BTreeMap::<i64, Meter>::new();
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
                    if track_index == 0 && title.is_empty() {
                        title.clone_from(&name);
                    }
                }
                TrackEventKind::Meta(MetaMessage::Tempo(micros)) => {
                    let tick = remap_tick(absolute, source_ppq)?;
                    let micros = micros.as_int();
                    if micros == 0 {
                        return Err(ImportError::invalid(
                            "SMF",
                            "tempo meta has zero microseconds per quarter",
                        ));
                    }
                    insert_tempo(&mut tempo_changes, tick, 60_000_000.0 / f64::from(micros))?;
                }
                TrackEventKind::Meta(MetaMessage::TimeSignature(
                    numerator,
                    denominator_power,
                    _,
                    _,
                )) => {
                    let denominator =
                        1_u32
                            .checked_shl(u32::from(denominator_power))
                            .ok_or_else(|| {
                                ImportError::invalid("SMF", "time-signature denominator overflowed")
                            })?;
                    if numerator == 0 || denominator == 0 {
                        return Err(ImportError::invalid(
                            "SMF",
                            "time-signature components must be positive",
                        ));
                    }
                    insert_meter(
                        &mut meter_changes,
                        remap_tick(absolute, source_ppq)?,
                        Meter::new(u32::from(numerator), denominator),
                    )?;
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

        extent = extent.max(remap_tick(absolute, source_ppq)?);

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
    let bpm = tempo_changes.remove(&0).unwrap_or(120.0);
    let meter = meter_changes.remove(&0).unwrap_or_else(Meter::standard);
    let mut change_ticks = BTreeSet::new();
    change_ticks.extend(tempo_changes.keys().copied());
    change_ticks.extend(meter_changes.keys().copied());
    let change_ticks = change_ticks
        .into_iter()
        .filter(|tick| *tick >= 0 && *tick < extent)
        .collect::<Vec<_>>();
    let mut current_bpm = bpm;
    let mut current_meter = meter;
    let mut timeline = Vec::with_capacity(change_ticks.len());
    for (index, start) in change_ticks.iter().copied().enumerate() {
        if let Some(changed) = tempo_changes.get(&start) {
            current_bpm = *changed;
        }
        if let Some(changed) = meter_changes.get(&start) {
            current_meter = *changed;
        }
        let end = change_ticks.get(index + 1).copied().unwrap_or(extent);
        timeline.push(TimelineData {
            start,
            end,
            meter: current_meter,
            bpm: current_bpm,
        });
    }
    score_schema(
        "smf",
        &ScoreData {
            title,
            bpm,
            meter,
            extent,
            timeline,
            voices,
        },
        bytes,
    )
}
