//! Emit MIDI patterns as an ordered LilyPond expression block.
//!
//! Build the grammar's structural vertices with the original event order and
//! the exact byte spans of their tokens and separators. Panproto's source
//! emitter replays this layout. Inferring a layout for a flat expression block
//! can regroup repeated punctuation across notes, changing their pitch.

use neume_core::articulation::{Articulation, Side};
use neume_core::ticks::{BAR, Ticks};
use neume_core::{AnnotatedMidiEvent, MidiEvent, Pattern};
use panproto_schema::{Protocol, SchemaBuilder};
use thiserror::Error;

use crate::{Language, Registry};

/// Errors raised by the reverse Lilypond bridge.
#[derive(Debug, Error)]
pub enum LilypondEmitError {
    /// Schema construction failed.
    #[error("schema construction: {0}")]
    Schema(String),
    /// Source emission failed.
    #[error("emit: {0}")]
    Emit(String),
    /// A MIDI pitch could not be expressed as a Lilypond note.
    #[error("pitch {0} cannot be expressed as a Lilypond note")]
    UnsupportedPitch(u8),
}

/// Protocol descriptor for the Lilypond grammar.
fn lilypond_protocol() -> Protocol {
    Protocol {
        name: "lilypond".into(),
        schema_theory: "ThLilypond".into(),
        instance_theory: "ThLilypondInstance".into(),
        ..Protocol::default()
    }
}

/// MIDI pitch → `(letter, accidental_suffix, octave_punctuation)` triplet.
///
/// - `letter` is one of `c d e f g a b`.
/// - `accidental_suffix` is `"is"` (sharp), `"es"` (flat), or empty.
/// - `octave_punctuation` is `'` repeated for ups or `,` repeated for downs.
///
/// Middle C (MIDI 60) → `("c", "", "'")` because Lilypond's `c` without
/// punctuation is C3 (MIDI 48); `c'` is C4 (middle C, MIDI 60).
#[must_use]
pub fn midi_pitch_to_lilypond(pitch: u8) -> (char, &'static str, String) {
    let (letter, accidental): (char, &'static str) = match pitch % 12 {
        0 => ('c', ""),
        1 => ('c', "is"),
        2 => ('d', ""),
        3 => ('d', "is"),
        4 => ('e', ""),
        5 => ('f', ""),
        6 => ('f', "is"),
        7 => ('g', ""),
        8 => ('g', "is"),
        9 => ('a', ""),
        10 => ('a', "is"),
        11 => ('b', ""),
        _ => unreachable!(),
    };
    let octave_index = i32::from(pitch) / 12;
    let octave_delta: i32 = octave_index - 4;
    let octave_punct: String = match octave_delta.cmp(&0) {
        std::cmp::Ordering::Greater => "'".repeat(octave_delta as usize),
        std::cmp::Ordering::Less => ",".repeat((-octave_delta) as usize),
        std::cmp::Ordering::Equal => String::new(),
    };
    (letter, accidental, octave_punct)
}

/// Duration in ticks → Lilypond duration numeral. Returns the closest
/// power-of-two numeral in `{1, 2, 4, 8, 16, 32}` such that `BAR / n`
/// best approximates `duration_ticks`.
#[must_use]
pub fn ticks_to_lilypond_duration(duration_ticks: Ticks) -> u32 {
    if duration_ticks <= 0 {
        return 4;
    }
    let candidates: [u32; 6] = [1, 2, 4, 8, 16, 32];
    let mut best: u32 = 4;
    let mut best_distance: i64 = i64::MAX;
    for n in candidates {
        let n_ticks = BAR / i64::from(n);
        let d = (n_ticks - duration_ticks).abs();
        if d < best_distance {
            best_distance = d;
            best = n;
        }
    }
    best
}

