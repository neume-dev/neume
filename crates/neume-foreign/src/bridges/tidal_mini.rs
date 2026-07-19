//! Tidal-mini → `Pattern<MidiEvent>` bridge.
//!
//! Walks a parsed Tidal-mini Schema and constructs a runtime
//! `Pattern<MidiEvent>` whose events correspond to the source's
//! non-rest tokens. The mapping:
//!
//! - The parsed Schema's root has children of kinds `event` and `rest`,
//!   one per source token (`bd` → `event`, `~` → `rest`).
//! - Each `event` vertex has an `identifier` child whose `literal-value`
//!   constraint records the sample name (`"bd"`, `"sn"`, `"cp"`, etc.).
//! - The bridge maps each sample name to a General-MIDI drum-kit pitch
//!   (channel 10, the GM drum channel — though channel 9 in 0-indexed
//!   MIDI) via [`sample_name_to_drum_pitch`].
//! - Each token is allocated a uniform `1/N`-cycle slice of one bar, with
//!   `N` = number of tokens. Rests advance the time cursor without
//!   emitting an event; events emit a MidiEvent at the current cursor.
//!
//! This is a *structural* bridge: it preserves the source's token
//! ordering and rest pattern exactly. Numerical correctness is verified
//! by integration tests covering every drum-kit sample neume's recipe
//! registry exposes.

use neume_core::ticks::{BAR, Ticks};
use neume_core::{Event, MidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Constraint, Schema, Vertex};
use thiserror::Error;

/// Errors raised by the Tidal-mini bridge.
#[derive(Debug, Error)]
pub enum TidalMiniBridgeError {
    /// The root of the parsed Schema is missing or unexpected.
    #[error("tidal_mini schema has no root vertex")]
    NoRoot,
    /// An event vertex lacks an identifier child with a literal-value.
    #[error("tidal_mini event vertex {0:?} has no resolvable sample name")]
    UnresolvableEvent(String),
    /// A sample name doesn't map to any known drum-kit pitch.
    #[error("tidal_mini: unknown drum sample `{0}`")]
    UnknownSample(String),
    /// MidiEvent construction failed (start/duration/pitch/velocity/channel out of range).
    #[error("tidal_mini: invalid midi event: {0}")]
    InvalidMidi(String),
}

/// General-MIDI drum-kit mapping for common Tidal sample names.
///
/// Returns `None` for non-drum samples; non-drum names are handled as
/// melodic samples by [`resolve_sample`].
#[must_use]
pub fn sample_name_to_drum_pitch(name: &str) -> Option<u8> {
    match name {
        "bd" | "kick" => Some(36),
        "sn" | "snare" => Some(38),
        "cp" | "clap" => Some(39),
        "lt" => Some(43),  // low tom
        "mt" => Some(47),  // mid tom
        "ht" => Some(50),  // high tom
        "ch" | "hh" => Some(42), // closed hi-hat
        "oh" => Some(46),  // open hi-hat
        "cr" | "crash" => Some(49),
        "rd" | "ride" => Some(51),
        "cb" | "cowbell" => Some(56),
        _ => None,
    }
}

/// A resolved Tidal sample: which pitch to play it at, on which MIDI
/// channel. Drums land on channel 9 (the GM percussion channel);
/// melodic samples land on channel 0 by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedSample {
    /// MIDI pitch (0..=127).
    pub pitch: u8,
    /// MIDI channel (0..=15).
    pub channel: u8,
}

/// Resolve a Tidal sample reference from its name and optional sample-index
/// suffix (e.g. `name = "arpy", suffix = Some("7")` for `arpy:7`).
///
/// Drum-kit names route to channel 9 at the GM-prescribed pitch (the
/// suffix selects a kit variant, pitch unchanged). Melodic names route
/// to channel 0 at middle C + the integer suffix.
#[must_use]
pub fn resolve_sample_fields(name: &str, suffix: Option<&str>) -> ResolvedSample {
    if let Some(drum_pitch) = sample_name_to_drum_pitch(name) {
        return ResolvedSample {
            pitch: drum_pitch,
            channel: 9,
        };
    }
    // Try the pitched-note form (`c2`, `ds5`, `a#3`, `db5`) — the
    // neume DSL's mini parser knows how to read it. This is the
    // path that makes voices like `voice bass on synth = "c2 e2 g2
    // c3"` round-trip through Lilypond / ABC / any view that
    // preserves the pattern's pitches. Without it the bridge
    // treated `c2` as the opaque sample "c2" with no octave
    // semantics, collapsing every pitched token to middle C.
    if let Some(pitch) = neume_dsl::mini::resolve_token(name) {
        return ResolvedSample { pitch, channel: 0 };
    }
    // Final fallback: an unknown sample name plus an optional
    // numeric `:N` suffix selects a slot relative to middle C.
    let offset: i32 = suffix.and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let pitch = (60 + offset).clamp(0, 127) as u8;
    ResolvedSample {
        pitch,
        channel: 0,
    }
}

