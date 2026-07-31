//! LilyPond to `Pattern<MidiEvent>` bridge.
//!
//! Walks the parsed LilyPond Schema's `expression_block` children in
//! source order. A *note* is a contiguous run of `symbol` (the pitch
//! name like `c`, `cis`, `des`), zero-or-more `punctuation` octave
//! modifiers (`'` raises an octave, `,` lowers), and an `unsigned_integer`
//! duration (`4` = quarter, `8` = eighth, `16` = sixteenth, `1` = whole).
//!
//! Pitch resolution follows the LilyPond convention:
//!
//! - Diatonic letters: `c=0, d=2, e=4, f=5, g=7, a=9, b=11` (semitones
//!   above middle C in the default octave).
//! - `is` suffix raises by one semitone (sharp): `cis = c♯`, `gis = g♯`.
//! - `es` suffix lowers by one semitone (flat): `des = d♭`, `ees = e♭`.
//! - Double accidentals: `isis` raises by two, `eses` lowers by two.
//! - Octave punctuation `'` adds 12; `,` subtracts 12.
//! - Standard LilyPond absolute octave: bare `c` is C3 (MIDI 48); `c'`
//!   is middle C (MIDI 60); `c''` is C5 (MIDI 72). Apostrophes raise by
//!   12 semitones each; commas lower by 12.
//!
//! LilyPond's `4` means a quarter note. With `BAR = PPQ * 4` (one bar
//! is four quarter notes at 4/4), `quarter = BAR / 4`. Therefore
//! `duration_n_to_ticks(n) = BAR / n`: `1` is whole, `2` is half, `4`
//! is quarter, and `8` is eighth.

use std::collections::HashSet;

use neume_core::articulation::{Articulation, EventDecoration, Side};
use neume_core::ticks::{BAR, Ticks};
use neume_core::{AnnotatedMidiEvent, MidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Constraint, Schema, Vertex};
use thiserror::Error;

/// Errors raised by the LilyPond bridge.
#[derive(Debug, Error)]
pub enum LilypondBridgeError {
    /// The parsed Schema has no `expression_block` root.
    #[error("lilypond schema has no expression_block")]
    NoExpressionBlock,
    /// A pitch symbol couldn't be parsed.
    #[error("lilypond: unknown pitch `{0}`")]
    UnknownPitch(String),
    /// MidiEvent construction failed.
    #[error("lilypond: invalid midi event: {0}")]
    InvalidMidi(String),
}

/// One LilyPond music block projected to annotated events plus its complete
/// notated extent, including leading, internal, and trailing rests.
#[derive(Clone, Debug, PartialEq)]
pub struct LilypondPatternProjection {
    /// Native notes and coincident chord tones.
    pub pattern: Pattern<AnnotatedMidiEvent>,
    /// Cursor position after consuming every note and rest in the block.
    pub duration_ticks: Ticks,
}

/// Parse a LilyPond pitch-letter symbol (`c`, `cis`, `des`, `eeses`, etc.)
/// into a signed semitone offset from middle C (so `c` → 0, `cis` → 1,
/// `des` → 1, `bes` → 10, `bis` → 12).
///
/// Returns `None` for non-pitch symbols (e.g. `\version`, identifiers
/// inside `\score`).
#[must_use]
pub fn parse_lilypond_pitch(sym: &str) -> Option<i32> {
    let bytes = sym.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let base = match bytes[0] {
        b'c' => 0,
        b'd' => 2,
        b'e' => 4,
        b'f' => 5,
        b'g' => 7,
        b'a' => 9,
        b'b' => 11,
        _ => return None,
    };
    // Accidentals: `is` raises, `es`/`s` (for `b` only: `bs` = b♭) lowers.
    let rest = &sym[1..];
    let mut accidental: i32 = 0;
    let mut cursor = rest;
    loop {
        if let Some(suffix) = cursor.strip_prefix("is") {
            accidental += 1;
            cursor = suffix;
        } else if let Some(suffix) = cursor.strip_prefix("es") {
            accidental -= 1;
            cursor = suffix;
        } else if cursor == "s" && (bytes[0] == b'a' || bytes[0] == b'e') {
            // `as` = a-flat; `es` would be parsed in the loop above so the
            // remaining single `s` here only matches if input had like `bes`
            // `bes` matches the `es` branch. `as` parses as
            // a-letter + `s` (flat shorthand for a). Same for `es` (which
            // we'd hit in branch above). So this branch only fires for a
            // *single* `s` after `a` or after the whole accidental chain.
            accidental -= 1;
            cursor = "";
        } else {
            break;
        }
    }
    if !cursor.is_empty() {
        return None;
    }
    Some(base + accidental)
}