/// Emit a sequential MIDI pattern as a LilyPond expression block.
///
/// Notes and rests use the nearest supported reciprocal durations. Use the
/// semantic score route for notation that retains separate voices.
///
/// # Errors
///
/// Returns [LilypondEmitError::Schema] or [LilypondEmitError::Emit] if
/// schema construction or replay fails, and [LilypondEmitError::UnsupportedPitch]
/// for MIDI pitches outside the 0 to 127 range.
pub fn pattern_to_lilypond(pattern: &Pattern<MidiEvent>) -> Result<Vec<u8>, LilypondEmitError> {
    emit_pattern(pattern.events().iter().map(|event| (event, &[][..])))
}

/// Decompose a positive tick gap into a greedy sum of Lilypond
/// power-of-two durations (the n's in `r<n>`: 1, 2, 4, 8, 16, 32).
///
/// For a gap that is itself a clean power-of-two slice of [`BAR`],
/// the result has length 1. Mixed gaps decompose largest-first.
fn decompose_to_lilypond_durations(gap_ticks: Ticks) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    let mut remaining = gap_ticks;
    for &n in &[1u32, 2, 4, 8, 16, 32] {
        let chunk = BAR / i64::from(n);
        while remaining >= chunk {
            out.push(n);
            remaining -= chunk;
        }
        if remaining == 0 {
            break;
        }
    }
    if out.is_empty() {
        out.push(ticks_to_lilypond_duration(gap_ticks));
    }
    out
}

/// The Lilypond grammar vertex kind a single emit token inhabits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LilypondTokenKind {
    /// A `symbol` vertex (pitch letter, possibly with accidental suffix).
    Symbol,
    /// A bare `punctuation` vertex (`-`, `>`, `.`, `_`, `^`, `~`, `(`, `)`, `'`, `,`).
    Punctuation,
    /// An `unsigned_integer` vertex (duration numerals, grace pitch durations).
    UnsignedInteger,
    /// An `escaped_word` vertex (`\trill`, `\turn`, `\mordent`, `\fermata`, `\grace`).
    EscapedWord,
}

/// One emission token: a vertex kind plus its literal value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LilypondToken {
    /// Grammar vertex kind this token wants to inhabit.
    pub kind: LilypondTokenKind,
    /// Literal value the vertex carries.
    pub literal: String,
}

impl LilypondToken {
    fn symbol(s: &str) -> Self {
        Self {
            kind: LilypondTokenKind::Symbol,
            literal: s.to_owned(),
        }
    }
    fn punct(s: &str) -> Self {
        Self {
            kind: LilypondTokenKind::Punctuation,
            literal: s.to_owned(),
        }
    }
    fn integer(s: &str) -> Self {
        Self {
            kind: LilypondTokenKind::UnsignedInteger,
            literal: s.to_owned(),
        }
    }
    fn escaped(s: &str) -> Self {
        Self {
            kind: LilypondTokenKind::EscapedWord,
            literal: s.to_owned(),
        }
    }
}

