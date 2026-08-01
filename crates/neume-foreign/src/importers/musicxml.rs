use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Cursor;

use panproto_schema::Schema;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event as XmlEvent};

use super::schema::score_schema;
use super::{BendData, ImportError, NoteData, ScoreData, TimelineData, VoiceData};
use neume_core::Meter;

const TARGET_PPQ: i64 = 480;

#[derive(Default)]
struct NoteBuilder {
    chord: bool,
    rest: bool,
    step: String,
    alter: i32,
    octave: i32,
    duration: i64,
    voice: String,
    bend_semitones: Option<f32>,
}

fn insert_tempo(changes: &mut BTreeMap<i64, f64>, tick: i64, bpm: f64) -> Result<(), ImportError> {
    if let Some(existing) = changes.get(&tick)
        && (*existing - bpm).abs() > f64::EPSILON
    {
        return Err(ImportError::invalid(
            "MusicXML",
            format!("parts declare conflicting tempos at canonical tick {tick}"),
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
            "MusicXML",
            format!("parts declare conflicting time signatures at canonical tick {tick}"),
        ));
    }
    changes.insert(tick, meter);
    Ok(())
}

fn local_name(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}

fn attr(
    start: &BytesStart<'_>,
    key: &[u8],
    decoder: quick_xml::encoding::Decoder,
) -> Result<Option<String>, ImportError> {
    for attribute in start.attributes() {
        let attribute =
            attribute.map_err(|error| ImportError::invalid("MusicXML", error.to_string()))?;
        if local_name(attribute.key.as_ref()) == key {
            return attribute
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder)
                .map(|value| Some(value.into_owned()))
                .map_err(|error| ImportError::invalid("MusicXML", error.to_string()));
        }
    }
    Ok(None)
}

fn text_i64(value: &str, element: &str) -> Result<i64, ImportError> {
    value.trim().parse::<i64>().map_err(|error| {
        ImportError::invalid(
            "MusicXML",
            format!("invalid <{element}> value `{value}`: {error}"),
        )
    })
}

fn resolve_reference(reference: &str) -> Result<String, ImportError> {
    if let Some(value) = quick_xml::escape::resolve_predefined_entity(reference) {
        return Ok(value.to_owned());
    }
    let codepoint = if let Some(hex) = reference.strip_prefix("#x") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        reference
            .strip_prefix('#')
            .and_then(|decimal| decimal.parse::<u32>().ok())
    };
    codepoint
        .and_then(char::from_u32)
        .map(|value| value.to_string())
        .ok_or_else(|| {
            ImportError::invalid(
                "MusicXML",
                format!("unresolved XML entity reference `&{reference};`"),
            )
        })
}

fn step_to_semitone(step: &str) -> Option<i32> {
    match step {
        "C" => Some(0),
        "D" => Some(2),
        "E" => Some(4),
        "F" => Some(5),
        "G" => Some(7),
        "A" => Some(9),
        "B" => Some(11),
        _ => None,
    }
}

fn scale_duration(duration: i64, divisions: i64) -> Result<i64, ImportError> {
    if duration < 0 || divisions <= 0 {
        return Err(ImportError::invalid(
            "MusicXML",
            "durations must be non-negative and divisions must be positive",
        ));
    }
    let numerator = i128::from(duration) * i128::from(TARGET_PPQ);
    let rounded = (numerator + i128::from(divisions) / 2) / i128::from(divisions);
    i64::try_from(rounded)
        .map_err(|_| ImportError::invalid("MusicXML", "duration exceeds the i64 timeline"))
}

