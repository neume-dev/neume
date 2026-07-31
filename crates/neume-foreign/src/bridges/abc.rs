//! ABC notation → `Pattern<MidiEvent>` bridge.
//!
//! Walks the parsed ABC Schema's `tune_body` to find every `note` vertex
//! (descendants of `note_construct`/`beam`), reads its `note_letter`
//! child for the pitch, and emits a `MidiEvent` per note.
//!
//! ABC pitch convention:
//!
//! - Uppercase letters `C, D, E, F, G, A, B` are the lower octave
//!   (MIDI 48 to 59 = C3 to B3).
//! - Lowercase letters `c, d, e, f, g, a, b` are middle octave
//!   (MIDI 60 to 71 = C4 to B4).
//! - Octave punctuation `'` (apostrophe) raises by 12 semitones;
//!   `,` (comma) lowers by 12.
//! - Accidentals via prefix: `^` = sharp (+1), `_` = flat (-1), `=` = natural (no change).
//!
//! Default duration: one quarter note (BAR/4); every note in the
//! current bridge surface is emitted at that duration.

use neume_core::articulation::{Articulation, EventDecoration};
use neume_core::ticks::{BAR, Ticks};
use neume_core::{AnnotatedMidiEvent, Event, MidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Schema, Vertex};
use thiserror::Error;

/// Errors raised by the ABC bridge.
#[derive(Debug, Error)]
pub enum AbcBridgeError {
    /// The parsed Schema has no `source_file` root.
    #[error("abc schema has no source_file")]
    NoSourceFile,
    /// A `note_letter` couldn't be parsed.
    #[error("abc: unknown note letter `{0}`")]
    UnknownNoteLetter(String),
    /// MidiEvent construction failed.
    #[error("abc: invalid midi event: {0}")]
    InvalidMidi(String),
    /// A valid ABC construct is outside the selected annotated score route.
    #[error("abc: unsupported score construct `{0}`")]
    UnsupportedConstruct(String),
}

/// One ABC tune projected to annotated events and its complete rhythmic
/// extent, including rests after the final sounding event.
#[derive(Clone, Debug, PartialEq)]
pub struct AbcPatternProjection {
    /// Notes and coincident chord tones.
    pub pattern: Pattern<AnnotatedMidiEvent>,
    /// Cursor position after consuming all native notes and rests.
    pub duration_ticks: Ticks,
}

/// Translate an ABC `note_letter` literal (`C`, `D`, ..., `c`, `d`, ...)
/// to an absolute MIDI pitch (assuming no octave shift). Uppercase
/// letters land in the C3 octave (48 to 59); lowercase in C4 (60 to 71).
///
/// Returns `None` for non-pitch letters (e.g. `R` for rest in some ABC
/// dialects, though our grammar reports rests as a separate vertex kind).
#[must_use]
pub fn note_letter_to_pitch(letter: &str) -> Option<u8> {
    let byte = letter.as_bytes().first()?;
    match byte {
        // Uppercase: C3..B3
        b'C' => Some(48),
        b'D' => Some(50),
        b'E' => Some(52),
        b'F' => Some(53),
        b'G' => Some(55),
        b'A' => Some(57),
        b'B' => Some(59),
        // Lowercase: C4..B4
        b'c' => Some(60),
        b'd' => Some(62),
        b'e' => Some(64),
        b'f' => Some(65),
        b'g' => Some(67),
        b'a' => Some(69),
        b'b' => Some(71),
        _ => None,
    }
}

fn vertex_start_byte(schema: &Schema, vid: &str) -> Option<i64> {
    let cs = schema.constraints.get(&Name::from(vid))?;
    cs.iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == "start-byte"
        })?
        .value
        .parse::<i64>()
        .ok()
}

fn vertex_literal(schema: &Schema, vid: &str) -> Option<String> {
    let cs = schema.constraints.get(&Name::from(vid))?;
    cs.iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == "literal-value"
        })
        .map(|c| c.value.clone())
}

/// Enumerate every vertex of a specific kind in source-byte order.
fn vertices_of_kind<'a>(schema: &'a Schema, target_kind: &str) -> Vec<&'a Vertex> {
    let mut out: Vec<(&Vertex, i64)> = schema
        .vertices
        .values()
        .filter(|v| {
            let k: &str = v.kind.as_ref();
            k == target_kind
        })
        .map(|v| {
            let id: &str = v.id.as_ref();
            (v, vertex_start_byte(schema, id).unwrap_or(i64::MAX))
        })
        .collect();
    out.sort_by_key(|(_, b)| *b);
    out.into_iter().map(|(v, _)| v).collect()
}