/// Find the literal-value of a named child (e.g. the identifier vertex
/// reached by the `name` edge from an event).
fn find_named_child_literal(schema: &Schema, parent_id: &str, edge_name: &str) -> Option<String> {
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if kind != edge_name || src != parent_id {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        if let Some(lit) = vertex_literal_value(schema, tgt) {
            return Some(lit);
        }
    }
    None
}

/// Find the vertex IDs reachable from `root_id` via edges of any of the
/// given `kinds`, sorted by source-byte start.
fn ordered_children_via<'a>(schema: &'a Schema, root_id: &str, kinds: &[&str]) -> Vec<&'a Vertex> {
    let mut children: Vec<(&Vertex, i64)> = Vec::new();
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if !kinds.contains(&kind) || src != root_id {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        let Some(child) = schema.vertices.get(&Name::from(tgt)) else {
            continue;
        };
        let start_byte = vertex_start_byte(schema, tgt).unwrap_or(i64::MAX);
        children.push((child, start_byte));
    }
    children.sort_by_key(|(_, b)| *b);
    children.into_iter().map(|(v, _)| v).collect()
}

/// Direct `child_of` descendants of a vertex, source-ordered. Tree-sitter
/// emits this kind for unnamed AST children.
fn ordered_children_of<'a>(schema: &'a Schema, root_id: &str) -> Vec<&'a Vertex> {
    ordered_children_via(schema, root_id, &["child_of"])
}

/// Look up the `start-byte` constraint on a vertex, returning its parsed
/// integer value if present.
fn vertex_start_byte(schema: &Schema, vertex_id: &str) -> Option<i64> {
    let constraints = schema.constraints.get(&Name::from(vertex_id))?;
    extract_constraint(constraints, "start-byte")?.parse::<i64>().ok()
}

/// Extract a named constraint's string value from a constraint list.
fn extract_constraint<'a>(constraints: &'a [Constraint], sort: &str) -> Option<&'a str> {
    constraints
        .iter()
        .find(|c| {
            let c_sort: &str = c.sort.as_ref();
            c_sort == sort
        })
        .map(|c| c.value.as_str())
}

/// Look up the `literal-value` constraint on a vertex, returning the
/// owned string if present.
fn vertex_literal_value(schema: &Schema, vertex_id: &str) -> Option<String> {
    let constraints = schema.constraints.get(&Name::from(vertex_id))?;
    extract_constraint(constraints, "literal-value").map(|s| s.to_owned())
}

/// Find the root vertex of a parsed Tidal-mini Schema: the unique
/// `source_file` vertex tree-sitter emits as the AST root.
fn find_root(schema: &Schema) -> Option<&Vertex> {
    schema.vertices.values().find(|v| {
        let k: &str = v.kind.as_ref();
        k == "source_file"
    })
}