fn push_note(
    note: NoteBuilder,
    part_id: &str,
    part_name: &str,
    divisions: i64,
    cursor: &mut i64,
    last_onsets: &mut HashMap<String, i64>,
    voices: &mut BTreeMap<(String, String), VoiceData>,
) -> Result<(), ImportError> {
    let voice_label = if note.voice.is_empty() {
        "1".to_owned()
    } else {
        note.voice
    };
    let duration = scale_duration(note.duration, divisions)?;
    let start = if note.chord {
        last_onsets.get(&voice_label).copied().ok_or_else(|| {
            ImportError::invalid("MusicXML", "a chord note has no preceding onset")
        })?
    } else {
        *cursor
    };
    start.checked_add(duration).ok_or_else(|| {
        ImportError::invalid("MusicXML", "note end exceeds the canonical i64 timeline")
    })?;

    if !note.rest {
        let semitone = step_to_semitone(note.step.trim()).ok_or_else(|| {
            ImportError::invalid("MusicXML", format!("invalid pitch step `{}`", note.step))
        })?;
        let octave_base = note
            .octave
            .checked_add(1)
            .and_then(|octave| octave.checked_mul(12))
            .ok_or_else(|| ImportError::invalid("MusicXML", "pitch arithmetic overflowed"))?;
        let chromatic_offset = semitone
            .checked_add(note.alter)
            .ok_or_else(|| ImportError::invalid("MusicXML", "pitch arithmetic overflowed"))?;
        let pitch = octave_base
            .checked_add(chromatic_offset)
            .ok_or_else(|| ImportError::invalid("MusicXML", "pitch arithmetic overflowed"))?;
        let pitch = u8::try_from(pitch)
            .ok()
            .filter(|value| *value <= 127)
            .ok_or_else(|| ImportError::invalid("MusicXML", "pitch is outside MIDI 0..=127"))?;
        let channel = voice_label
            .parse::<u8>()
            .unwrap_or(1)
            .saturating_sub(1)
            .min(15);
        let key = (part_id.to_owned(), voice_label.clone());
        let imported = voices.entry(key).or_insert_with(|| VoiceData {
            name: if voice_label == "1" {
                part_name.to_owned()
            } else {
                format!("{part_name} voice {voice_label}")
            },
            notes: Vec::new(),
            bends: Vec::new(),
        });
        imported.notes.push(NoteData {
            start,
            duration,
            pitch,
            velocity: 100,
            channel,
        });
        if let Some(semitones) = note.bend_semitones {
            let bend = neume_core::PitchBendEvent::from_semitones(
                start, duration, semitones, 2.0, channel,
            );
            imported.bends.push(BendData {
                start,
                duration,
                value: bend.value(),
                channel,
            });
        }
        last_onsets.insert(voice_label, start);
    }
    if !note.chord {
        *cursor = cursor.checked_add(duration).ok_or_else(|| {
            ImportError::invalid("MusicXML", "score exceeds the canonical i64 timeline")
        })?;
    }
    Ok(())
}