/// Find a direct `child_of` descendant of `parent_id` with a specific kind.
fn find_child_of_kind<'a>(
    schema: &'a Schema,
    parent_id: &str,
    target_kind: &str,
) -> Option<&'a Vertex> {
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if kind != "child_of" || src != parent_id {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        let Some(v) = schema.vertices.get(&Name::from(tgt)) else {
            continue;
        };
        let k: &str = v.kind.as_ref();
        if k == target_kind {
            return Some(v);
        }
    }
    None
}

fn children_of<'a>(schema: &'a Schema, parent_id: &str) -> Vec<&'a Vertex> {
    let mut out = Vec::new();
    for edge in schema.edges.keys() {
        if edge.src.as_ref() != parent_id {
            continue;
        }
        if let Some(vertex) = schema.vertices.get(&edge.tgt) {
            out.push(vertex);
        }
    }
    out.sort_by_key(|vertex| vertex_start_byte(schema, vertex.id.as_ref()).unwrap_or(i64::MAX));
    out
}

fn descendant_ids(schema: &Schema, parent_id: &str) -> std::collections::HashSet<Name> {
    let mut found = std::collections::HashSet::new();
    let mut stack = vec![Name::from(parent_id)];
    while let Some(parent) = stack.pop() {
        for edge in schema.outgoing.get(&parent).into_iter().flatten() {
            if found.insert(edge.tgt.clone()) {
                stack.push(edge.tgt.clone());
            }
        }
    }
    found
}

fn unit_note_ticks(schema: &Schema, allowed: &std::collections::HashSet<Name>) -> Ticks {
    for vertex in schema.vertices.values() {
        if !allowed.contains(&vertex.id) || vertex.kind.as_ref() != "tune_header_info_line" {
            continue;
        }
        let children = children_of(schema, vertex.id.as_ref());
        let is_unit = children
            .iter()
            .any(|child| child.kind.as_ref() == "unit_note_length");
        if !is_unit {
            continue;
        }
        let Some(value) = children
            .iter()
            .find(|child| child.kind.as_ref() == "noCommentText")
            .and_then(|child| vertex_literal(schema, child.id.as_ref()))
        else {
            continue;
        };
        if let Some((numerator, denominator)) = value.trim().split_once('/')
            && let (Ok(numerator), Ok(denominator)) =
                (numerator.parse::<i64>(), denominator.parse::<i64>())
            && denominator > 0
        {
            return BAR * numerator / denominator;
        }
    }
    BAR / 8
}

fn rhythm_multiplier(value: Option<String>) -> f64 {
    let Some(value) = value else {
        return 1.0;
    };
    let value = value.trim();
    if let Some(divisor) = value.strip_prefix('/') {
        return divisor
            .parse::<f64>()
            .ok()
            .filter(|divisor| *divisor > 0.0)
            .map_or(0.5, |divisor| 1.0 / divisor);
    }
    value.parse::<f64>().unwrap_or(1.0)
}

fn note_pitch(schema: &Schema, note_id: &str) -> Result<Option<u8>, AbcBridgeError> {
    if find_child_of_kind(schema, note_id, "rest").is_some() {
        return Ok(None);
    }
    let Some(letter) = find_child_of_kind(schema, note_id, "note_letter") else {
        return Ok(None);
    };
    let literal = vertex_literal(schema, letter.id.as_ref()).unwrap_or_default();
    let mut pitch = i16::from(
        note_letter_to_pitch(&literal)
            .ok_or_else(|| AbcBridgeError::UnknownNoteLetter(literal.clone()))?,
    );
    if let Some(alteration) = find_child_of_kind(schema, note_id, "alteration")
        .and_then(|vertex| vertex_literal(schema, vertex.id.as_ref()))
    {
        pitch += alteration
            .chars()
            .map(|ch| match ch {
                '^' => 1,
                '_' => -1,
                _ => 0,
            })
            .sum::<i16>();
    }
    if let Some(octave) = find_child_of_kind(schema, note_id, "octave")
        .and_then(|vertex| vertex_literal(schema, vertex.id.as_ref()))
    {
        pitch += octave
            .chars()
            .map(|ch| match ch {
                '\'' => 12,
                ',' => -12,
                _ => 0,
            })
            .sum::<i16>();
    }
    u8::try_from(pitch)
        .ok()
        .filter(|pitch| *pitch <= 127)
        .map(Some)
        .ok_or_else(|| AbcBridgeError::InvalidMidi(format!("pitch {pitch} is outside MIDI")))
}