/// Translate a parsed Tidal-mini Schema into a `Pattern<MidiEvent>`.
///
/// Each `event` vertex becomes one `MidiEvent` at the corresponding tick
/// offset; each `rest` vertex advances the cursor without emitting.
/// Pattern length is one bar (480 ticks) divided uniformly into N slots,
/// where N is the total number of source tokens (events + rests).
///
/// # Errors
///
/// Returns [`TidalMiniBridgeError::UnresolvableEvent`] if any `event`
/// lacks a literal-value-bearing identifier child;
/// [`TidalMiniBridgeError::UnknownSample`] if a sample name doesn't map
/// to a known GM drum pitch;
/// [`TidalMiniBridgeError::InvalidMidi`] if MidiEvent construction fails.
pub fn tidal_mini_to_pattern(schema: &Schema) -> Result<Pattern<MidiEvent>, TidalMiniBridgeError> {
    let root = find_root(schema).ok_or(TidalMiniBridgeError::NoRoot)?;
    let root_id: &str = root.id.as_ref();
    let children = ordered_children_of(schema, root_id);

    let n = children.len().max(1);
    let slot_ticks: Ticks = BAR / n as i64;

    let mut events: Vec<MidiEvent> = Vec::new();
    for (idx, child) in children.iter().enumerate() {
        let kind: &str = child.kind.as_ref();
        let tick = slot_ticks * idx as i64;
        match kind {
            "rest" => continue,
            "event" => {
                let child_id: &str = child.id.as_ref();
                // The event has up to two named edges:
                //   - `name` → identifier (the sample name string)
                //   - `sample` → number (the colon-suffix offset/index)
                // We read both fields structurally.
                let name = find_named_child_literal(schema, child_id, "name").ok_or_else(
                    || TidalMiniBridgeError::UnresolvableEvent(child_id.to_owned()),
                )?;
                let suffix = find_named_child_literal(schema, child_id, "sample");
                let resolved = resolve_sample_fields(&name, suffix.as_deref());
                let event = MidiEvent::new(
                    tick,
                    slot_ticks,
                    resolved.pitch,
                    100,
                    resolved.channel,
                )
                .map_err(|e| TidalMiniBridgeError::InvalidMidi(format!("{e}")))?;
                events.push(event);
            }
            _ => {
                // Unknown child kind (e.g. nested grouping); skipped.
                // Future slices extend handling here.
            }
        }
    }

    Ok(Pattern::from_events(events, "tidal_mini"))
}

/// Reverse of [`tidal_mini_to_pattern`]: render a `Pattern<MidiEvent>`
/// as a mini-notation source string.
///
/// The encoding determines the slot count from the events' minimum
/// duration (`min_dur`): the bar `BAR` divides into `BAR / min_dur`
/// equal slots. Each slot becomes either a sample-name token (when
/// an event starts at that tick) or `~` (otherwise). The mapping
/// from MIDI pitch back to sample name is the inverse of
/// [`sample_name_to_drum_pitch`] for drum-kit pitches on channel 9;
/// melodic events emit `?` since their original sample name isn't
/// recoverable from pitch alone.
///
/// The returned string does *not* include surrounding quotes; the
/// caller wraps it (e.g. as `"<mini>"`) for embedding in a `voice ...
/// = ...` declaration.
#[must_use]
pub fn pattern_to_mini_string(pattern: &Pattern<MidiEvent>) -> String {
    pattern_to_mini_string_for_bus(pattern, "drums")
}

/// Bus-aware inverse: like [`pattern_to_mini_string`] but disambiguates
/// drum-vs-pitched naming for ambiguous MIDI pitches.
///
/// Several MIDI pitches sit at the intersection of the GM drum kit
/// and the chromatic pitch alphabet: e.g. MIDI 36 is both
/// `bd` (kick) and `c2` (note C, octave 2). The forward neume mini
/// parser distinguishes the two via the input token's spelling
/// (`bd` versus `c2`); the reverse can't tell from the MIDI pitch
/// alone whether the user intended a drum or a pitched note.
///
/// The `bus` argument carries the user-author intent through. A
/// voice routed to a percussion bus ("drums", "perc", "kit",
/// anything containing "drum"/"perc"/"beat") is naming drums and
/// gets drum names back. Anything else (synth, lead, bass, pad,
/// ambient, …) is treated as melodic and gets pitched names back
/// (`c2`, `e2`, `g2`, …).
///
/// Pitches outside both tables fall back to `?`.
#[must_use]
pub fn pattern_to_mini_string_for_bus(
    pattern: &Pattern<MidiEvent>,
    bus: &str,
) -> String {
    let events = pattern.events();
    if events.is_empty() {
        return String::new();
    }
    let min_dur: Ticks = events
        .iter()
        .map(|e| e.duration_ticks())
        .min()
        .unwrap_or(BAR);
    let slot_ticks = min_dur.max(1);
    let slots = (BAR / slot_ticks).max(1) as usize;
    let drum_bus = bus_is_percussive(bus);
    let mut tokens: Vec<String> = Vec::with_capacity(slots);
    for i in 0..slots {
        let t: Ticks = slot_ticks * i as i64;
        match events.iter().find(|e| e.start_tick() == t) {
            Some(ev) => tokens.push(name_event_for_bus(ev.pitch, ev.channel, drum_bus)),
            None => tokens.push("~".into()),
        }
    }
    tokens.join(" ")
}