/// Encode an articulation as the tokens Lilypond uses for it.
///
/// Returns the trailing tokens that follow a note's duration. `None`
/// only for `Grace`, which is structurally a *prefix*, not a suffix.
/// See [`grace_prefix_tokens`].
///
/// Full encoding table:
///
/// * `Accent`            → `[punct("-"), punct(">")]`
/// * `Marcato`           → `[punct("-"), punct("^")]`
/// * `Staccato`          → `[punct("-"), punct(".")]`
/// * `Tenuto`            → `[punct("-"), punct("_")]`
/// * `Tie`               → `[punct("~")]`
/// * `Slur(Side::Start)` → `[punct("(")]`
/// * `Slur(Side::End)`   → `[punct(")")]`
/// * `Trill`             → `[escaped("\trill")]`
/// * `Turn`              → `[escaped("\turn")]`
/// * `Mordent`           → `[escaped("\mordent")]`
/// * `Fermata`           → `[escaped("\fermata")]`
/// * `Grace(_)`          → `None` (uses prefix encoding instead)
#[must_use]
pub fn articulation_to_lilypond_tokens(art: &Articulation) -> Option<Vec<LilypondToken>> {
    match art {
        Articulation::Accent => Some(vec![LilypondToken::punct("-"), LilypondToken::punct(">")]),
        Articulation::Marcato => Some(vec![LilypondToken::punct("-"), LilypondToken::punct("^")]),
        Articulation::Staccato => Some(vec![LilypondToken::punct("-"), LilypondToken::punct(".")]),
        Articulation::Tenuto => Some(vec![LilypondToken::punct("-"), LilypondToken::punct("_")]),
        Articulation::Tie => Some(vec![LilypondToken::punct("~")]),
        Articulation::Slur(Side::Start) => Some(vec![LilypondToken::punct("(")]),
        Articulation::Slur(Side::End) => Some(vec![LilypondToken::punct(")")]),
        Articulation::Trill => Some(vec![LilypondToken::escaped("\\trill")]),
        Articulation::Turn => Some(vec![LilypondToken::escaped("\\turn")]),
        Articulation::Mordent => Some(vec![LilypondToken::escaped("\\mordent")]),
        Articulation::Fermata => Some(vec![LilypondToken::escaped("\\fermata")]),
        Articulation::Glissando => Some(vec![LilypondToken::escaped("\\glissando")]),
        Articulation::Grace(_) | Articulation::Ornament(_) => None,
    }
}

/// Build the prefix tokens for a `\grace <pitch><dur>` decoration.
///
/// Lilypond's grace syntax is structurally
/// `\grace <grace_note> <host_note>`: the grace pitch lives in a
/// complete note (symbol + octave punctuation + duration) that
/// precedes the host. Returns the tokens for `\grace c'8` (or
/// `\grace cis'8`, `\grace c''8`, ...). The host note follows in
/// the same expression block.
///
/// Grace notes default to an eighth-note duration (`8` in Lilypond's
/// reciprocal notation); callers wanting a different grace duration
/// pre-render at a different ticks resolution.
#[must_use]
pub fn grace_prefix_tokens(grace_pitch: u8) -> Vec<LilypondToken> {
    let mut tokens = vec![LilypondToken::escaped("\\grace")];
    tokens.extend(pitch_tokens(grace_pitch, 8));
    tokens
}

fn pitch_tokens(pitch: u8, duration: u32) -> Vec<LilypondToken> {
    let (letter, accidental, octave) = midi_pitch_to_lilypond(pitch);
    let mut tokens = vec![LilypondToken::symbol(&format!("{letter}{accidental}"))];
    tokens.extend(
        octave
            .chars()
            .map(|mark| LilypondToken::punct(&mark.to_string())),
    );
    tokens.push(LilypondToken::integer(&duration.to_string()));
    tokens
}

/// Emit a sequential MIDI pattern with note articulations and grace notes.
///
/// # Errors
///
/// As [pattern_to_lilypond]. An articulation without a LilyPond encoding
/// returns [LilypondEmitError::Emit].
pub fn annotated_pattern_to_lilypond(
    pattern: &Pattern<AnnotatedMidiEvent>,
) -> Result<Vec<u8>, LilypondEmitError> {
    emit_pattern(
        pattern
            .events()
            .iter()
            .map(|event| (&event.event, event.decoration.articulations())),
    )
}

fn emit_pattern<'a>(
    events: impl IntoIterator<Item = (&'a MidiEvent, &'a [Articulation])>,
) -> Result<Vec<u8>, LilypondEmitError> {
    let mut groups = Vec::new();
    let mut cursor = 0;
    for (event, articulations) in events {
        if event.pitch() > 127 {
            return Err(LilypondEmitError::UnsupportedPitch(event.pitch()));
        }
        let gap = event.start_tick() - cursor;
        if gap > 0 {
            groups.extend(
                decompose_to_lilypond_durations(gap)
                    .into_iter()
                    .map(|rest| {
                        vec![
                            LilypondToken::symbol("r"),
                            LilypondToken::integer(&rest.to_string()),
                        ]
                    }),
            );
            cursor = event.start_tick();
        }

        let mut note = pitch_tokens(
            event.pitch(),
            ticks_to_lilypond_duration(event.duration_ticks()),
        );
        for art in articulations {
            if let Articulation::Grace(pitch) = art {
                if *pitch > 127 {
                    return Err(LilypondEmitError::UnsupportedPitch(*pitch));
                }
                groups.push(grace_prefix_tokens(*pitch));
            } else {
                note.extend(articulation_to_lilypond_tokens(art).ok_or_else(|| {
                    LilypondEmitError::Emit(format!(
                        "articulation {art:?} has no LilyPond encoding"
                    ))
                })?);
            }
        }
        groups.push(note);
        cursor += event.duration_ticks();
    }
    emit_expression_block(groups)
}

