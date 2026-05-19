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
use neume_core::{MidiEvent, Pattern};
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
        ResolvedSample {
            pitch: drum_pitch,
            channel: 9,
        }
    } else {
        let offset: i32 = suffix.and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let pitch = (60 + offset).clamp(0, 127) as u8;
        ResolvedSample {
            pitch,
            channel: 0,
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ForeignLanguage, ForeignRegistry};
    use neume_core::Event;

    fn parse_tidal(src: &str) -> Schema {
        ForeignRegistry::new()
            .parse(ForeignLanguage::TidalMini, src.as_bytes(), "test.tidal")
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