fn bus_is_percussive(bus: &str) -> bool {
    let l = bus.to_ascii_lowercase();
    l.contains("drum") || l.contains("perc") || l.contains("beat") || l.contains("kit")
}

fn name_event_for_bus(pitch: u8, channel: u8, drum_bus: bool) -> String {
    if drum_bus {
        let s = midi_pitch_to_sample_name(pitch, channel);
        if s != "?" {
            return s.to_owned();
        }
        // Drum bus but the pitch isn't in the drum table — fall
        // through to the pitched form so we at least round-trip
        // back to *some* note rather than `?`.
    }
    midi_pitch_to_pitched_name(pitch)
}

/// Inverse of [`sample_name_to_drum_pitch`] for drum-kit pitches.
///
/// The channel argument is informational: when it is the GM percussion
/// channel (9) we trust the pitch and resolve from the drum table.
/// When it is 0, the event came from a foreign view that does not
/// encode MIDI channels (Lilypond, ABC) — in that case we still
/// resolve drum-kit pitches from the table, since the pitches
/// themselves are unambiguous on the GM mapping. Pitches not in the
/// table return `"?"` (the canonical unknown-sample placeholder).
/// Render a MIDI pitch as a tidal-mini *pitched* token in
/// `letter[accidental]octave` form (e.g. `c2`, `ds5`, `a4`).
///
/// This is the inverse of [`crate::mini::resolve_token`]'s pitched
/// branch: a token `c2` resolves to `(0 + (2+1)*12) = 36` via the
/// neume mini parser's "absolute" octave convention; this function
/// reverses the same convention. `pitch / 12 - 1` recovers the
/// octave; `pitch % 12` selects the natural-or-sharp letter pair.
/// Sharp accidentals use the `s` suffix (e.g. `cs2`) because
/// tidal-mini's tokenizer rejects `#`-quoted forms inside the same
/// word token.
///
/// Returns a [`String`] (allocates) rather than `&'static str`
/// because the octave digit varies per pitch.
#[must_use]
pub fn midi_pitch_to_pitched_name(pitch: u8) -> String {
    // Octave: MIDI 0 = C-1 in the General MIDI convention; this
    // workspace's tidal-mini parser uses the same shift, so `c2` =
    // MIDI 36 = (2+1)*12 + 0. Equivalently `octave = pitch/12 - 1`.
    let octave: i32 = (i32::from(pitch) / 12) - 1;
    let (letter, accidental) = match pitch % 12 {
        0 => ('c', ""),
        1 => ('c', "s"),
        2 => ('d', ""),
        3 => ('d', "s"),
        4 => ('e', ""),
        5 => ('f', ""),
        6 => ('f', "s"),
        7 => ('g', ""),
        8 => ('g', "s"),
        9 => ('a', ""),
        10 => ('a', "s"),
        11 => ('b', ""),
        _ => unreachable!(),
    };
    format!("{letter}{accidental}{octave}")
}