/// Parse a LilyPond duration integer (`1` = whole, `2` = half, `4` =
/// quarter, `8` = eighth, etc.) to ticks. LilyPond ticks-per-whole-note
/// = BAR (since BAR is one bar of 4/4 = one whole note).
#[must_use]
pub fn duration_n_to_ticks(n: u32) -> Ticks {
    if n == 0 {
        return BAR;
    }
    BAR / Ticks::from(n)
}

/// Find the root vertex of a parsed LilyPond Schema (the `lilypond_program`).
fn find_root(schema: &Schema) -> Option<&Vertex> {
    schema.vertices.values().find(|v| {
        let k: &str = v.kind.as_ref();
        k == "lilypond_program"
    })
}

/// Find every `expression_block` vertex reachable from the root. There
/// can be multiple top-level expression blocks (multiple `\score { ... }`
/// or top-level `{ ... }` blocks); we return them in source order.
fn find_expression_blocks(schema: &Schema, root_id: &str) -> Vec<String> {
    let mut blocks: Vec<(String, i64)> = Vec::new();
    // Direct children of root via `child_of`.
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if kind != "child_of" || src != root_id {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        let Some(child) = schema.vertices.get(&Name::from(tgt)) else {
            continue;
        };
        let child_kind: &str = child.kind.as_ref();
        if child_kind == "expression_block" {
            let start = vertex_start_byte(schema, tgt).unwrap_or(i64::MAX);
            blocks.push((tgt.to_owned(), start));
        }
    }
    blocks.sort_by_key(|(_, b)| *b);
    blocks.into_iter().map(|(id, _)| id).collect()
}

fn vertex_start_byte(schema: &Schema, vertex_id: &str) -> Option<i64> {
    let cs = schema.constraints.get(&Name::from(vertex_id))?;
    constraint_value(cs, "start-byte")?.parse::<i64>().ok()
}

fn vertex_literal(schema: &Schema, vertex_id: &str) -> Option<String> {
    let cs = schema.constraints.get(&Name::from(vertex_id))?;
    constraint_value(cs, "literal-value").map(std::borrow::ToOwned::to_owned)
}

fn constraint_value<'a>(cs: &'a [Constraint], sort: &str) -> Option<&'a str> {
    cs.iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == sort
        })
        .map(|c| c.value.as_str())
}

/// Get the `child_of` children of `parent_id` as Vertex refs, sorted by
/// source byte start.
fn ordered_children<'a>(schema: &'a Schema, parent_id: &str) -> Vec<&'a Vertex> {
    let mut out: Vec<(&Vertex, i64)> = Vec::new();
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
        let start = vertex_start_byte(schema, tgt).unwrap_or(i64::MAX);
        out.push((v, start));
    }
    out.sort_by_key(|(_, b)| *b);
    out.into_iter().map(|(v, _)| v).collect()
}

/// Map a LilyPond articulation mark literal (the symbol AFTER the `-`
/// connector in `c'4-X`) to a neume [`Articulation`].
///
/// Returns `None` for unrecognised marks so the caller can preserve
/// them in a NotationHint complement.
#[must_use]
pub fn articulation_from_lilypond_mark(mark: &str) -> Option<Articulation> {
    match mark {
        ">" => Some(Articulation::Accent),
        "^" => Some(Articulation::Marcato),
        "." | "!" => Some(Articulation::Staccato), // `!` is staccatissimo: nearest fit
        "_" => Some(Articulation::Tenuto),
        _ => None,
    }
}

/// Map a LilyPond `escaped_word` literal (`\trill`, `\turn`, ...) to a
/// neume [`Articulation`]. Returns `None` for unrecognised commands so
/// the caller can preserve them in a NotationHint complement.
///
/// Excludes `\grace` because grace notes have a different structural
/// shape (the next note in source position carries a grace prefix
/// referring to a separate pitch); see `consume_grace_prefix` for
/// that handling.
#[must_use]
pub fn articulation_from_lilypond_escaped(word: &str) -> Option<Articulation> {
    match word {
        "\\trill" => Some(Articulation::Trill),
        "\\turn" => Some(Articulation::Turn),
        "\\mordent" => Some(Articulation::Mordent),
        "\\fermata" => Some(Articulation::Fermata),
        "\\glissando" => Some(Articulation::Glissando),
        _ => None,
    }
}