fn abc_to_pattern_in_set(
    schema: &Schema,
    allowed: &std::collections::HashSet<Name>,
) -> Result<Pattern<MidiEvent>, AbcBridgeError> {
    let unit = unit_note_ticks(schema, allowed);
    let mut notes = vertices_of_kind(schema, "note")
        .into_iter()
        .filter(|note| allowed.contains(&note.id))
        .collect::<Vec<_>>();
    notes.sort_by_key(|note| vertex_start_byte(schema, note.id.as_ref()).unwrap_or(i64::MAX));
    let mut events = Vec::new();
    let mut cursor: Ticks = 0;
    for note in notes {
        let rhythm = find_child_of_kind(schema, note.id.as_ref(), "rhythm")
            .and_then(|vertex| vertex_literal(schema, vertex.id.as_ref()));
        let duration = ((unit as f64) * rhythm_multiplier(rhythm)).round() as Ticks;
        if let Some(pitch) = note_pitch(schema, note.id.as_ref())? {
            events.push(
                MidiEvent::new(cursor, duration.max(1), pitch, 100, 0)
                    .map_err(|error| AbcBridgeError::InvalidMidi(error.to_string()))?,
            );
        }
        cursor += duration.max(1);
    }
    Ok(Pattern::from_events(events, "abc"))
}

/// Translate only the notes contained by one ABC `tune` vertex.
pub(crate) fn abc_tune_to_pattern(
    schema: &Schema,
    tune_id: &str,
) -> Result<Pattern<MidiEvent>, AbcBridgeError> {
    abc_to_pattern_in_set(schema, &descendant_ids(schema, tune_id))
}

/// Translate one ABC tune into annotated events without flattening chords or
/// discarding its silent extent. Phase one recognizes `!accent!` and ties.
pub fn abc_tune_to_annotated_pattern(
    schema: &Schema,
    tune_id: &str,
) -> Result<AbcPatternProjection, AbcBridgeError> {
    let allowed = descendant_ids(schema, tune_id);
    let unit = exact_unit_note_ticks(schema, &allowed)?;
    let body = children_of(schema, tune_id)
        .into_iter()
        .find(|vertex| vertex.kind.as_ref() == "tune_body")
        .ok_or_else(|| AbcBridgeError::UnsupportedConstruct("missing tune_body".into()))?;
    validate_accidental_carry(
        schema,
        body.id.as_ref(),
        &mut std::collections::HashMap::new(),
    )?;
    let mut events = Vec::new();
    let mut cursor = 0;
    let mut pending = Vec::new();
    decode_abc_container(
        schema,
        body.id.as_ref(),
        unit,
        &mut cursor,
        &mut events,
        &mut pending,
    )?;
    if !pending.is_empty() {
        return Err(AbcBridgeError::UnsupportedConstruct(
            "decoration without a following note".into(),
        ));
    }
    Ok(AbcPatternProjection {
        pattern: Pattern::from_events(events, "abc"),
        duration_ticks: cursor,
    })
}

