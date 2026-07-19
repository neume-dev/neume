//! Neume-side `panproto-schema::Schema` declarations for `Event`, `Pattern`,
//! `Voice`, and `Section`.
//!
//! These are the **target** schemas every foreign-DSL bridge translates
//! *into*. Slice-4 bridges (per-language lilypond/abc/sc/csound/tidal →
//! neume) are panproto-lens lenses from the parsed foreign Schema to one
//! of these schemas; the structural correspondence is hand-authored per
//! language because tree-sitter ASTs and neume's algebraic event model
//! have no naive vertex-by-vertex correspondence.
//!
//! ### MidiEvent schema
//!
//! `midi_event` (record) with primitive fields `start_tick`, `duration_ticks`,
//! `pitch`, `velocity`, `channel`.
//!
//! ### Pattern schema
//!
//! `pattern` (record) with:
//! - `events` → `pattern.events` (list) → `midi_event` via `item` edges.
//! - `name` (primitive string).
//!
//! ### Voice schema
//!
//! `voice` (record) with `name` (primitive), `pattern` (→ pattern via type),
//! `channel` (primitive), `role` (primitive).
//!
//! ### Section schema
//!
//! `section` (record) with `name` (primitive), `start_tick` (primitive),
//! `duration_ticks` (primitive), `voices` (list → voice).

use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

/// The open protocol every neume target schema is constructed under.
#[must_use]
pub fn neume_protocol() -> Protocol {
    Protocol {
        name: "neume_core".into(),
        schema_theory: "ThNeumeCore".into(),
        instance_theory: "ThNeumeCoreInstance".into(),
        ..Protocol::default()
    }
}

/// `MidiEvent` schema. Five primitive-typed fields under a `prop` discipline.
///
/// # Errors
///
/// Returns [`SchemaError`] if the builder rejects the construction (should
/// not happen for the hand-rolled schema below).
pub fn midi_event_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_protocol();
    SchemaBuilder::new(&protocol)
        .vertex("midi_event", "record", None)?
        .vertex("midi_event.start_tick", "primitive", None)?
        .vertex("midi_event.duration_ticks", "primitive", None)?
        .vertex("midi_event.pitch", "primitive", None)?
        .vertex("midi_event.velocity", "primitive", None)?
        .vertex("midi_event.channel", "primitive", None)?
        .edge(
            "midi_event",
            "midi_event.start_tick",
            "prop",
            Some("start_tick"),
        )?
        .edge(
            "midi_event",
            "midi_event.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge("midi_event", "midi_event.pitch", "prop", Some("pitch"))?
        .edge(
            "midi_event",
            "midi_event.velocity",
            "prop",
            Some("velocity"),
        )?
        .edge("midi_event", "midi_event.channel", "prop", Some("channel"))?
        .build()
}

/// `Pattern` schema. Wraps a list of `midi_event` plus a name.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn pattern_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_protocol();
    SchemaBuilder::new(&protocol)
        // Pattern record + fields.
        .vertex("pattern", "record", None)?
        .vertex("pattern.name", "primitive", None)?
        .vertex("pattern.events", "list", None)?
        // The events list's item type points back to a midi_event record.
        // We declare midi_event inline here so the schema is self-contained.
        .vertex("midi_event", "record", None)?
        .vertex("midi_event.start_tick", "primitive", None)?
        .vertex("midi_event.duration_ticks", "primitive", None)?
        .vertex("midi_event.pitch", "primitive", None)?
        .vertex("midi_event.velocity", "primitive", None)?
        .vertex("midi_event.channel", "primitive", None)?
        // Pattern prop edges.
        .edge("pattern", "pattern.name", "prop", Some("name"))?
        .edge("pattern", "pattern.events", "prop", Some("events"))?
        // Events list → midi_event item.
        .edge("pattern.events", "midi_event", "item", Some("item"))?
        // MidiEvent prop edges (same as in midi_event_schema, replicated for
        // the self-contained presentation).
        .edge(
            "midi_event",
            "midi_event.start_tick",
            "prop",
            Some("start_tick"),
        )?
        .edge(
            "midi_event",
            "midi_event.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge("midi_event", "midi_event.pitch", "prop", Some("pitch"))?
        .edge(
            "midi_event",
            "midi_event.velocity",
            "prop",
            Some("velocity"),
        )?
        .edge("midi_event", "midi_event.channel", "prop", Some("channel"))?
        .build()
}