/// Consume a run of articulation tokens starting at index `start`
/// in `children`. Returns `(next_index, articulations)`.
///
/// Recognises:
///   * `-X` (dash-X) where X ∈ {>, ^, ., _, !}: `punctuation` pairs
///   * `~` (tie marker: bare punctuation after the duration)
///   * `(` and `)` (slur start / slur end: bare punctuation)
///   * `\trill`, `\turn`, `\mordent`, `\fermata`: `escaped_word`
///     vertices following the note's duration. `\grace` is *not*
///     consumed here; see [`consume_grace_prefix`] for its handling.
fn consume_articulation_run(
    children: &[&Vertex],
    start: usize,
    schema: &Schema,
) -> (usize, Vec<Articulation>) {
    let mut arts: Vec<Articulation> = Vec::new();
    let mut j = start;
    while j < children.len() {
        let v = children[j];
        let kind: &str = v.kind.as_ref();
        match kind {
            "punctuation" => {
                let lit = vertex_literal(schema, v.id.as_ref()).unwrap_or_default();
                match lit.as_str() {
                    "~" => {
                        arts.push(Articulation::Tie);
                        j += 1;
                    }
                    "(" => {
                        arts.push(Articulation::Slur(Side::Start));
                        j += 1;
                    }
                    ")" => {
                        arts.push(Articulation::Slur(Side::End));
                        j += 1;
                    }
                    "-" => {
                        if j + 1 < children.len() {
                            let nxt = children[j + 1];
                            let nxt_kind: &str = nxt.kind.as_ref();
                            if nxt_kind == "punctuation" {
                                let mark =
                                    vertex_literal(schema, nxt.id.as_ref()).unwrap_or_default();
                                if let Some(a) = articulation_from_lilypond_mark(&mark) {
                                    arts.push(a);
                                    j += 2;
                                    continue;
                                }
                            }
                        }
                        break;
                    }
                    _ => break,
                }
            }
            "escaped_word" => {
                let lit = vertex_literal(schema, v.id.as_ref()).unwrap_or_default();
                if let Some(a) = articulation_from_lilypond_escaped(&lit) {
                    arts.push(a);
                    j += 1;
                    continue;
                }
                break;
            }
            _ => break,
        }
    }
    (j, arts)
}

/// Consume a `\grace` prefix preceding a note. Returns
/// `Some((next_index, grace_pitch))` if `children[start]` is an
/// `escaped_word` with literal `"\\grace"` and the following vertex
/// sequence parses as a note's symbol (whose pitch we extract);
/// `None` if no grace prefix is present.
///
/// The grace's *duration* token is consumed too so the host-note walk
/// resumes after it. Reuses the same pitch / accidental / octave
/// state machine as the main walk: a `\grace` followed by `c'8` then
/// the host note `d'4` extracts grace_pitch = 60 (middle C).
fn consume_grace_prefix(
    children: &[&Vertex],
    start: usize,
    schema: &Schema,
) -> Option<(usize, u8)> {
    if start >= children.len() {
        return None;
    }
    let v = children[start];
    let kind: &str = v.kind.as_ref();
    if kind != "escaped_word" {
        return None;
    }
    let lit = vertex_literal(schema, v.id.as_ref()).unwrap_or_default();
    if lit != "\\grace" {
        return None;
    }
    // Look ahead: must be a symbol (the grace pitch letter).
    let mut j = start + 1;
    if j >= children.len() {
        return None;
    }
    let sym = children[j];
    let sym_kind: &str = sym.kind.as_ref();
    if sym_kind != "symbol" {
        return None;
    }
    let sym_lit = vertex_literal(schema, sym.id.as_ref())?;
    let semi = parse_lilypond_pitch(&sym_lit)?;
    j += 1;

    // Consume the grace note's octave punctuation + optional duration.
    let mut octave_shift: i32 = 0;
    while j < children.len() {
        let nxt = children[j];
        let nxt_kind: &str = nxt.kind.as_ref();
        if nxt_kind == "punctuation" {
            let pl = vertex_literal(schema, nxt.id.as_ref()).unwrap_or_default();
            match pl.as_str() {
                "'" => {
                    octave_shift += 12;
                    j += 1;
                    continue;
                }
                "," => {
                    octave_shift -= 12;
                    j += 1;
                    continue;
                }
                _ => break,
            }
        }
        if nxt_kind == "unsigned_integer" {
            j += 1;
            break;
        }
        break;
    }
    let pitch_i32 = 48 + semi + octave_shift;
    if !(0..=127).contains(&pitch_i32) {
        return None;
    }
    Some((j, pitch_i32 as u8))
}

