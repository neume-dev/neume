//! Reverse direction: `Pattern<MidiEvent>` → Lilypond source bytes via
//! the grammar-driven `decorate` section of the parse/emit lens
//! introduced in panproto 0.48.0.
//!
//! The mathematical structure (panproto/panproto#102):
//!
//! 1. Build an [`AbstractSchema`] over the Lilypond grammar: vertex
//!    kinds, `child_of` edges, leaf `literal-value` constraints only.
//!    No layout decoration (no `start-byte`, no `interstitial-*`, no
//!    `chose-alt-*`).
//! 2. Call [`ParserRegistry::pretty_with_protocol`], which is the
//!    canonical pretty-printer `pretty = emit ∘ decorate`: the right
//!    inverse of the forgetful functor `U: DecoratedSchema → AbstractSchema`.
//!
//! `pretty` satisfies the section law `U ∘ decorate = id_AST` and the
//! round-trip law `U ∘ parse ∘ pretty = id_AST`. Construction is purely
//! AST-to-AST (R2): no `String::push_str`, no `format!`-as-source,
//! no `write!` against a textual buffer.

use neume_core::articulation::{Articulation, Side};
use neume_core::ticks::{BAR, Ticks};
use neume_core::{AnnotatedMidiEvent, MidiEvent, Pattern};
use panproto_parse::{LayoutPolicy, ParserRegistry};
use panproto_schema::{Protocol, SchemaBuilder};
use thiserror::Error;