fn emit_expression_block(groups: Vec<Vec<LilypondToken>>) -> Result<Vec<u8>, LilypondEmitError> {
    let protocol = lilypond_protocol();
    let schema_error =
        |error: panproto_schema::SchemaError| LilypondEmitError::Schema(error.to_string());
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex("root", "lilypond_program", None)
        .map_err(schema_error)?
        .entry("root")
        .vertex("blk", "expression_block", None)
        .map_err(schema_error)?
        .edge("root", "blk", "child_of", None)
        .map_err(schema_error)?;

    let mut offset = 0;
    let mut index = 0;
    for tokens in groups {
        let mut layout = if index == 0 { "{\n  " } else { "\n  " };
        for token in tokens {
            if !layout.is_empty() {
                builder = add_layout(builder, index, offset, layout);
                offset += layout.len();
            }

            let kind = match token.kind {
                LilypondTokenKind::Symbol => "symbol",
                LilypondTokenKind::Punctuation => "punctuation",
                LilypondTokenKind::UnsignedInteger => "unsigned_integer",
                LilypondTokenKind::EscapedWord => "escaped_word",
            };
            let id = format!("tok_{index}");
            let end = offset + token.literal.len();
            builder = builder
                .vertex(&id, kind, None)
                .map_err(schema_error)?
                .edge("blk", &id, "child_of", None)
                .map_err(schema_error)?
                .constraint(&id, "literal-value", &token.literal)
                .constraint(&id, "start-byte", &offset.to_string())
                .constraint(&id, "end-byte", &end.to_string());
            offset = end;
            index += 1;
            // A command followed by its music argument needs a lexical
            // boundary. Suffix articulations belong against the note.
            layout = if token.literal == "\\grace" { " " } else { "" };
        }
    }

    let closing = if index == 0 { "{\n}\n" } else { "\n}\n" };
    let end = (offset + closing.len()).to_string();
    let schema = add_layout(builder, index, offset, closing)
        .constraint("root", "start-byte", "0")
        .constraint("root", "end-byte", &end)
        .constraint("blk", "start-byte", "0")
        .constraint("blk", "end-byte", &end)
        .build_decorated()
        .map_err(schema_error)?;
    Registry::global()
        .emit(Language::Lilypond, schema.as_schema())
        .map_err(|error| LilypondEmitError::Emit(error.to_string()))
}