/// Translate a parsed LilyPond Schema into a `Pattern<AnnotatedMidiEvent>`,
/// preserving every recognised articulation as an [`Articulation`]
/// entry in the event's [`EventDecoration`].
///
/// Walks the same expression_block children as
/// [`lilypond_to_pattern`] but, after each note's duration, consumes
/// the run of trailing `-X` / `~` / `(` / `)` punctuation pairs and
/// attaches them to the note's decoration. Unrecognised marks are
/// silently skipped.
///
/// # Errors
///
/// Same as [`lilypond_to_pattern`].
pub fn lilypond_to_annotated_pattern(
    schema: &Schema,
) -> Result<Pattern<AnnotatedMidiEvent>, LilypondBridgeError> {
    let root = find_root(schema).ok_or(LilypondBridgeError::NoExpressionBlock)?;
    let root_id: &str = root.id.as_ref();
    let blocks = find_expression_blocks(schema, root_id);
    if blocks.is_empty() {
        return Err(LilypondBridgeError::NoExpressionBlock);
    }

    let mut pattern = Pattern::empty("lilypond");
    let mut cursor = 0;
    for block_id in &blocks {
        let projection = lilypond_block_to_annotated_pattern(schema, block_id)?;
        pattern = pattern.merge(&projection.pattern.shift(cursor));
        cursor += projection.duration_ticks;
    }
    Ok(pattern)
}

/// Project one named LilyPond `expression_block` without conflating it with
/// sibling voices. Chords become coincident events and rests advance the
/// returned extent without fabricating MIDI notes.
pub fn lilypond_block_to_annotated_pattern(
    schema: &Schema,
    block_id: &str,
) -> Result<LilypondPatternProjection, LilypondBridgeError> {
    let children = ordered_children(schema, block_id);
    let mut events = Vec::new();
    let mut cursor_tick = 0;
    let mut last_duration_ticks = BAR / 4;
    let mut pending_grace = None;
    let mut i = 0;

    while i < children.len() {
        if let Some((after_grace, grace_pitch)) = consume_grace_prefix(&children, i, schema) {
            pending_grace = Some(grace_pitch);
            i = after_grace;
            continue;
        }

        let vertex = children[i];
        match vertex.kind.as_ref() {
            "chord" => {
                let (j, duration_ticks) =
                    consume_duration(&children, i + 1, last_duration_ticks, schema);
                let (after_articulations, articulations) =
                    consume_articulation_run(&children, j, schema);
                let pitches = pitches_in_chord(schema, vertex.id.as_ref())?;
                let decoration = EventDecoration::from_articulations(articulations);
                for pitch in pitches {
                    let midi = MidiEvent::new(cursor_tick, duration_ticks, pitch, 100, 0)
                        .map_err(|error| LilypondBridgeError::InvalidMidi(error.to_string()))?;
                    events.push(AnnotatedMidiEvent::new(midi, decoration.clone(), None));
                }
                cursor_tick += duration_ticks;
                last_duration_ticks = duration_ticks;
                i = after_articulations;
            }
            "symbol" => {
                let Some(symbol) = vertex_literal(schema, vertex.id.as_ref()) else {
                    i += 1;
                    continue;
                };
                let mut octave_shift = 0;
                let mut j = i + 1;
                while j < children.len() {
                    match children[j].kind.as_ref() {
                        "punctuation" => {
                            let punctuation =
                                vertex_literal(schema, children[j].id.as_ref()).unwrap_or_default();
                            match punctuation.as_str() {
                                "'" => octave_shift += 12,
                                "," => octave_shift -= 12,
                                _ => break,
                            }
                            j += 1;
                        }
                        _ => break,
                    }
                }
                let (after_duration, duration_ticks) =
                    consume_duration(&children, j, last_duration_ticks, schema);
                j = after_duration;
                if symbol == "r" {
                    cursor_tick += duration_ticks;
                    last_duration_ticks = duration_ticks;
                    i = j;
                    continue;
                }
                let Some(semitone_offset) = parse_lilypond_pitch(&symbol) else {
                    return Err(LilypondBridgeError::UnknownPitch(symbol));
                };
                let (after_articulations, mut articulations) =
                    consume_articulation_run(&children, j, schema);
                if let Some(grace_pitch) = pending_grace.take() {
                    articulations.insert(0, Articulation::Grace(grace_pitch));
                }
                let pitch = checked_lilypond_pitch(&symbol, semitone_offset, octave_shift)?;
                let midi = MidiEvent::new(cursor_tick, duration_ticks, pitch, 100, 0)
                    .map_err(|error| LilypondBridgeError::InvalidMidi(error.to_string()))?;
                events.push(AnnotatedMidiEvent::new(
                    midi,
                    EventDecoration::from_articulations(articulations),
                    None,
                ));
                cursor_tick += duration_ticks;
                last_duration_ticks = duration_ticks;
                i = after_articulations;
            }
            kind => {
                return Err(LilypondBridgeError::UnknownPitch(format!(
                    "unsupported block vertex `{kind}`"
                )));
            }
        }
    }

    Ok(LilypondPatternProjection {
        pattern: Pattern::from_events(events, "lilypond"),
        duration_ticks: cursor_tick,
    })
}