/// Map a MIDI pitch back to its canonical Tidal-mini drum-sample
/// name, or `"?"` for pitches outside the General-MIDI drum kit.
///
/// The `channel` argument is informational only. Where the forward
/// drum table accepts multiple aliases for one pitch
/// (`hh`/`ch`, `bd`/`kick`, `sn`/`snare`, …) the inverse picks the
/// short two-letter Tidal canonical (`hh`, `bd`, `sn`, …); users
/// who wrote the alias form (`ch`, `kick`, `snare`) see it
/// normalised to the canonical on round-trip.
#[must_use]
pub fn midi_pitch_to_sample_name(pitch: u8, _channel: u8) -> &'static str {
    match pitch {
        36 => "bd",
        38 => "sn",
        39 => "cp",
        43 => "lt",
        47 => "mt",
        50 => "ht",
        // 42 is closed hi-hat. Both `ch` and `hh` are aliases; we
        // canonicalise to `hh` since that's the more frequent write
        // form in tidal / strudel sources and the one round-trip
        // tests assert against.
        42 => "hh",
        46 => "oh",
        49 => "cr",
        51 => "rd",
        56 => "cb",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, Registry};
    use neume_core::Event;

    fn parse_tidal(src: &str) -> Schema {
        Registry::global()
            .parse(Language::TidalMini, src.as_bytes(), "test.tidal")
            .unwrap()
    }

    #[test]
    fn sample_mapping_covers_canonical_drum_kit() {
        for s in [
            "bd", "kick", "sn", "snare", "cp", "clap", "lt", "mt", "ht", "ch", "hh", "oh", "cr",
            "rd", "cb",
        ] {
            assert!(
                sample_name_to_drum_pitch(s).is_some(),
                "sample `{s}` should map to a drum pitch"
            );
        }
        assert!(sample_name_to_drum_pitch("unknownsample").is_none());
    }

    #[test]
    fn bd_only_pattern_yields_one_event_at_tick_zero() {
        let schema = parse_tidal("bd");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 1);
        let e = &pattern.events()[0];
        assert_eq!(e.start_tick(), 0);
        assert_eq!(e.pitch, 36); // bd → GM kick
        assert_eq!(e.channel, 9);
    }

    #[test]
    fn bd_rest_bd_rest_yields_two_events_at_bar_quarter_boundaries() {
        let schema = parse_tidal("bd ~ bd ~");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 2);
        let starts: Vec<i64> = pattern.events().iter().map(|e| e.start_tick()).collect();
        // 4 slots; events at slots 0 and 2 (positions 0 and BAR/2).
        assert_eq!(starts, vec![0, BAR / 2]);
        // Both are kicks.
        for e in pattern.events() {
            assert_eq!(e.pitch, 36);
        }
    }

    #[test]
    fn mixed_sample_pattern_emits_distinct_pitches() {
        let schema = parse_tidal("bd sn cp hh");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 4);
        let pitches: Vec<u8> = pattern.events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![36, 38, 39, 42]);
    }

    #[test]
    fn all_rests_pattern_yields_empty() {
        let schema = parse_tidal("~ ~ ~");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 0);
    }

    #[test]
    fn melodic_sample_resolves_to_middle_c_on_channel_zero() {
        // Non-drum samples are treated as melodic: middle C (60) on channel 0.
        let schema = parse_tidal("arpy bd");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.len(), 2);
        let arpy_ev = &pattern.events()[0];
        let bd_ev = &pattern.events()[1];
        assert_eq!(arpy_ev.pitch, 60);
        assert_eq!(arpy_ev.channel, 0);
        assert_eq!(bd_ev.pitch, 36);
        assert_eq!(bd_ev.channel, 9);
    }

    #[test]
    fn melodic_sample_with_colon_offset_pitches_correctly() {
        // arpy:7 → middle C + 7 = 67. arpy:0 → 60. arpy (no colon) → 60.
        for (src, expected_pitch) in
            &[("arpy:0", 60), ("arpy:7", 67), ("arpy", 60), ("arpy:12", 72)]
        {
            let schema = parse_tidal(src);
            let pattern = tidal_mini_to_pattern(&schema).unwrap();
            assert_eq!(pattern.len(), 1, "for src `{src}`");
            assert_eq!(pattern.events()[0].pitch, *expected_pitch, "for src `{src}`");
            assert_eq!(pattern.events()[0].channel, 0);
        }
    }

    #[test]
    fn drum_sample_with_colon_index_keeps_drum_channel() {
        // bd:3 selects a kit variant; the pitch and channel stay drum-typed.
        let schema = parse_tidal("bd:3");
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        assert_eq!(pattern.events()[0].pitch, 36);
        assert_eq!(pattern.events()[0].channel, 9);
    }

    #[test]
    fn slot_durations_uniformly_partition_one_bar() {
        let schema = parse_tidal("bd bd bd bd"); // 4 slots, 1 bar
        let pattern = tidal_mini_to_pattern(&schema).unwrap();
        // Each slot is BAR / 4 = 120 ticks.
        for e in pattern.events() {
            assert_eq!(e.duration_ticks(), BAR / 4);
        }
        // Starts are 0, BAR/4, BAR/2, 3*BAR/4.
        let starts: Vec<i64> = pattern.events().iter().map(|e| e.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 4, BAR / 2, 3 * BAR / 4]);
    }
}