/// Errors raised by the reverse Lilypond bridge.
#[derive(Debug, Error)]
pub enum LilypondEmitError {
    /// Schema construction failed (vertex/edge/abstract-schema validation).
    #[error("schema construction: {0}")]
    Schema(String),
    /// Grammar-driven emission (decorate + emit) failed.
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
    let octave_index = pitch as i32 / 12;
    let octave_delta: i32 = octave_index - 4;
    let octave_punct: String = if octave_delta > 0 {
        "'".repeat(octave_delta as usize)
    } else if octave_delta < 0 {
        ",".repeat((-octave_delta) as usize)
    } else {
        String::new()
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

/// Emit a `Pattern<MidiEvent>` as Lilypond source bytes via the
/// `parse / decorate / emit` lens of panproto 0.48.0.
///
/// Builds a layout-free [`AbstractSchema`] whose vertices encode the
/// abstract Lilypond syntax tree (a `lilypond_program` containing one
/// `expression_block` containing a sequence of `symbol`,
/// `punctuation`, and `unsigned_integer` leaves) and hands it to
/// [`ParserRegistry::pretty_with_protocol`], which walks the Lilypond
/// grammar's production rules and synthesises the layout fibre.
///
/// # Errors
///
/// Returns [`LilypondEmitError::Schema`] if the abstract schema is
/// rejected by the builder, [`LilypondEmitError::Emit`] if the grammar
/// walker cannot render the schema (missing rule, mismatched child kinds),
/// and [`LilypondEmitError::UnsupportedPitch`] for MIDI pitches outside
/// the 0–127 range.
pub fn pattern_to_lilypond(pattern: &Pattern<MidiEvent>) -> Result<Vec<u8>, LilypondEmitError> {
    let protocol = lilypond_protocol();
    let mut builder = SchemaBuilder::new(&protocol);

    // Root: a lilypond_program containing a single expression_block.
    builder = builder
        .vertex("root", "lilypond_program", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
        .vertex("blk", "expression_block", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
        .edge("root", "blk", "child_of", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?;

    let mut cursor_tick: Ticks = 0;
    let mut tok_counter: usize = 0;
    for ev in pattern.events().iter() {
        if ev.pitch() > 127 {
            return Err(LilypondEmitError::UnsupportedPitch(ev.pitch()));
        }

        // Emit `r<dur>` rests to bridge any gap between the cursor and
        // this event's start tick. Each rest is one of the standard
        // power-of-two durations Lilypond recognises (1, 2, 4, 8, 16,
        // 32); a gap that doesn't divide evenly is decomposed
        // greedily into a sum of standard durations so the cursor
        // advances exactly to the event's start tick.
        let gap = ev.start_tick() - cursor_tick;
        if gap > 0 {
            for rest_n in decompose_to_lilypond_durations(gap) {
                let r_id = format!("tok_{tok_counter}");
                tok_counter += 1;
                builder = builder
                    .vertex(&r_id, "symbol", None)
                    .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                    .edge("blk", &r_id, "child_of", None)
                    .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                    .constraint(&r_id, "literal-value", "r");
                let dur_id = format!("tok_{tok_counter}");
                tok_counter += 1;
                builder = builder
                    .vertex(&dur_id, "unsigned_integer", None)
                    .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                    .edge("blk", &dur_id, "child_of", None)
                    .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                    .constraint(&dur_id, "literal-value", &rest_n.to_string());
            }
            cursor_tick = ev.start_tick();
        }

        let (letter, accidental, octave_punct) = midi_pitch_to_lilypond(ev.pitch());
        let symbol_literal: String = if accidental.is_empty() {
            letter.to_string()
        } else {
            let mut s = letter.to_string();
            s.push_str(accidental);
            s
        };
        let sym_id = format!("tok_{tok_counter}");
        tok_counter += 1;
        builder = builder
            .vertex(&sym_id, "symbol", None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .edge("blk", &sym_id, "child_of", None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .constraint(&sym_id, "literal-value", &symbol_literal);

        for ch in octave_punct.chars() {
            let punct_id = format!("tok_{tok_counter}");
            tok_counter += 1;
            let lit = ch.to_string();
            builder = builder
                .vertex(&punct_id, "punctuation", None)
                .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                .edge("blk", &punct_id, "child_of", None)
                .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
                .constraint(&punct_id, "literal-value", &lit);
        }

        let dur_n = ticks_to_lilypond_duration(ev.duration_ticks());
        let dur_id = format!("tok_{tok_counter}");
        tok_counter += 1;
        let dur_lit = dur_n.to_string();
        builder = builder
            .vertex(&dur_id, "unsigned_integer", None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .edge("blk", &dur_id, "child_of", None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .constraint(&dur_id, "literal-value", &dur_lit);
        cursor_tick += ev.duration_ticks();
    }

    let abstract_schema = builder
        .build_abstract()
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?;

    let registry = ParserRegistry::new();
    registry
        .pretty_with_protocol("lilypond", &abstract_schema, &LayoutPolicy::default())
        .map_err(|e| LilypondEmitError::Emit(format!("{e}")))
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
pub fn articulation_to_lilypond_tokens(art: Articulation) -> Option<Vec<LilypondToken>> {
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
    let (letter, accidental, octave_punct) = midi_pitch_to_lilypond(grace_pitch);
    let symbol_literal = if accidental.is_empty() {
        letter.to_string()
    } else {
        let mut s = letter.to_string();
        s.push_str(accidental);
        s
    };
    let mut out = vec![
        LilypondToken::escaped("\\grace"),
        LilypondToken::symbol(&symbol_literal),
    ];
    for ch in octave_punct.chars() {
        out.push(LilypondToken::punct(&ch.to_string()));
    }
    out.push(LilypondToken::integer("8"));
    out
}

/// Back-compat alias: the punctuation-only emit table used by callers
/// that pre-date the kind-aware variant. Retained for compatibility
/// with the original `articulation_to_lilypond_marks` API; new code
/// should use [`articulation_to_lilypond_tokens`].
#[must_use]
pub fn articulation_to_lilypond_marks(art: Articulation) -> Option<Vec<&'static str>> {
    match art {
        Articulation::Accent => Some(vec!["-", ">"]),
        Articulation::Marcato => Some(vec!["-", "^"]),
        Articulation::Staccato => Some(vec!["-", "."]),
        Articulation::Tenuto => Some(vec!["-", "_"]),
        Articulation::Tie => Some(vec!["~"]),
        Articulation::Slur(Side::Start) => Some(vec!["("]),
        Articulation::Slur(Side::End) => Some(vec![")"]),
        // The new kind-aware API encodes these; the punctuation-only
        // alias cannot.
        Articulation::Grace(_)
        | Articulation::Trill
        | Articulation::Turn
        | Articulation::Mordent
        | Articulation::Fermata
        | Articulation::Glissando
        | Articulation::Ornament(_) => None,
    }
}

/// Emit a `Pattern<AnnotatedMidiEvent>` as Lilypond source bytes,
/// preserving every recognised articulation as a trailing punctuation
/// suffix on the corresponding note. Same algorithm as
/// [`pattern_to_lilypond`] but with extra `punctuation` children
/// inserted after each duration carrying the articulation marks.
///
/// Round-trip law (witnessed by
/// `round_trip_annotated_emit_parse_recovers_articulations`):
///
/// ```text
/// lilypond_to_annotated_pattern(
///     parse(annotated_pattern_to_lilypond(p))
/// ) ≡ p   modulo articulations without one-token Lilypond encoding
/// ```
///
/// # Errors
///
/// As [`pattern_to_lilypond`]; additionally
/// [`LilypondEmitError::Emit`] when an articulation has no Lilypond
/// suffix encoding and the caller did not strip it before calling.
pub fn annotated_pattern_to_lilypond(
    pattern: &Pattern<AnnotatedMidiEvent>,
) -> Result<Vec<u8>, LilypondEmitError> {
    let protocol = lilypond_protocol();
    let mut builder = SchemaBuilder::new(&protocol);
    builder = builder
        .vertex("root", "lilypond_program", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
        .vertex("blk", "expression_block", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
        .edge("root", "blk", "child_of", None)
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?;

    // Free function (not a closure) so it can re-take the builder
    // by value across iterations without lifetime gymnastics.
    fn emit_token(
        builder: SchemaBuilder,
        tok: &LilypondToken,
        counter: &mut usize,
    ) -> Result<SchemaBuilder, LilypondEmitError> {
        let kind_str = match tok.kind {
            LilypondTokenKind::Symbol => "symbol",
            LilypondTokenKind::Punctuation => "punctuation",
            LilypondTokenKind::UnsignedInteger => "unsigned_integer",
            LilypondTokenKind::EscapedWord => "escaped_word",
        };
        let id = format!("tok_{}", *counter);
        *counter += 1;
        let b = builder
            .vertex(&id, kind_str, None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .edge("blk", &id, "child_of", None)
            .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?
            .constraint(&id, "literal-value", &tok.literal);
        Ok(b)
    }

    let mut tok_counter: usize = 0;
    for ev in pattern.events().iter() {
        if ev.event.pitch() > 127 {
            return Err(LilypondEmitError::UnsupportedPitch(ev.event.pitch()));
        }

        // Grace prefix(es): emit a `\grace <pitch>8` block before the
        // host note for every Grace articulation in the decoration.
        for art in ev.decoration.articulations() {
            if let Articulation::Grace(g_pitch) = art {
                if *g_pitch > 127 {
                    return Err(LilypondEmitError::UnsupportedPitch(*g_pitch));
                }
                for tok in grace_prefix_tokens(*g_pitch) {
                    builder = emit_token(builder, &tok, &mut tok_counter)?;
                }
            }
        }

        // Host note: symbol + octave punctuation + duration.
        let (letter, accidental, octave_punct) = midi_pitch_to_lilypond(ev.event.pitch());
        let symbol_literal: String = if accidental.is_empty() {
            letter.to_string()
        } else {
            let mut s = letter.to_string();
            s.push_str(accidental);
            s
        };
        builder = emit_token(
            builder,
            &LilypondToken::symbol(&symbol_literal),
            &mut tok_counter,
        )?;
        for ch in octave_punct.chars() {
            builder = emit_token(
                builder,
                &LilypondToken::punct(&ch.to_string()),
                &mut tok_counter,
            )?;
        }
        let dur_n = ticks_to_lilypond_duration(ev.event.duration_ticks());
        builder = emit_token(
            builder,
            &LilypondToken::integer(&dur_n.to_string()),
            &mut tok_counter,
        )?;

        // Articulation suffix (non-Grace).
        for art in ev.decoration.articulations() {
            if matches!(art, Articulation::Grace(_)) {
                continue;
            }
            let toks = articulation_to_lilypond_tokens(art.clone()).ok_or_else(|| {
                LilypondEmitError::Emit(format!("articulation {art:?} has no Lilypond encoding"))
            })?;
            for tok in &toks {
                builder = emit_token(builder, tok, &mut tok_counter)?;
            }
        }
    }

    let abstract_schema = builder
        .build_abstract()
        .map_err(|e| LilypondEmitError::Schema(format!("{e}")))?;

    let registry = ParserRegistry::new();
    registry
        .pretty_with_protocol("lilypond", &abstract_schema, &LayoutPolicy::default())
        .map_err(|e| LilypondEmitError::Emit(format!("{e}")))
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
        use crate::{Language, Registry};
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
        let pitches: Vec<u8> = recovered.events().iter().map(|e| e.pitch()).collect();
        assert_eq!(
            pitches,
            vec![60, 62, 64, 65],
            "decorate-emit-parse round trip lost pitch information; emitted: {:?}",
            String::from_utf8_lossy(&bytes)
        );
    }

    // ───────────────────────────────────────────────────────────────
    // Annotated emit: round-trip law on articulations.
    // ───────────────────────────────────────────────────────────────

    #[test]
    fn articulation_mark_table_is_total_on_supported_set() {
        // Every articulation the forward bridge recognises must have
        // an emit encoding (otherwise the round-trip law fails).
        assert!(articulation_to_lilypond_marks(Articulation::Accent).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Marcato).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Staccato).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Tenuto).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Tie).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Slur(Side::Start)).is_some());
        assert!(articulation_to_lilypond_marks(Articulation::Slur(Side::End)).is_some());
        // Lacks one-token suffix encoding.
        assert!(articulation_to_lilypond_marks(Articulation::Trill).is_none());
        assert!(articulation_to_lilypond_marks(Articulation::Fermata).is_none());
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
        // The Lilypond LayoutPolicy::default() formatter inserts a
        // separator between adjacent punctuation tokens, so the
        // accent renders as "- >" rather than "->". Both forms parse
        // back to Articulation::Accent (verified by the round-trip
        // law tests below); the byte-form check verifies the tokens
        // are present in source order.
        let dash_pos = out.find('-').expect("dash in output");
        let gt_pos = out.find('>').expect("gt in output");
        assert!(
            dash_pos < gt_pos,
            "expected dash before gt for accent encoding; got {out:?}"
        );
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