fn consume_duration(
    children: &[&Vertex],
    start: usize,
    inherited: Ticks,
    schema: &Schema,
) -> (usize, Ticks) {
    let mut index = start;
    let mut duration = inherited;
    if let Some(vertex) = children.get(index)
        && vertex.kind.as_ref() == "unsigned_integer"
    {
        let value = vertex_literal(schema, vertex.id.as_ref()).unwrap_or_default();
        if let Ok(denominator) = value.parse::<u32>() {
            duration = duration_n_to_ticks(denominator);
        }
        index += 1;
        let mut add = duration / 2;
        while let Some(dot) = children.get(index)
            && dot.kind.as_ref() == "punctuation"
            && vertex_literal(schema, dot.id.as_ref()).as_deref() == Some(".")
        {
            duration += add;
            add /= 2;
            index += 1;
        }
    }
    (index, duration)
}

fn checked_lilypond_pitch(
    symbol: &str,
    semitone_offset: i32,
    octave_shift: i32,
) -> Result<u8, LilypondBridgeError> {
    let pitch = 48 + semitone_offset + octave_shift;
    if !(0..=127).contains(&pitch) {
        return Err(LilypondBridgeError::InvalidMidi(format!(
            "pitch {pitch} out of MIDI range for symbol `{symbol}`"
        )));
    }
    Ok(pitch as u8)
}

fn pitches_in_chord(schema: &Schema, chord_id: &str) -> Result<Vec<u8>, LilypondBridgeError> {
    let children = ordered_children(schema, chord_id);
    let mut pitches = Vec::new();
    let mut i = 0;
    while i < children.len() {
        if children[i].kind.as_ref() != "symbol" {
            i += 1;
            continue;
        }
        let symbol = vertex_literal(schema, children[i].id.as_ref()).unwrap_or_default();
        let semitone_offset = parse_lilypond_pitch(&symbol)
            .ok_or_else(|| LilypondBridgeError::UnknownPitch(symbol.clone()))?;
        let mut octave_shift = 0;
        i += 1;
        while i < children.len() && children[i].kind.as_ref() == "punctuation" {
            match vertex_literal(schema, children[i].id.as_ref())
                .unwrap_or_default()
                .as_str()
            {
                "'" => octave_shift += 12,
                "," => octave_shift -= 12,
                _ => break,
            }
            i += 1;
        }
        pitches.push(checked_lilypond_pitch(
            &symbol,
            semitone_offset,
            octave_shift,
        )?);
    }
    if pitches.is_empty() {
        return Err(LilypondBridgeError::UnknownPitch("empty chord".into()));
    }
    Ok(pitches)
}