/// Parse a MusicXML partwise score into a canonical `neume_core` schema.
///
/// Notes, parts, numeric voices, chords, rests, divisions, backups, forwards,
/// and duration-based tuplets are represented. Pitch-bend values attached to
/// notes become first-class bend events.
pub fn parse_musicxml(bytes: &[u8]) -> Result<Schema, ImportError> {
    let mut reader = Reader::from_reader(Cursor::new(bytes));
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut stack: Vec<Vec<u8>> = Vec::new();
    let mut text = String::new();
    let mut score_parts = HashMap::<String, String>::new();
    let mut part_order = Vec::<String>::new();
    let mut score_part_id: Option<String> = None;
    let mut current_part: Option<String> = None;
    let mut current_note: Option<NoteBuilder> = None;
    let mut current_move: Option<(&'static str, i64)> = None;
    let mut divisions = 480_i64;
    let mut cursor = 0_i64;
    let mut last_onsets = HashMap::new();
    let mut voices = BTreeMap::<(String, String), VoiceData>::new();
    let mut seen_score_partwise = false;
    let mut title = String::new();
    let mut extent = 0_i64;
    let mut tempo_changes = BTreeMap::<i64, f64>::new();
    let mut meter_changes = BTreeMap::<i64, Meter>::new();
    let mut time_beats: Option<u32> = None;
    let mut time_unit: Option<u32> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(XmlEvent::Start(start)) => {
                let name = local_name(start.name().as_ref()).to_vec();
                match name.as_slice() {
                    b"score-partwise" => seen_score_partwise = true,
                    b"score-part" => {
                        score_part_id = attr(&start, b"id", reader.decoder())?;
                    }
                    b"part" => {
                        let id = attr(&start, b"id", reader.decoder())?.ok_or_else(|| {
                            ImportError::invalid("MusicXML", "<part> lacks its required id")
                        })?;
                        if !part_order.contains(&id) {
                            part_order.push(id.clone());
                        }
                        current_part = Some(id);
                        cursor = 0;
                        last_onsets.clear();
                    }
                    b"note" => current_note = Some(NoteBuilder::default()),
                    b"backup" => current_move = Some(("backup", 0)),
                    b"forward" => current_move = Some(("forward", 0)),
                    b"time" => {
                        time_beats = None;
                        time_unit = None;
                    }
                    b"sound" => {
                        if let Some(value) = attr(&start, b"tempo", reader.decoder())? {
                            let bpm = value.parse::<f64>().map_err(|error| {
                                ImportError::invalid(
                                    "MusicXML",
                                    format!("invalid sound tempo `{value}`: {error}"),
                                )
                            })?;
                            if !bpm.is_finite() || bpm <= 0.0 {
                                return Err(ImportError::invalid(
                                    "MusicXML",
                                    "sound tempo must be positive",
                                ));
                            }
                            insert_tempo(&mut tempo_changes, cursor, bpm)?;
                        }
                    }
                    _ => {}
                }
                stack.push(name);
                text.clear();
            }
            Ok(XmlEvent::Empty(empty)) => {
                let qualified = empty.name();
                let name = local_name(qualified.as_ref());
                if let Some(note) = current_note.as_mut() {
                    match name {
                        b"chord" => note.chord = true,
                        b"rest" => note.rest = true,
                        b"slide" => {
                            note.bend_semitones.get_or_insert(0.0);
                        }
                        _ => {}
                    }
                }
                if name == b"sound"
                    && let Some(value) = attr(&empty, b"tempo", reader.decoder())?
                {
                    let bpm = value.parse::<f64>().map_err(|error| {
                        ImportError::invalid(
                            "MusicXML",
                            format!("invalid sound tempo `{value}`: {error}"),
                        )
                    })?;
                    if !bpm.is_finite() || bpm <= 0.0 {
                        return Err(ImportError::invalid(
                            "MusicXML",
                            "sound tempo must be positive",
                        ));
                    }
                    insert_tempo(&mut tempo_changes, cursor, bpm)?;
                }
            }
            Ok(XmlEvent::Text(value)) => {
                let decoded = value
                    .xml10_content()
                    .map_err(|error| ImportError::invalid("MusicXML", error.to_string()))?;
                text.push_str(&decoded);
            }
            Ok(XmlEvent::CData(value)) => {
                let decoded = value
                    .decode()
                    .map_err(|error| ImportError::invalid("MusicXML", error.to_string()))?;
                text.push_str(&decoded);
            }
            Ok(XmlEvent::GeneralRef(value)) => {
                let reference = value
                    .decode()
                    .map_err(|error| ImportError::invalid("MusicXML", error.to_string()))?;
                text.push_str(&resolve_reference(&reference)?);
            }
            Ok(XmlEvent::End(end)) => {
                let qualified = end.name();
                let name = local_name(qualified.as_ref());
                let value = text.trim();
                if let Some(note) = current_note.as_mut() {
                    match name {
                        b"step" => value.clone_into(&mut note.step),
                        b"alter" => {
                            note.alter =
                                i32::try_from(text_i64(value, "alter")?).map_err(|_| {
                                    ImportError::invalid(
                                        "MusicXML",
                                        format!("<alter> value `{value}` is outside the i32 range"),
                                    )
                                })?;
                        }
                        b"octave" => {
                            note.octave =
                                i32::try_from(text_i64(value, "octave")?).map_err(|_| {
                                    ImportError::invalid(
                                        "MusicXML",
                                        format!(
                                            "<octave> value `{value}` is outside the i32 range"
                                        ),
                                    )
                                })?;
                        }
                        b"duration" => note.duration = text_i64(value, "duration")?,
                        b"voice" => value.clone_into(&mut note.voice),
                        b"bend-alter" | b"pitch-bend" => {
                            note.bend_semitones = Some(value.parse::<f32>().map_err(|error| {
                                ImportError::invalid(
                                    "MusicXML",
                                    format!("invalid pitch bend `{value}`: {error}"),
                                )
                            })?);
                        }
                        _ => {}
                    }
                }
                match name {
                    b"work-title" => value.clone_into(&mut title),
                    b"part-name" => {
                        if let Some(id) = score_part_id.as_ref() {
                            score_parts.insert(id.clone(), value.to_owned());
                        }
                    }
                    b"score-part" => score_part_id = None,
                    b"divisions" if current_note.is_none() => {
                        divisions = text_i64(value, "divisions")?;
                        if divisions <= 0 {
                            return Err(ImportError::invalid(
                                "MusicXML",
                                "<divisions> must be positive",
                            ));
                        }
                    }
                    b"beats" if current_note.is_none() => {
                        time_beats =
                            Some(u32::try_from(text_i64(value, "beats")?).map_err(|_| {
                                ImportError::invalid(
                                    "MusicXML",
                                    "time-signature beats are outside the u32 range",
                                )
                            })?);
                    }
                    b"beat-type" if current_note.is_none() => {
                        time_unit =
                            Some(u32::try_from(text_i64(value, "beat-type")?).map_err(|_| {
                                ImportError::invalid(
                                    "MusicXML",
                                    "time-signature beat type is outside the u32 range",
                                )
                            })?);
                    }
                    b"time" if current_note.is_none() => {
                        if let (Some(beats), Some(unit)) = (time_beats.take(), time_unit.take()) {
                            if beats == 0 || unit == 0 {
                                return Err(ImportError::invalid(
                                    "MusicXML",
                                    "time-signature components must be positive",
                                ));
                            }
                            insert_meter(&mut meter_changes, cursor, Meter::new(beats, unit))?;
                        }
                    }
                    b"duration" if current_move.is_some() && current_note.is_none() => {
                        if let Some((_, duration)) = current_move.as_mut() {
                            *duration = text_i64(value, "duration")?;
                        }
                    }
                    b"backup" | b"forward" => {
                        if let Some((direction, amount)) = current_move.take() {
                            let amount = scale_duration(amount, divisions)?;
                            if direction == "backup" {
                                cursor = cursor.checked_sub(amount).ok_or_else(|| {
                                    ImportError::invalid(
                                        "MusicXML",
                                        "backup exceeds the canonical i64 timeline",
                                    )
                                })?;
                                if cursor < 0 {
                                    return Err(ImportError::invalid(
                                        "MusicXML",
                                        "backup moves before the start of the score",
                                    ));
                                }
                            } else {
                                cursor = cursor.checked_add(amount).ok_or_else(|| {
                                    ImportError::invalid(
                                        "MusicXML",
                                        "forward exceeds the canonical i64 timeline",
                                    )
                                })?;
                            }
                        }
                    }
                    b"note" => {
                        let note = current_note.take().ok_or_else(|| {
                            ImportError::invalid("MusicXML", "unbalanced <note> element")
                        })?;
                        let part_id = current_part.as_deref().ok_or_else(|| {
                            ImportError::invalid("MusicXML", "<note> appears outside a <part>")
                        })?;
                        let part_name = score_parts.get(part_id).map_or(part_id, String::as_str);
                        push_note(
                            note,
                            part_id,
                            part_name,
                            divisions,
                            &mut cursor,
                            &mut last_onsets,
                            &mut voices,
                        )?;
                    }
                    b"part" => {
                        extent = extent.max(cursor);
                        current_part = None;
                    }
                    _ => {}
                }
                stack.pop();
                text.clear();
            }
            Ok(XmlEvent::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(ImportError::invalid("MusicXML", error.to_string())),
        }
        buf.clear();
    }

    if !seen_score_partwise {
        return Err(ImportError::invalid(
            "MusicXML",
            "document root is not <score-partwise>",
        ));
    }
    let mut voices_with_keys: Vec<((String, String), VoiceData)> = voices.into_iter().collect();
    voices_with_keys.sort_by(|((part_a, voice_a), _), ((part_b, voice_b), _)| {
        let part_a = part_order.iter().position(|part| part == part_a);
        let part_b = part_order.iter().position(|part| part == part_b);
        part_a
            .cmp(&part_b)
            .then_with(|| {
                voice_a
                    .parse::<u32>()
                    .unwrap_or(u32::MAX)
                    .cmp(&voice_b.parse::<u32>().unwrap_or(u32::MAX))
            })
            .then_with(|| voice_a.cmp(voice_b))
    });
    let mut voices: Vec<VoiceData> = voices_with_keys
        .into_iter()
        .map(|(_, voice)| voice)
        .collect();
    for voice in &mut voices {
        voice
            .notes
            .sort_by_key(|note| (note.start, note.channel, note.pitch));
        voice.bends.sort_by_key(|bend| (bend.start, bend.channel));
    }
    if voices.is_empty() {
        return Err(ImportError::invalid(
            "MusicXML",
            "score contains no pitched notes",
        ));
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
        "musicxml",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn score(body: &str) -> String {
        format!(
            "<score-partwise>\
               <part-list><score-part id=\"P1\"><part-name>Part</part-name></score-part></part-list>\
               <part id=\"P1\"><measure number=\"1\">\
                 <attributes><divisions>480</divisions></attributes>\
                 {body}\
               </measure></part>\
             </score-partwise>"
        )
    }

    fn note(duration: i64, alter: &str, octave: &str) -> String {
        format!(
            "<note><pitch><step>C</step><alter>{alter}</alter><octave>{octave}</octave></pitch>\
             <duration>{duration}</duration><voice>1</voice></note>"
        )
    }

    #[test]
    fn rejects_alter_and_octave_outside_i32_without_wrapping() {
        for body in [note(480, "2147483648", "4"), note(480, "0", "2147483648")] {
            let error = parse_musicxml(score(&body).as_bytes()).unwrap_err();
            assert!(
                error.to_string().contains("outside the i32 range"),
                "{error}"
            );
        }
    }

    #[test]
    fn rejects_note_end_beyond_canonical_timeline() {
        let duration = i64::MAX / 2 + 1;
        let body = format!("{}{}", note(duration, "0", "4"), note(duration, "0", "4"));
        let error = parse_musicxml(score(&body).as_bytes()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("note end exceeds the canonical i64 timeline"),
            "{error}"
        );
    }

    #[test]
    fn rejects_backup_before_score_start() {
        let body = "<backup><duration>1</duration></backup>";
        let error = parse_musicxml(score(body).as_bytes()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("backup moves before the start of the score"),
            "{error}"
        );
    }

    #[test]
    fn rejects_forward_beyond_canonical_timeline() {
        let body = format!(
            "<forward><duration>{}</duration></forward>\
             <forward><duration>1</duration></forward>",
            i64::MAX
        );
        let error = parse_musicxml(score(&body).as_bytes()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("forward exceeds the canonical i64 timeline"),
            "{error}"
        );
    }
}