fn validate_accidental_carry(
    schema: &Schema,
    parent: &str,
    state: &mut std::collections::HashMap<String, i8>,
) -> Result<(), AbcBridgeError> {
    let children = children_of(schema, parent);
    let mut index = 0;
    while index < children.len() {
        let vertex = children[index];
        match vertex.kind.as_ref() {
            "note_construct" => {
                if let Some(note) = find_child_of_kind(schema, vertex.id.as_ref(), "note") {
                    validate_note_accidental(schema, note, state)?;
                }
            }
            "beam" => validate_accidental_carry(schema, vertex.id.as_ref(), state)?,
            "open_chord" => {
                let mut scan = index + 1;
                while scan < children.len() && children[scan].kind.as_ref() == "chord_note" {
                    if let Some(note) =
                        find_child_of_kind(schema, children[scan].id.as_ref(), "note")
                    {
                        validate_note_accidental(schema, note, state)?;
                    }
                    scan += 1;
                }
            }
            "generic_bar_line" => state.clear(),
            "ERROR" => {
                for child in children_of(schema, vertex.id.as_ref()) {
                    if child.kind.as_ref() != "note_letter" {
                        continue;
                    }
                    let letter = vertex_literal(schema, child.id.as_ref()).unwrap_or_default();
                    if state
                        .iter()
                        .any(|(pitch, shift)| pitch.starts_with(&letter) && *shift != 0)
                    {
                        return Err(AbcBridgeError::UnsupportedConstruct(format!(
                            "implicit accidental carry for `{letter}`; repeat the accidental explicitly"
                        )));
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    Ok(())
}

fn validate_note_accidental(
    schema: &Schema,
    note: &Vertex,
    state: &mut std::collections::HashMap<String, i8>,
) -> Result<(), AbcBridgeError> {
    if find_child_of_kind(schema, note.id.as_ref(), "rest").is_some() {
        return Ok(());
    }
    let Some(letter_vertex) = find_child_of_kind(schema, note.id.as_ref(), "note_letter") else {
        return Ok(());
    };
    let letter = vertex_literal(schema, letter_vertex.id.as_ref()).unwrap_or_default();
    let octave = find_child_of_kind(schema, note.id.as_ref(), "octave")
        .and_then(|vertex| vertex_literal(schema, vertex.id.as_ref()))
        .unwrap_or_default();
    let key = format!("{letter}{octave}");
    if let Some(alteration) = find_child_of_kind(schema, note.id.as_ref(), "alteration")
        .and_then(|vertex| vertex_literal(schema, vertex.id.as_ref()))
    {
        let shift = alteration
            .chars()
            .map(|character| match character {
                '^' => 1,
                '_' => -1,
                _ => 0,
            })
            .sum();
        state.insert(key, shift);
    } else if state.get(&key).is_some_and(|shift| *shift != 0) {
        return Err(AbcBridgeError::UnsupportedConstruct(format!(
            "implicit accidental carry for `{key}`; repeat the accidental explicitly"
        )));
    }
    Ok(())
}

fn exact_unit_note_ticks(
    schema: &Schema,
    allowed: &std::collections::HashSet<Name>,
) -> Result<Ticks, AbcBridgeError> {
    for vertex in schema.vertices.values() {
        if !allowed.contains(&vertex.id) || vertex.kind.as_ref() != "tune_header_info_line" {
            continue;
        }
        let children = children_of(schema, vertex.id.as_ref());
        if !children
            .iter()
            .any(|child| child.kind.as_ref() == "unit_note_length")
        {
            continue;
        }
        let value = children
            .iter()
            .find(|child| child.kind.as_ref() == "noCommentText")
            .and_then(|child| vertex_literal(schema, child.id.as_ref()))
            .ok_or_else(|| {
                AbcBridgeError::UnsupportedConstruct("missing unit note length".into())
            })?;
        let (numerator, denominator) = value.trim().split_once('/').ok_or_else(|| {
            AbcBridgeError::UnsupportedConstruct(format!("invalid unit note length `{value}`"))
        })?;
        let numerator = numerator.parse::<Ticks>().map_err(|_| {
            AbcBridgeError::UnsupportedConstruct(format!("invalid unit note length `{value}`"))
        })?;
        let denominator = denominator.parse::<Ticks>().map_err(|_| {
            AbcBridgeError::UnsupportedConstruct(format!("invalid unit note length `{value}`"))
        })?;
        if numerator <= 0 || denominator <= 0 {
            return Err(AbcBridgeError::UnsupportedConstruct(format!(
                "non-positive unit note length `{value}`"
            )));
        }
        let scaled = BAR.checked_mul(numerator).ok_or_else(|| {
            AbcBridgeError::UnsupportedConstruct(format!(
                "unit note length `{value}` overflows ticks"
            ))
        })?;
        if scaled % denominator != 0 {
            return Err(AbcBridgeError::UnsupportedConstruct(format!(
                "unit note length `{value}` is not integral at 480 PPQ"
            )));
        }
        return Ok(scaled / denominator);
    }
    Ok(BAR / 8)
}

fn decode_abc_container(
    schema: &Schema,
    parent: &str,
    unit: Ticks,
    cursor: &mut Ticks,
    events: &mut Vec<AnnotatedMidiEvent>,
    pending: &mut Vec<Articulation>,
) -> Result<(), AbcBridgeError> {
    let children = children_of(schema, parent);
    let mut index = 0;
    while index < children.len() {
        let vertex = children[index];
        match vertex.kind.as_ref() {
            "symbol" => {
                let value = vertex_literal(schema, vertex.id.as_ref()).unwrap_or_default();
                match value.as_str() {
                    "!accent!" => pending.push(Articulation::Accent),
                    "-" => mark_previous_group_tied(events, *cursor)?,
                    other => {
                        return Err(AbcBridgeError::UnsupportedConstruct(format!(
                            "body symbol {other}"
                        )));
                    }
                }
                index += 1;
            }
            "decoration" | "decoration_shorthand" => {
                let value = vertex_literal(schema, vertex.id.as_ref()).unwrap_or_default();
                match value.as_str() {
                    "!accent!" | ">" => pending.push(Articulation::Accent),
                    other => {
                        return Err(AbcBridgeError::UnsupportedConstruct(format!(
                            "decoration {other}"
                        )));
                    }
                }
                index += 1;
            }
            "open_chord" => {
                let start = *cursor;
                let mut chord_notes = Vec::new();
                let mut scan = index + 1;
                while scan < children.len() && children[scan].kind.as_ref() == "chord_note" {
                    let note = find_child_of_kind(schema, children[scan].id.as_ref(), "note")
                        .ok_or_else(|| {
                            AbcBridgeError::UnsupportedConstruct("empty chord note".into())
                        })?;
                    let pitch = note_pitch(schema, note.id.as_ref())?.ok_or_else(|| {
                        AbcBridgeError::UnsupportedConstruct("rest inside chord".into())
                    })?;
                    chord_notes.push(pitch);
                    scan += 1;
                }
                if chord_notes.is_empty()
                    || scan >= children.len()
                    || children[scan].kind.as_ref() != "close_chord"
                {
                    return Err(AbcBridgeError::UnsupportedConstruct(format!(
                        "malformed chord near {:?}",
                        children[index..]
                            .iter()
                            .take(8)
                            .map(|vertex| vertex.kind.as_ref())
                            .collect::<Vec<&str>>()
                    )));
                }
                scan += 1;
                let duration = if scan < children.len() && children[scan].kind.as_ref() == "rhythm"
                {
                    let duration = duration_from_rhythm(schema, children[scan], unit)?;
                    scan += 1;
                    duration
                } else {
                    unit
                };
                let decoration = EventDecoration::from_articulations(std::mem::take(pending));
                for pitch in chord_notes {
                    let midi = MidiEvent::new(start, duration, pitch, 100, 0)
                        .map_err(|error| AbcBridgeError::InvalidMidi(error.to_string()))?;
                    events.push(AnnotatedMidiEvent::new(midi, decoration.clone(), None));
                }
                *cursor += duration;
                index = scan;
            }
            "note_construct" => {
                decode_note_construct(schema, vertex, unit, cursor, events, pending)?;
                index += 1;
            }
            "beam" => {
                decode_abc_container(schema, vertex.id.as_ref(), unit, cursor, events, pending)?;
                index += 1;
            }
            "generic_bar_line" => index += 1,
            "ERROR"
                if vertex_literal(schema, vertex.id.as_ref())
                    .is_some_and(|value| value.chars().all(char::is_whitespace)) =>
            {
                index += 1;
            }
            kind => {
                return Err(AbcBridgeError::UnsupportedConstruct(kind.to_owned()));
            }
        }
    }
    Ok(())
}

fn mark_previous_group_tied(
    events: &mut [AnnotatedMidiEvent],
    cursor: Ticks,
) -> Result<(), AbcBridgeError> {
    let Some(last) = events.last() else {
        return Err(AbcBridgeError::UnsupportedConstruct(
            "tie without a preceding note".into(),
        ));
    };
    if last.end_tick() != cursor {
        return Err(AbcBridgeError::UnsupportedConstruct(
            "tie after a rhythmic gap".into(),
        ));
    }
    let start = last.start_tick();
    for event in events
        .iter_mut()
        .rev()
        .take_while(|event| event.start_tick() == start && event.end_tick() == cursor)
    {
        event.decoration.push(Articulation::Tie);
    }
    Ok(())
}

fn decode_note_construct(
    schema: &Schema,
    construct: &Vertex,
    unit: Ticks,
    cursor: &mut Ticks,
    events: &mut Vec<AnnotatedMidiEvent>,
    pending: &mut Vec<Articulation>,
) -> Result<(), AbcBridgeError> {
    if let Some(decoration) = find_child_of_kind(schema, construct.id.as_ref(), "decoration") {
        let value = vertex_literal(schema, decoration.id.as_ref()).unwrap_or_default();
        match value.as_str() {
            "!accent!" | ">" => pending.push(Articulation::Accent),
            other => {
                return Err(AbcBridgeError::UnsupportedConstruct(format!(
                    "decoration {other}"
                )));
            }
        }
    }
    let note = find_child_of_kind(schema, construct.id.as_ref(), "note")
        .ok_or_else(|| AbcBridgeError::UnsupportedConstruct("empty note construct".into()))?;
    let rhythm = find_child_of_kind(schema, note.id.as_ref(), "rhythm");
    let duration = rhythm
        .map(|rhythm| duration_from_rhythm(schema, rhythm, unit))
        .transpose()?
        .unwrap_or(unit);
    let tied = schema
        .constraints
        .get(&construct.id)
        .into_iter()
        .flatten()
        .any(|constraint| {
            (constraint.sort.as_ref() == "chose-alt-fingerprint"
                || constraint.sort.as_ref().starts_with("interstitial-"))
                && constraint.value.trim() == "-"
        });
    if tied {
        pending.push(Articulation::Tie);
    }
    if let Some(pitch) = note_pitch(schema, note.id.as_ref())? {
        let midi = MidiEvent::new(*cursor, duration, pitch, 100, 0)
            .map_err(|error| AbcBridgeError::InvalidMidi(error.to_string()))?;
        events.push(AnnotatedMidiEvent::new(
            midi,
            EventDecoration::from_articulations(std::mem::take(pending)),
            None,
        ));
    } else if !pending.is_empty() {
        return Err(AbcBridgeError::UnsupportedConstruct(
            "decoration on rest".into(),
        ));
    }
    *cursor += duration;
    Ok(())
}

fn duration_from_rhythm(
    schema: &Schema,
    rhythm: &Vertex,
    unit: Ticks,
) -> Result<Ticks, AbcBridgeError> {
    let value = vertex_literal(schema, rhythm.id.as_ref()).unwrap_or_default();
    let (numerator, denominator) = if value.chars().all(|character| character.is_ascii_digit()) {
        (
            value.parse::<Ticks>().map_err(|_| {
                AbcBridgeError::UnsupportedConstruct(format!("invalid rhythm `{value}`"))
            })?,
            1,
        )
    } else if value.chars().all(|character| character == '/') {
        let shift = u32::try_from(value.len()).map_err(|_| {
            AbcBridgeError::UnsupportedConstruct(format!("invalid rhythm `{value}`"))
        })?;
        let denominator = 1_i64.checked_shl(shift).ok_or_else(|| {
            AbcBridgeError::UnsupportedConstruct(format!("rhythm `{value}` overflows"))
        })?;
        (1, denominator)
    } else if let Some((numerator, denominator)) = value.split_once('/') {
        let numerator = if numerator.is_empty() {
            1
        } else {
            numerator.parse::<Ticks>().map_err(|_| {
                AbcBridgeError::UnsupportedConstruct(format!("invalid rhythm `{value}`"))
            })?
        };
        let denominator = denominator.parse::<Ticks>().map_err(|_| {
            AbcBridgeError::UnsupportedConstruct(format!("invalid rhythm `{value}`"))
        })?;
        (numerator, denominator)
    } else {
        return Err(AbcBridgeError::UnsupportedConstruct(format!(
            "context-dependent rhythm `{value}`"
        )));
    };
    if numerator <= 0 || denominator <= 0 {
        return Err(AbcBridgeError::UnsupportedConstruct(format!(
            "non-positive rhythm `{value}`"
        )));
    }
    let scaled = unit.checked_mul(numerator).ok_or_else(|| {
        AbcBridgeError::UnsupportedConstruct(format!("rhythm `{value}` overflows ticks"))
    })?;
    if scaled % denominator != 0 {
        return Err(AbcBridgeError::UnsupportedConstruct(format!(
            "rhythm `{value}` is not integral at {unit} ticks per unit note"
        )));
    }
    let duration = scaled / denominator;
    if duration <= 0 {
        return Err(AbcBridgeError::UnsupportedConstruct(format!(
            "rhythm `{value}` has zero duration"
        )));
    }
    Ok(duration)
}

/// Translate a parsed ABC Schema into a `Pattern<MidiEvent>`.
///
/// One `MidiEvent` per `note` vertex, in source-byte order. Each note's
/// pitch is read from its `note_letter` child via [`note_letter_to_pitch`].
/// Durations are uniform quarter notes; events tile sequentially with
/// zero gap.
///
/// # Errors
///
/// Returns [`AbcBridgeError::NoSourceFile`] if the parsed Schema lacks a
/// `source_file` vertex (defensive: the grammar always emits one);
/// [`AbcBridgeError::UnknownNoteLetter`] if a `note_letter`'s literal
/// fails [`note_letter_to_pitch`]; [`AbcBridgeError::InvalidMidi`] for
/// out-of-range pitches.
pub fn abc_to_pattern(schema: &Schema) -> Result<Pattern<MidiEvent>, AbcBridgeError> {
    let _root = schema
        .vertices
        .values()
        .find(|v| {
            let k: &str = v.kind.as_ref();
            k == "source_file"
        })
        .ok_or(AbcBridgeError::NoSourceFile)?;

    let allowed = schema.vertices.keys().cloned().collect();
    abc_to_pattern_in_set(schema, &allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, Registry};

    fn parse_abc(src: &str) -> Schema {
        Registry::global()
            .parse(Language::Abc, src.as_bytes(), "x.abc")
            .unwrap()
    }

    #[test]
    fn uppercase_letters_land_in_c3_octave() {
        assert_eq!(note_letter_to_pitch("C"), Some(48));
        assert_eq!(note_letter_to_pitch("D"), Some(50));
        assert_eq!(note_letter_to_pitch("E"), Some(52));
        assert_eq!(note_letter_to_pitch("F"), Some(53));
        assert_eq!(note_letter_to_pitch("G"), Some(55));
        assert_eq!(note_letter_to_pitch("A"), Some(57));
        assert_eq!(note_letter_to_pitch("B"), Some(59));
    }

    #[test]
    fn lowercase_letters_land_in_c4_octave() {
        assert_eq!(note_letter_to_pitch("c"), Some(60));
        assert_eq!(note_letter_to_pitch("d"), Some(62));
        assert_eq!(note_letter_to_pitch("b"), Some(71));
    }

    #[test]
    fn non_pitch_letter_returns_none() {
        assert_eq!(note_letter_to_pitch("H"), None);
        assert_eq!(note_letter_to_pitch(""), None);
        assert_eq!(note_letter_to_pitch("z"), None);
    }

    #[test]
    fn full_c_scale_yields_eight_notes() {
        // X:1 T:T M:4/4 K:C CDEFGABc |: 8 notes ascending C3 to C4.
        let schema = parse_abc("X:1\nT:T\nM:4/4\nK:C\nCDEF GABc|\n");
        let pattern = abc_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 8);
        let pitches: Vec<u8> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(pitches, vec![48, 50, 52, 53, 55, 57, 59, 60]);
    }

    #[test]
    fn notes_use_the_abc_default_eighth_note_length() {
        let schema = parse_abc("X:1\nT:T\nK:C\nCDEF|\n");
        let pattern = abc_to_pattern(&schema).unwrap();
        let starts: Vec<i64> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(starts, vec![0, BAR / 8, BAR / 4, 3 * (BAR / 8)]);
        for e in pattern.events() {
            assert_eq!(e.duration_ticks(), BAR / 8);
        }
    }

    #[test]
    fn mixed_case_letters_emit_correctly() {
        // ABc | → 3 notes: A3 (57), B3 (59), c4 (60).
        let schema = parse_abc("X:1\nT:T\nK:C\nABc|\n");
        let pattern = abc_to_pattern(&schema).unwrap();
        let pitches: Vec<u8> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(pitches, vec![57, 59, 60]);
    }
}