/// Translate a parsed LilyPond Schema into a `Pattern<MidiEvent>`.
///
/// Walks every `expression_block`'s children in source order and emits
/// one `MidiEvent` per pitch-symbol + duration pair. Octave punctuation
/// is consumed greedily between the pitch symbol and the duration.
///
/// Non-pitch symbols (e.g. `\version`, `\score`, identifier strings) are
/// skipped; only `a`/`b`/`c`/`d`/`e`/`f`/`g` (with optional accidental
/// suffixes) qualify as pitches.
///
/// # Errors
///
/// Returns [`LilypondBridgeError::NoExpressionBlock`] if the parsed
/// Schema has no `expression_block` vertex; [`LilypondBridgeError::UnknownPitch`]
/// for malformed pitch symbols (currently impossible since we only enter
/// the pitch path when `parse_lilypond_pitch` returns `Some`);
/// [`LilypondBridgeError::InvalidMidi`] for out-of-range MIDI fields.
pub fn lilypond_to_pattern(schema: &Schema) -> Result<Pattern<MidiEvent>, LilypondBridgeError> {
    let root = find_root(schema).ok_or(LilypondBridgeError::NoExpressionBlock)?;
    let root_id: &str = root.id.as_ref();

    let blocks = find_expression_blocks(schema, root_id);
    if blocks.is_empty() {
        return Err(LilypondBridgeError::NoExpressionBlock);
    }

    let mut events: Vec<MidiEvent> = Vec::new();
    let mut cursor_tick: Ticks = 0;
    let mut last_duration_ticks: Ticks = BAR / 4; // default to quarter

    for block_id in &blocks {
        let children = ordered_children(schema, block_id);
        let mut i = 0;
        while i < children.len() {
            let v = children[i];
            let kind: &str = v.kind.as_ref();
            if kind != "symbol" {
                i += 1;
                continue;
            }
            // Read the symbol's literal-value.
            let Some(sym) = vertex_literal(schema, v.id.as_ref()) else {
                i += 1;
                continue;
            };
            // Rest symbol `r`: advance the cursor by the next duration
            // (or `last_duration_ticks` if none follows) without
            // emitting an event.
            if sym == "r" {
                let mut duration_ticks: Ticks = last_duration_ticks;
                let mut j = i + 1;
                while j < children.len() {
                    let nxt = children[j];
                    let nxt_kind: &str = nxt.kind.as_ref();
                    if nxt_kind == "unsigned_integer" {
                        let lit = vertex_literal(schema, nxt.id.as_ref()).unwrap_or_default();
                        if let Ok(n) = lit.parse::<u32>() {
                            duration_ticks = duration_n_to_ticks(n);
                        }
                        j += 1;
                        break;
                    }
                    if nxt_kind == "punctuation" {
                        j += 1;
                        continue;
                    }
                    break;
                }
                cursor_tick += duration_ticks;
                last_duration_ticks = duration_ticks;
                i = j;
                continue;
            }
            // Is this a pitch letter?
            let Some(semitone_offset) = parse_lilypond_pitch(&sym) else {
                i += 1;
                continue;
            };

            // Walk forward consuming octave punctuation and an optional
            // duration integer.
            let mut octave_shift: i32 = 0;
            let mut duration_ticks: Ticks = last_duration_ticks;
            let mut j = i + 1;
            while j < children.len() {
                let nxt = children[j];
                let nxt_kind: &str = nxt.kind.as_ref();
                if nxt_kind == "punctuation" {
                    let lit = vertex_literal(schema, nxt.id.as_ref()).unwrap_or_default();
                    match lit.as_str() {
                        "'" => {
                            octave_shift += 12;
                            j += 1;
                            continue;
                        }
                        "," => {
                            octave_shift -= 12;
                            j += 1;
                            continue;
                        }
                        _ => break, // foreign punctuation; halt the run
                    }
                }
                if nxt_kind == "unsigned_integer" {
                    let lit = vertex_literal(schema, nxt.id.as_ref()).unwrap_or_default();
                    if let Ok(n) = lit.parse::<u32>() {
                        duration_ticks = duration_n_to_ticks(n);
                    }
                    j += 1;
                    break;
                }
                break;
            }

            // LilyPond articulation suffix: `-X` where X ∈ {>,.,_,^,!,~,(,)}.
            // We consume any trailing run of `-X` punctuation pairs and discard
            // them at the plain-pattern level (the AnnotatedMidiEvent variant
            // preserves them). Slur-open `(` and slur-close `)` are bare
            // punctuation, not prefixed by `-`.
            j = consume_articulation_run(&children, j, schema).0;

            // Construct MidiEvent. LilyPond absolute octave: bare `c`
            // is C3 = MIDI 48; each apostrophe adds 12, each comma
            // subtracts 12. So `c'` = 60 (middle C), `c''` = 72.
            let pitch_i32 = 48 + semitone_offset + octave_shift;
            if !(0..=127).contains(&pitch_i32) {
                return Err(LilypondBridgeError::InvalidMidi(format!(
                    "pitch {pitch_i32} out of MIDI range for symbol `{sym}`"
                )));
            }
            let ev = MidiEvent::new(cursor_tick, duration_ticks, pitch_i32 as u8, 100, 0)
                .map_err(|e| LilypondBridgeError::InvalidMidi(format!("{e}")))?;
            events.push(ev);
            cursor_tick += duration_ticks;
            last_duration_ticks = duration_ticks;

            i = j;
        }
    }

    let _ = HashSet::<i32>::new(); // silence dead-imports lint on HashSet if unused
    Ok(Pattern::from_events(events, "lilypond"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, Registry};

    fn parse_ly(src: &str) -> Schema {
        Registry::global()
            .parse(Language::Lilypond, src.as_bytes(), "x.ly")
            .unwrap()
    }

    #[test]
    fn pitch_letters_map_to_correct_semitones() {
        // Without accidentals: c=0, d=2, e=4, f=5, g=7, a=9, b=11.
        for (sym, expected) in [
            ("c", 0),
            ("d", 2),
            ("e", 4),
            ("f", 5),
            ("g", 7),
            ("a", 9),
            ("b", 11),
        ] {
            assert_eq!(parse_lilypond_pitch(sym), Some(expected), "symbol {sym}");
        }
    }

    #[test]
    fn sharp_and_flat_accidentals_adjust_by_one_semitone() {
        // is = sharp; es = flat.
        assert_eq!(parse_lilypond_pitch("cis"), Some(1)); // c♯
        assert_eq!(parse_lilypond_pitch("des"), Some(1)); // d♭ = c♯
        assert_eq!(parse_lilypond_pitch("gis"), Some(8)); // g♯
        assert_eq!(parse_lilypond_pitch("bes"), Some(10)); // b♭
    }

    #[test]
    fn double_accidentals_adjust_by_two_semitones() {
        // LilyPond's double accidentals are letter + suffix repeated twice.
        // c-double-sharp = "cisis" (c + is + is): 0 + 2 = 2 (= d).
        // c-double-flat = "ceses" (c + es + es): 0 - 2 = -2 (b♭ below c).
        // e-double-flat = "eeses" (e + es + es): 4 - 2 = 2 (= d).
        // d-double-sharp = "disis": 2 + 2 = 4 (= e).
        assert_eq!(parse_lilypond_pitch("cisis"), Some(2));
        assert_eq!(parse_lilypond_pitch("ceses"), Some(-2));
        assert_eq!(parse_lilypond_pitch("eeses"), Some(2));
        assert_eq!(parse_lilypond_pitch("disis"), Some(4));
    }

    #[test]
    fn non_pitch_symbols_return_none() {
        assert_eq!(parse_lilypond_pitch("score"), None);
        assert_eq!(parse_lilypond_pitch("version"), None);
        assert_eq!(parse_lilypond_pitch(""), None);
    }

    #[test]
    fn duration_n_to_ticks_inverts_lilypond_convention() {
        assert_eq!(duration_n_to_ticks(1), BAR); // whole
        assert_eq!(duration_n_to_ticks(2), BAR / 2); // half
        assert_eq!(duration_n_to_ticks(4), BAR / 4); // quarter
        assert_eq!(duration_n_to_ticks(8), BAR / 8); // eighth
        assert_eq!(duration_n_to_ticks(16), BAR / 16); // sixteenth
    }

    #[test]
    fn simple_four_note_scale_extracts_four_events() {
        let schema = parse_ly("{ c'4 d'4 e'4 f'4 }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 4);
        let pitches: Vec<u8> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        // LilyPond absolute: bare c is C3 (48); c' adds 12 → middle C = 60,
        // d' = 62, e' = 64, f' = 65.
        assert_eq!(pitches, vec![60, 62, 64, 65]);
    }

    #[test]
    fn quarter_notes_advance_cursor_by_quarter_bar() {
        let schema = parse_ly("{ c'4 d'4 e'4 f'4 }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        let starts: Vec<i64> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        assert_eq!(starts, vec![0, BAR / 4, 2 * (BAR / 4), 3 * (BAR / 4)]);
        for e in pattern.events() {
            assert_eq!(e.duration_ticks(), BAR / 4);
        }
    }

    #[test]
    fn mixed_durations_advance_correctly() {
        // c'2 (half note at middle C = 60) followed by d'4 (62, quarter) and e'8 (64, eighth).
        let schema = parse_ly("{ c'2 d'4 e'8 }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        let starts: Vec<i64> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::start_tick)
            .collect();
        let durs: Vec<i64> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::duration_ticks)
            .collect();
        assert_eq!(starts, vec![0, BAR / 2, BAR / 2 + BAR / 4]);
        assert_eq!(durs, vec![BAR / 2, BAR / 4, BAR / 8]);
    }

    #[test]
    fn accidental_pitches_construct_correctly() {
        // cis'4 = C♯4 above middle C = 61; bes'4 = B♭4 = 70.
        let schema = parse_ly("{ cis'4 bes'4 }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        let pitches: Vec<u8> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(pitches, vec![61, 70]);
    }

    #[test]
    fn octave_comma_drops_an_octave() {
        // Bare c is C3 (48); c, drops by 12 → C2 = MIDI 36.
        let schema = parse_ly("{ c,4 }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        assert_eq!(pattern.events()[0].pitch(), 36);
    }

    #[test]
    fn implicit_duration_carries_forward() {
        // c'4 d' e': only first has explicit duration; subsequent inherit.
        let schema = parse_ly("{ c'4 d' e' }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 3);
        for e in pattern.events() {
            assert_eq!(e.duration_ticks(), BAR / 4);
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Annotated bridge: articulations round-trip through the lens.
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn articulation_mark_table_covers_canonical_set() {
        use neume_core::Articulation;
        assert_eq!(
            articulation_from_lilypond_mark(">"),
            Some(Articulation::Accent)
        );
        assert_eq!(
            articulation_from_lilypond_mark("^"),
            Some(Articulation::Marcato)
        );
        assert_eq!(
            articulation_from_lilypond_mark("."),
            Some(Articulation::Staccato)
        );
        assert_eq!(
            articulation_from_lilypond_mark("_"),
            Some(Articulation::Tenuto)
        );
        assert!(articulation_from_lilypond_mark("?").is_none());
    }

    #[test]
    fn annotated_bridge_recovers_pitches_when_no_articulations() {
        let schema = parse_ly("{ c'4 d'4 e'4 f'4 }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 4);
        let pitches: Vec<u8> = pattern.events().iter().map(|e| e.event.pitch()).collect();
        assert_eq!(pitches, vec![60, 62, 64, 65]);
        for e in pattern.events() {
            assert!(e.decoration.is_empty(), "expected empty decoration");
        }
    }

    #[test]
    fn annotated_bridge_attaches_articulations_to_notes() {
        use neume_core::Articulation;
        // c'4-> = c quarter with accent; d'4-. = d quarter with staccato;
        // e'4-_ = e quarter with tenuto.
        let schema = parse_ly("{ c'4-> d'4-. e'4-_ }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 3);

        let arts: Vec<Vec<Articulation>> = pattern
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();

        assert_eq!(arts[0], vec![Articulation::Accent]);
        assert_eq!(arts[1], vec![Articulation::Staccato]);
        assert_eq!(arts[2], vec![Articulation::Tenuto]);
    }

    #[test]
    fn annotated_bridge_handles_slurs_and_ties() {
        use neume_core::{Articulation, Side};
        // c'4( d'4) e'4~ f'4: slur over c-d, tie on e to next note.
        let schema = parse_ly("{ c'4( d'4) e'4~ f'4 }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 4);

        let arts: Vec<Vec<Articulation>> = pattern
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Slur(Side::Start)]);
        assert_eq!(arts[1], vec![Articulation::Slur(Side::End)]);
        assert_eq!(arts[2], vec![Articulation::Tie]);
        assert!(arts[3].is_empty());
    }

    #[test]
    fn plain_bridge_ignores_articulations_but_preserves_pitches() {
        // c'4-> d'4-.: the plain bridge drops articulations; pitches still recovered.
        let schema = parse_ly("{ c'4-> d'4-. }");
        let pattern = lilypond_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 2);
        let pitches: Vec<u8> = pattern
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(pitches, vec![60, 62]);
    }

    #[test]
    fn escaped_word_articulation_table_covers_all_supported() {
        use neume_core::Articulation;
        assert_eq!(
            articulation_from_lilypond_escaped("\\trill"),
            Some(Articulation::Trill)
        );
        assert_eq!(
            articulation_from_lilypond_escaped("\\turn"),
            Some(Articulation::Turn)
        );
        assert_eq!(
            articulation_from_lilypond_escaped("\\mordent"),
            Some(Articulation::Mordent)
        );
        assert_eq!(
            articulation_from_lilypond_escaped("\\fermata"),
            Some(Articulation::Fermata)
        );
        // Unsupported escaped words are not mapped to articulations.
        assert!(articulation_from_lilypond_escaped("\\fortissimo").is_none());
    }

    #[test]
    fn annotated_bridge_attaches_trill_turn_mordent_fermata() {
        use neume_core::Articulation;
        let schema = parse_ly("{ c'4\\trill d'4\\turn e'4\\mordent f'4\\fermata }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 4);
        let arts: Vec<Vec<Articulation>> = pattern
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Trill]);
        assert_eq!(arts[1], vec![Articulation::Turn]);
        assert_eq!(arts[2], vec![Articulation::Mordent]);
        assert_eq!(arts[3], vec![Articulation::Fermata]);
    }

    #[test]
    fn annotated_bridge_attaches_grace_prefix_to_host_note() {
        use neume_core::Articulation;
        // \grace c'8 d'4: the d'4 is the host; the grace is c' (= MIDI 60).
        let schema = parse_ly("{ \\grace c'8 d'4 }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        // One host note in the output (the grace is a decoration).
        assert_eq!(pattern.len(), 1);
        let arts: Vec<Articulation> = pattern.events()[0].decoration.articulations().to_vec();
        assert_eq!(arts, vec![Articulation::Grace(60)]);
        // Host pitch is d' = 62.
        assert_eq!(pattern.events()[0].event.pitch(), 62);
    }

    #[test]
    fn annotated_bridge_attaches_glissando_to_host_note() {
        use neume_core::Articulation;
        // c'4\glissando d'4: c' carries a Glissando articulation;
        // the d' is the glide target (handled by the renderer or a
        // post-pass that populates `bends`).
        let schema = parse_ly("{ c'4\\glissando d'4 }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 2);
        let arts: Vec<Vec<Articulation>> = pattern
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Glissando]);
        assert!(
            arts[1].is_empty(),
            "second note should have no articulation"
        );
    }

    #[test]
    fn glissando_recognised_by_escaped_word_table() {
        use neume_core::Articulation;
        assert_eq!(
            articulation_from_lilypond_escaped("\\glissando"),
            Some(Articulation::Glissando)
        );
    }

    #[test]
    fn grace_combines_with_trailing_articulation() {
        use neume_core::Articulation;
        // \grace c'8 d'4\trill: host d' carries Grace(60) and Trill.
        let schema = parse_ly("{ \\grace c'8 d'4\\trill }");
        let pattern = lilypond_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 1);
        let arts: Vec<Articulation> = pattern.events()[0].decoration.articulations().to_vec();
        assert_eq!(
            arts,
            vec![Articulation::Grace(60), Articulation::Trill],
            "grace prefix must precede trailing trill"
        );
    }
}