/// `Voice` schema. Embeds a `pattern` via a `type` edge.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn voice_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_protocol();
    // Build on top of pattern_schema's vertices to keep referential
    // integrity. We replicate the pattern shape here rather than depending
    // on a separate Schema; each schema is self-contained.
    let mut b = SchemaBuilder::new(&protocol)
        .vertex("voice", "record", None)?
        .vertex("voice.name", "primitive", None)?
        .vertex("voice.pattern", "primitive", None)?
        .vertex("voice.channel", "primitive", None)?
        .vertex("voice.role", "primitive", None)?
        // Reference `pattern` as the type of the voice.pattern field.
        .vertex("pattern", "record", None)?;
    b = b
        .edge("voice", "voice.name", "prop", Some("name"))?
        .edge("voice", "voice.pattern", "prop", Some("pattern"))?
        .edge("voice", "voice.channel", "prop", Some("channel"))?
        .edge("voice", "voice.role", "prop", Some("role"))?
        .edge("voice.pattern", "pattern", "type", Some("pattern_type"))?;
    b.build()
}

/// `Section` schema. Holds a list of `voice` plus span metadata.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn section_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_protocol();
    SchemaBuilder::new(&protocol)
        .vertex("section", "record", None)?
        .vertex("section.name", "primitive", None)?
        .vertex("section.start_tick", "primitive", None)?
        .vertex("section.duration_ticks", "primitive", None)?
        .vertex("section.voices", "list", None)?
        .vertex("voice", "record", None)?
        .edge("section", "section.name", "prop", Some("name"))?
        .edge("section", "section.start_tick", "prop", Some("start_tick"))?
        .edge(
            "section",
            "section.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge("section", "section.voices", "prop", Some("voices"))?
        .edge("section.voices", "voice", "item", Some("item"))?
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_event_schema_builds_with_five_primitive_fields() {
        let s = midi_event_schema().unwrap();
        assert_eq!(s.vertices.len(), 6); // 1 record + 5 primitive fields
        // 5 prop edges.
        assert_eq!(s.edges.len(), 5);
        for field in [
            "midi_event.start_tick",
            "midi_event.duration_ticks",
            "midi_event.pitch",
            "midi_event.velocity",
            "midi_event.channel",
        ] {
            assert!(s.vertices.contains_key(field), "missing {field}");
        }
    }

    #[test]
    fn pattern_schema_has_event_list_and_recursion_into_midi_event() {
        let s = pattern_schema().unwrap();
        // 3 pattern vertices + 6 midi_event vertices = 9.
        assert_eq!(s.vertices.len(), 9);
        // 2 pattern.* prop + 1 events item + 5 midi_event.* prop = 8.
        assert_eq!(s.edges.len(), 8);
        // The list-item edge should exist.
        let item_edge_count = s
            .edges
            .keys()
            .filter(|e| {
                let kind: &str = e.kind.as_ref();
                let src: &str = e.src.as_ref();
                let tgt: &str = e.tgt.as_ref();
                kind == "item" && src == "pattern.events" && tgt == "midi_event"
            })
            .count();
        assert_eq!(item_edge_count, 1);
    }

    #[test]
    fn voice_schema_references_pattern_via_type_edge() {
        let s = voice_schema().unwrap();
        let type_edge_count = s
            .edges
            .keys()
            .filter(|e| {
                let kind: &str = e.kind.as_ref();
                let src: &str = e.src.as_ref();
                let tgt: &str = e.tgt.as_ref();
                kind == "type" && src == "voice.pattern" && tgt == "pattern"
            })
            .count();
        assert_eq!(type_edge_count, 1);
    }

    #[test]
    fn section_schema_has_voices_list_with_item_edge() {
        let s = section_schema().unwrap();
        let item_edge_count = s
            .edges
            .keys()
            .filter(|e| {
                let kind: &str = e.kind.as_ref();
                let src: &str = e.src.as_ref();
                let tgt: &str = e.tgt.as_ref();
                kind == "item" && src == "section.voices" && tgt == "voice"
            })
            .count();
        assert_eq!(item_edge_count, 1);
    }

    #[test]
    fn neume_target_schemas_use_distinct_vertex_namespaces() {
        let m = midi_event_schema().unwrap();
        let p = pattern_schema().unwrap();
        let v = voice_schema().unwrap();
        let sec = section_schema().unwrap();
        // Each schema's primary record-name prefixes its own vertices.
        let primary_prefixes = [
            (&m, &["midi_event"][..]),
            (&p, &["pattern", "midi_event"][..]),
            (&v, &["voice", "pattern"][..]),
            (&sec, &["section", "voice"][..]),
        ];
        for (schema, expected_prefixes) in &primary_prefixes {
            for v_id in schema.vertices.keys() {
                let v_str: &str = v_id.as_ref();
                let matches = expected_prefixes
                    .iter()
                    .any(|p| v_str == *p || v_str.starts_with(&format!("{p}.")));
                assert!(
                    matches,
                    "vertex {v_str:?} doesn't match any expected prefix in {expected_prefixes:?}"
                );
            }
        }
    }
}