fn add_layout(builder: SchemaBuilder, index: usize, offset: usize, text: &str) -> SchemaBuilder {
    let sort = format!("interstitial-{index}");
    builder
        .constraint("blk", &sort, text)
        .constraint("blk", &format!("{sort}-start-byte"), &offset.to_string())
        .constraint(
            "blk",
            &format!("{sort}-end-byte"),
            &(offset + text.len()).to_string(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_60_maps_to_c_with_one_apostrophe() {
        let (letter, accidental, octave) = midi_pitch_to_lilypond(60);
        assert_eq!(letter, 'c');
        assert_eq!(accidental, "");
        assert_eq!(octave, "'");
    }

    #[test]
    fn midi_61_maps_to_cis_with_one_apostrophe() {
        let (letter, accidental, octave) = midi_pitch_to_lilypond(61);
        assert_eq!(letter, 'c');
        assert_eq!(accidental, "is");
        assert_eq!(octave, "'");
    }

    #[test]
    fn midi_48_maps_to_c_with_no_punctuation() {
        let (letter, accidental, octave) = midi_pitch_to_lilypond(48);
        assert_eq!(letter, 'c');
        assert_eq!(accidental, "");
        assert_eq!(octave, "");
    }

    #[test]
    fn midi_36_maps_to_c_with_comma() {
        let (letter, accidental, octave) = midi_pitch_to_lilypond(36);
        assert_eq!(letter, 'c');
        assert_eq!(accidental, "");
        assert_eq!(octave, ",");
    }

    #[test]
    fn quarter_note_ticks_map_to_lilypond_4() {
        assert_eq!(ticks_to_lilypond_duration(BAR / 4), 4);
        assert_eq!(ticks_to_lilypond_duration(BAR / 8), 8);
        assert_eq!(ticks_to_lilypond_duration(BAR / 16), 16);
        assert_eq!(ticks_to_lilypond_duration(BAR / 2), 2);
        assert_eq!(ticks_to_lilypond_duration(BAR), 1);
    }

    #[test]
    fn single_event_emits_well_formed_lilypond() {
        let ev = MidiEvent::new(0, BAR / 4, 60, 100, 0).unwrap();
        let pattern: Pattern<MidiEvent> = Pattern::from_events([ev], "test");
        let bytes = pattern_to_lilypond(&pattern).unwrap();
        let out = String::from_utf8_lossy(&bytes);
        assert!(out.contains('{'), "output: {out:?}");
        assert!(out.contains('}'));
        assert!(out.contains('c'));
        assert!(out.contains('\''));
        assert!(out.contains('4'));
    }

    #[test]
    fn four_note_scale_emits_distinct_pitches() {
        let events: Vec<MidiEvent> = [60, 62, 64, 65]
            .iter()
            .enumerate()
            .map(|(i, p)| MidiEvent::new(i as i64 * (BAR / 4), BAR / 4, *p, 100, 0).unwrap())
            .collect();
        let pattern: Pattern<MidiEvent> = Pattern::from_events(events, "scale");
        let bytes = pattern_to_lilypond(&pattern).unwrap();
        let out = String::from_utf8_lossy(&bytes);
        for letter in &['c', 'd', 'e', 'f'] {
            assert!(out.contains(*letter), "expected `{letter}` in {out:?}");
        }
    }

    /// Section + round-trip law: the abstract Pattern survives the
    /// round trip through canonical bytes, modulo the bridge's own
    /// pitch-recovery semantics.
    #[test]
    fn round_trip_emit_then_parse_recovers_pitches() {
        let events: Vec<MidiEvent> = [60, 62, 64, 65]
            .iter()
            .enumerate()
            .map(|(i, p)| MidiEvent::new(i as i64 * (BAR / 4), BAR / 4, *p, 100, 0).unwrap())
            .collect();
        let pattern: Pattern<MidiEvent> = Pattern::from_events(events, "scale");
        let bytes = pattern_to_lilypond(&pattern).unwrap();

        let reg = Registry::global();
        let reparsed = reg.parse(Language::Lilypond, &bytes, "rt.ly").unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_pattern(&reparsed).unwrap();
        let pitches: Vec<u8> = recovered
            .events()
            .iter()
            .map(neume_core::MidiEvent::pitch)
            .collect();
        assert_eq!(
            pitches,
            vec![60, 62, 64, 65],
            "decorate-emit-parse round trip lost pitch information; emitted: {:?}",
            String::from_utf8_lossy(&bytes)
        );
    }

    #[test]
    fn long_pattern_preserves_each_notes_octave_and_duration() {
        let pitches = [62, 69, 60, 36, 84, 48, 73, 59];
        let durations = [BAR, BAR / 4, BAR / 8, BAR / 16];
        let mut start = 32 * BAR;
        let events = (0..128).map(|index| {
            let duration = durations[index % durations.len()];
            let event =
                MidiEvent::new(start, duration, pitches[index % pitches.len()], 100, 0).unwrap();
            start += duration + BAR / 8;
            event
        });
        let pattern = Pattern::from_events(events, "mixed octaves");
        let bytes = pattern_to_lilypond(&pattern).unwrap();
        let parsed = Registry::global()
            .parse(Language::Lilypond, &bytes, "long-pattern.ly")
            .unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_pattern(&parsed).unwrap();

        assert_eq!(recovered.events(), pattern.events());
    }

    // ───────────────────────────────────────────────────────────────
    // Annotated emit: round-trip law on articulations.
    // ───────────────────────────────────────────────────────────────

    #[test]
    fn articulation_token_table_is_total_on_supported_set() {
        // Every articulation the forward bridge recognises must have
        // an emit encoding (otherwise the round-trip law fails).
        assert!(articulation_to_lilypond_tokens(&Articulation::Accent).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Marcato).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Staccato).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Tenuto).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Tie).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Slur(Side::Start)).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Slur(Side::End)).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Trill).is_some());
        assert!(articulation_to_lilypond_tokens(&Articulation::Fermata).is_some());
    }

    #[test]
    fn annotated_emit_single_accent_appears_in_output() {
        use neume_core::EventDecoration;
        let ev = MidiEvent::new(0, BAR / 4, 60, 100, 0).unwrap();
        let a = AnnotatedMidiEvent::from_midi(ev)
            .with_decoration(EventDecoration::from_articulations([Articulation::Accent]));
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events([a], "t");
        let bytes = annotated_pattern_to_lilypond(&pat).unwrap();
        let out = String::from_utf8_lossy(&bytes);
        assert!(out.contains("c'4->"), "unexpected accent encoding {out:?}");
    }

    /// Round-trip law for the `escaped_word` articulations:
    /// emit + parse recovers `Trill`, `Turn`, `Mordent`, `Fermata`.
    #[test]
    fn round_trip_annotated_emit_parse_recovers_escaped_word_articulations() {
        use neume_core::EventDecoration;
        let mk = |i: i64, pitch: u8, art: Articulation| {
            let ev = MidiEvent::new(i * (BAR / 4), BAR / 4, pitch, 100, 0).unwrap();
            AnnotatedMidiEvent::from_midi(ev)
                .with_decoration(EventDecoration::from_articulations([art]))
        };
        let events = vec![
            mk(0, 60, Articulation::Trill),
            mk(1, 62, Articulation::Turn),
            mk(2, 64, Articulation::Mordent),
            mk(3, 65, Articulation::Fermata),
        ];
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events(events, "ornaments");
        let bytes = annotated_pattern_to_lilypond(&pat).unwrap();
        let reg = crate::Registry::global();
        let reparsed = reg
            .parse(crate::Language::Lilypond, &bytes, "rt.ly")
            .unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_annotated_pattern(&reparsed).unwrap();
        let arts: Vec<Vec<Articulation>> = recovered
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Trill]);
        assert_eq!(arts[1], vec![Articulation::Turn]);
        assert_eq!(arts[2], vec![Articulation::Mordent]);
        assert_eq!(arts[3], vec![Articulation::Fermata]);
    }

    /// Round-trip law for the `\grace` prefix encoding: emit + parse
    /// recovers `Grace(pitch)` with the same grace pitch.
    #[test]
    fn round_trip_annotated_emit_parse_recovers_grace_prefix() {
        use neume_core::EventDecoration;
        // Host = d' (62); grace = c' (60).
        let ev = MidiEvent::new(0, BAR / 4, 62, 100, 0).unwrap();
        let a = AnnotatedMidiEvent::from_midi(ev).with_decoration(
            EventDecoration::from_articulations([Articulation::Grace(60)]),
        );
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events([a], "g");
        let bytes = annotated_pattern_to_lilypond(&pat).unwrap();
        let reg = crate::Registry::global();
        let reparsed = reg
            .parse(crate::Language::Lilypond, &bytes, "rt.ly")
            .unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_annotated_pattern(&reparsed).unwrap();
        assert_eq!(recovered.len(), 1);
        let arts = recovered.events()[0].decoration.articulations().to_vec();
        assert_eq!(arts, vec![Articulation::Grace(60)]);
        // Host pitch preserved.
        assert_eq!(recovered.events()[0].event.pitch(), 62);
    }

    /// Round-trip law: parse(annotated_emit(p)) ≡ p modulo articulations
    /// without a one-token Lilypond encoding.
    ///
    /// Constructs a four-note pattern with each supported articulation,
    /// emits to Lilypond bytes, re-parses through the annotated bridge,
    /// and verifies pitches AND articulations are preserved.
    #[test]
    fn round_trip_annotated_emit_parse_recovers_articulations() {
        use neume_core::EventDecoration;
        let mk = |i: i64, pitch: u8, art: Articulation| {
            let ev = MidiEvent::new(i * (BAR / 4), BAR / 4, pitch, 100, 0).unwrap();
            AnnotatedMidiEvent::from_midi(ev)
                .with_decoration(EventDecoration::from_articulations([art]))
        };
        let events = vec![
            mk(0, 60, Articulation::Accent),
            mk(1, 62, Articulation::Staccato),
            mk(2, 64, Articulation::Tenuto),
            mk(3, 65, Articulation::Marcato),
        ];
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events(events, "scale");
        let bytes = annotated_pattern_to_lilypond(&pat).unwrap();

        let reg = crate::Registry::global();
        let reparsed = reg
            .parse(crate::Language::Lilypond, &bytes, "rt.ly")
            .unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_annotated_pattern(&reparsed).unwrap();

        assert_eq!(
            recovered.len(),
            4,
            "events lost; bytes: {:?}",
            String::from_utf8_lossy(&bytes)
        );
        let pitches: Vec<u8> = recovered.events().iter().map(|e| e.event.pitch()).collect();
        assert_eq!(pitches, vec![60, 62, 64, 65], "pitches lost");

        let arts: Vec<Vec<Articulation>> = recovered
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Accent], "accent lost");
        assert_eq!(arts[1], vec![Articulation::Staccato], "staccato lost");
        assert_eq!(arts[2], vec![Articulation::Tenuto], "tenuto lost");
        assert_eq!(arts[3], vec![Articulation::Marcato], "marcato lost");
    }

    /// Slur articulations also round-trip correctly. Slurs span two
    /// notes (start on one, end on another), so the test uses two
    /// events with Slur(Start) and Slur(End) respectively.
    #[test]
    fn round_trip_annotated_emit_parse_preserves_slurs() {
        use neume_core::EventDecoration;
        let ev0 = AnnotatedMidiEvent::from_midi(MidiEvent::new(0, BAR / 4, 60, 100, 0).unwrap())
            .with_decoration(EventDecoration::from_articulations([Articulation::Slur(
                Side::Start,
            )]));
        let ev1 =
            AnnotatedMidiEvent::from_midi(MidiEvent::new(BAR / 4, BAR / 4, 62, 100, 0).unwrap())
                .with_decoration(EventDecoration::from_articulations([Articulation::Slur(
                    Side::End,
                )]));
        let pat: Pattern<AnnotatedMidiEvent> = Pattern::from_events([ev0, ev1], "slur");
        let bytes = annotated_pattern_to_lilypond(&pat).unwrap();

        let reg = crate::Registry::global();
        let reparsed = reg
            .parse(crate::Language::Lilypond, &bytes, "rt.ly")
            .unwrap();
        let recovered = crate::bridges::lilypond::lilypond_to_annotated_pattern(&reparsed).unwrap();
        let arts: Vec<Vec<Articulation>> = recovered
            .events()
            .iter()
            .map(|e| e.decoration.articulations().to_vec())
            .collect();
        assert_eq!(arts[0], vec![Articulation::Slur(Side::Start)]);
        assert_eq!(arts[1], vec![Articulation::Slur(Side::End)]);
    }
}
