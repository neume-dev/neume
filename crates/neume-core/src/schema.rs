//! `panproto-schema::Schema` declarations for every neume-core
//! data type.
//!
//! Each Rust carrier in this crate has a parallel `Schema` here so
//! values can flow through `panproto-lens`, `panproto-mig`, and
//! `panproto-vcs` pipelines without ad-hoc serialisation. The
//! Schemas reflect the structural shape of the Rust types: vertex
//! kinds mirror the type name, edges mirror the field relations.
//!
//! ## Naming convention
//!
//! For every type `T` in `neume-core`, this module exposes
//! `t_schema() -> Schema` (snake-cased) constructing the Schema by
//! hand. The Protocol is `neume_core` (open: `obj_kinds` and
//! `edge_rules` empty); the construction here is the discipline.
//!
//! ## Why hand-written
//!
//! Panproto represents Theories and Schemas as runtime data rather
//! than generating these carrier declarations with a proc macro.
//! The Rust carriers stay efficient
//! pure-Rust values; the panproto Schemas are the parallel
//! categorical representation that gives them mathematical
//! pipeline interoperability.

use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

/// The canonical `neume_core` Protocol shared by every Schema in
/// this module. Open at the protocol level: kind discipline lives
/// in the per-type constructors.
#[must_use]
pub fn neume_core_protocol() -> Protocol {
    Protocol {
        name: "neume_core".into(),
        schema_theory: "ThNeumeCore".into(),
        instance_theory: "ThNeumeCoreInstance".into(),
        ..Protocol::default()
    }
}

// ────────────────────────────────────────────────────────────────────
// Events
// ────────────────────────────────────────────────────────────────────

/// `MidiEvent` Schema:
///
/// * `midi_event` (record)
/// * `midi_event.start_tick` (primitive integer)
/// * `midi_event.duration_ticks` (primitive integer)
/// * `midi_event.pitch` (primitive integer)
/// * `midi_event.velocity` (primitive integer)
/// * `midi_event.channel` (primitive integer)
///
/// # Errors
///
/// Returns [`SchemaError`] if the builder's validation rejects any
/// construction step (should not happen).
pub fn midi_event_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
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

/// `DegreeEvent` Schema, parallel to [`midi_event_schema`] with a signed
/// tuning-relative `degree` in place of concrete MIDI `pitch`.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn degree_event_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("degree_event", "record", None)?
        .vertex("degree_event.start_tick", "primitive", None)?
        .vertex("degree_event.duration_ticks", "primitive", None)?
        .vertex("degree_event.degree", "primitive", None)?
        .vertex("degree_event.velocity", "primitive", None)?
        .vertex("degree_event.channel", "primitive", None)?
        .edge(
            "degree_event",
            "degree_event.start_tick",
            "prop",
            Some("start_tick"),
        )?
        .edge(
            "degree_event",
            "degree_event.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge(
            "degree_event",
            "degree_event.degree",
            "prop",
            Some("degree"),
        )?
        .edge(
            "degree_event",
            "degree_event.velocity",
            "prop",
            Some("velocity"),
        )?
        .edge(
            "degree_event",
            "degree_event.channel",
            "prop",
            Some("channel"),
        )?
        .build()
}

/// `PitchBendEvent` Schema:
///
/// * `pitch_bend_event` (record)
/// * `pitch_bend_event.start_tick`, `.duration_ticks`, `.value`,
///   `.channel` (primitives)
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn pitch_bend_event_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("pitch_bend_event", "record", None)?
        .vertex("pitch_bend_event.start_tick", "primitive", None)?
        .vertex("pitch_bend_event.duration_ticks", "primitive", None)?
        .vertex("pitch_bend_event.value", "primitive", None)?
        .vertex("pitch_bend_event.channel", "primitive", None)?
        .edge(
            "pitch_bend_event",
            "pitch_bend_event.start_tick",
            "prop",
            Some("start_tick"),
        )?
        .edge(
            "pitch_bend_event",
            "pitch_bend_event.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge(
            "pitch_bend_event",
            "pitch_bend_event.value",
            "prop",
            Some("value"),
        )?
        .edge(
            "pitch_bend_event",
            "pitch_bend_event.channel",
            "prop",
            Some("channel"),
        )?
        .build()
}

/// `AnnotatedMidiEvent` Schema: `MidiEvent` + optional decoration +
/// optional sample-bank reference + optional bend stream.
///
/// Field cross-references resolved at the schema-graph level via
/// `type` edges pointing at the referenced types' root vertices
/// (`midi_event`, `event_decoration`, `sample_bank_ref`,
/// `pitch_bend_event`). The referenced roots are declared in this
/// Schema as placeholder records so the cross-references validate
/// inside one builder pass; the full per-type Schemas live at their
/// own `*_schema()` factories.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn annotated_midi_event_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("annotated_midi_event", "record", None)?
        .vertex("annotated_midi_event.event", "primitive", None)?
        .vertex("annotated_midi_event.decoration", "primitive", None)?
        .vertex("annotated_midi_event.sample", "primitive", None)?
        .vertex("annotated_midi_event.bends", "primitive", None)?
        // Cross-reference placeholders.
        .vertex("midi_event", "record", None)?
        .vertex("event_decoration", "record", None)?
        .vertex("sample_bank_ref", "record", None)?
        .vertex("pitch_bend_event", "record", None)?
        .edge(
            "annotated_midi_event",
            "annotated_midi_event.event",
            "prop",
            Some("event"),
        )?
        .edge(
            "annotated_midi_event.event",
            "midi_event",
            "type",
            Some("event_type"),
        )?
        .edge(
            "annotated_midi_event",
            "annotated_midi_event.decoration",
            "prop",
            Some("decoration"),
        )?
        .edge(
            "annotated_midi_event.decoration",
            "event_decoration",
            "type",
            Some("decoration_type"),
        )?
        .edge(
            "annotated_midi_event",
            "annotated_midi_event.sample",
            "prop",
            Some("sample"),
        )?
        .edge(
            "annotated_midi_event.sample",
            "sample_bank_ref",
            "type",
            Some("sample_type"),
        )?
        .edge(
            "annotated_midi_event",
            "annotated_midi_event.bends",
            "prop",
            Some("bends"),
        )?
        .edge(
            "annotated_midi_event.bends",
            "pitch_bend_event",
            "type",
            Some("element_type"),
        )?
        .build()
}

// ────────────────────────────────────────────────────────────────────
// Pattern / Voice / Section / Composition / Album
// ────────────────────────────────────────────────────────────────────

/// `Pattern<E>` Schema:
///
/// * `pattern` (record)
/// * `pattern.events` (primitive list: the event sequence)
/// * `pattern.name` (primitive string)
///
/// The element type `E` is left polymorphic at the schema level;
/// the bridge between this Schema and a concrete event-type schema
/// is the consumer's responsibility (typically via a `panproto-mig`
/// migration that substitutes `MidiEvent`'s Schema in).
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn pattern_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("pattern", "record", None)?
        .vertex("pattern.events", "primitive", None)?
        .vertex("pattern.name", "primitive", None)?
        .edge("pattern", "pattern.events", "prop", Some("events"))?
        .edge("pattern", "pattern.name", "prop", Some("name"))?
        .build()
}

/// `Voice<E>` Schema:
///
/// * `voice` (record)
/// * `voice.name` (primitive string)
/// * `voice.pattern` (primitive: pattern reference)
/// * `voice.channel`, `voice.role` (primitives)
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn voice_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("voice", "record", None)?
        .vertex("voice.name", "primitive", None)?
        .vertex("voice.pattern", "primitive", None)?
        .vertex("voice.channel", "primitive", None)?
        .vertex("voice.role", "primitive", None)?
        .vertex("pattern", "record", None)?
        .edge("voice", "voice.name", "prop", Some("name"))?
        .edge("voice", "voice.pattern", "prop", Some("pattern"))?
        .edge("voice.pattern", "pattern", "type", Some("pattern_type"))?
        .edge("voice", "voice.channel", "prop", Some("channel"))?
        .edge("voice", "voice.role", "prop", Some("role"))?
        .build()
}

/// `Section<E>` Schema:
///
/// * `section` (record)
/// * `section.name`, `.start_tick`, `.duration_ticks`, `.voices`,
///   `.metadata` (primitives or composite references)
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn section_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("section", "record", None)?
        .vertex("section.name", "primitive", None)?
        .vertex("section.start_tick", "primitive", None)?
        .vertex("section.duration_ticks", "primitive", None)?
        .vertex("section.voices", "primitive", None)?
        .vertex("section.metadata", "primitive", None)?
        .vertex("voice", "record", None)?
        .vertex("section_metadata", "record", None)?
        .edge("section", "section.name", "prop", Some("name"))?
        .edge("section", "section.start_tick", "prop", Some("start_tick"))?
        .edge(
            "section",
            "section.duration_ticks",
            "prop",
            Some("duration_ticks"),
        )?
        .edge("section", "section.voices", "prop", Some("voices"))?
        .edge("section.voices", "voice", "type", Some("element_type"))?
        .edge("section", "section.metadata", "prop", Some("metadata"))?
        .edge(
            "section.metadata",
            "section_metadata",
            "type",
            Some("metadata_type"),
        )?
        .build()
}

/// `Composition<E>` Schema:
///
/// * `composition` (record)
/// * `.title`, `.bpm`, `.meter`, `.sections`, `.timeline`, `.metadata`
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn composition_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("composition", "record", None)?
        .vertex("composition.title", "primitive", None)?
        .vertex("composition.bpm", "primitive", None)?
        .vertex("composition.meter", "primitive", None)?
        .vertex("composition.sections", "primitive", None)?
        .vertex("composition.timeline", "primitive", None)?
        .vertex("composition.metadata", "primitive", None)?
        .vertex("section", "record", None)?
        .vertex("timeline_meter", "record", None)?
        .vertex("section_metadata", "record", None)?
        .edge("composition", "composition.title", "prop", Some("title"))?
        .edge("composition", "composition.bpm", "prop", Some("bpm"))?
        .edge("composition", "composition.meter", "prop", Some("meter"))?
        .edge(
            "composition",
            "composition.sections",
            "prop",
            Some("sections"),
        )?
        .edge(
            "composition.sections",
            "section",
            "type",
            Some("element_type"),
        )?
        .edge(
            "composition",
            "composition.timeline",
            "prop",
            Some("timeline"),
        )?
        .edge(
            "composition.timeline",
            "timeline_meter",
            "type",
            Some("timeline_type"),
        )?
        .edge(
            "composition",
            "composition.metadata",
            "prop",
            Some("metadata"),
        )?
        .edge(
            "composition.metadata",
            "section_metadata",
            "type",
            Some("metadata_type"),
        )?
        .build()
}

/// `Album<E>` Schema:
///
/// * `album` (record): title, list of compositions.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn album_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("album", "record", None)?
        .vertex("album.title", "primitive", None)?
        .vertex("album.compositions", "primitive", None)?
        .vertex("composition", "record", None)?
        .edge("album", "album.title", "prop", Some("title"))?
        .edge("album", "album.compositions", "prop", Some("compositions"))?
        .edge(
            "album.compositions",
            "composition",
            "type",
            Some("element_type"),
        )?
        .build()
}

// ────────────────────────────────────────────────────────────────────
// Structural schemas (R8 extensions)
// ────────────────────────────────────────────────────────────────────

/// `TimelineMeter` Schema:
///
/// * `timeline_meter` (record)
/// * `timeline_meter.segments`: list of `timeline_segment`
/// * `timeline_segment` (record) with range start/end, meter
///   numerator/denominator, bpm.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn timeline_meter_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("timeline_meter", "record", None)?
        .vertex("timeline_meter.segments", "primitive", None)?
        .vertex("timeline_segment", "record", None)?
        .vertex("timeline_segment.range_start", "primitive", None)?
        .vertex("timeline_segment.range_end", "primitive", None)?
        .vertex("timeline_segment.meter_num", "primitive", None)?
        .vertex("timeline_segment.meter_den", "primitive", None)?
        .vertex("timeline_segment.bpm", "primitive", None)?
        .edge(
            "timeline_meter",
            "timeline_meter.segments",
            "prop",
            Some("segments"),
        )?
        .edge(
            "timeline_meter.segments",
            "timeline_segment",
            "type",
            Some("element_type"),
        )?
        .edge(
            "timeline_segment",
            "timeline_segment.range_start",
            "prop",
            Some("range_start"),
        )?
        .edge(
            "timeline_segment",
            "timeline_segment.range_end",
            "prop",
            Some("range_end"),
        )?
        .edge(
            "timeline_segment",
            "timeline_segment.meter_num",
            "prop",
            Some("meter_num"),
        )?
        .edge(
            "timeline_segment",
            "timeline_segment.meter_den",
            "prop",
            Some("meter_den"),
        )?
        .edge(
            "timeline_segment",
            "timeline_segment.bpm",
            "prop",
            Some("bpm"),
        )?
        .build()
}

/// `Side` Schema: enum of `Start` / `End` (slur endpoints).
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn side_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("side", "record", None)?
        .vertex("side.start", "enum_variant", None)?
        .vertex("side.end", "enum_variant", None)?
        .edge("side", "side.start", "variant", Some("start"))?
        .edge("side", "side.end", "variant", Some("end"))?
        .build()
}

/// `Articulation` Schema: CMN variants plus a named ornament reference.
///
/// Variants: `accent`, `marcato`, `staccato`, `tenuto`, `tie`,
/// `slur` (carries `side`), `grace` (carries `pitch`), `trill`,
/// `turn`, `mordent`, `fermata`, `glissando`, and `ornament` (carrying
/// a registry family and ordered numeric parameters).
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn articulation_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("articulation", "record", None)?
        .vertex("articulation.accent", "enum_variant", None)?
        .vertex("articulation.marcato", "enum_variant", None)?
        .vertex("articulation.staccato", "enum_variant", None)?
        .vertex("articulation.tenuto", "enum_variant", None)?
        .vertex("articulation.tie", "enum_variant", None)?
        .vertex("articulation.slur", "enum_variant", None)?
        .vertex("articulation.slur.side", "primitive", None)?
        .vertex("articulation.grace", "enum_variant", None)?
        .vertex("articulation.grace.pitch", "primitive", None)?
        .vertex("articulation.trill", "enum_variant", None)?
        .vertex("articulation.turn", "enum_variant", None)?
        .vertex("articulation.mordent", "enum_variant", None)?
        .vertex("articulation.fermata", "enum_variant", None)?
        .vertex("articulation.glissando", "enum_variant", None)?
        .vertex("articulation.ornament", "enum_variant", None)?
        .vertex("articulation.ornament.family", "primitive", None)?
        .vertex("articulation.ornament.params", "primitive", None)?
        .edge(
            "articulation",
            "articulation.accent",
            "variant",
            Some("accent"),
        )?
        .edge(
            "articulation",
            "articulation.marcato",
            "variant",
            Some("marcato"),
        )?
        .edge(
            "articulation",
            "articulation.staccato",
            "variant",
            Some("staccato"),
        )?
        .edge(
            "articulation",
            "articulation.tenuto",
            "variant",
            Some("tenuto"),
        )?
        .edge("articulation", "articulation.tie", "variant", Some("tie"))?
        .edge("articulation", "articulation.slur", "variant", Some("slur"))?
        .edge(
            "articulation.slur",
            "articulation.slur.side",
            "prop",
            Some("side"),
        )?
        .edge(
            "articulation",
            "articulation.grace",
            "variant",
            Some("grace"),
        )?
        .edge(
            "articulation.grace",
            "articulation.grace.pitch",
            "prop",
            Some("pitch"),
        )?
        .edge(
            "articulation",
            "articulation.trill",
            "variant",
            Some("trill"),
        )?
        .edge("articulation", "articulation.turn", "variant", Some("turn"))?
        .edge(
            "articulation",
            "articulation.mordent",
            "variant",
            Some("mordent"),
        )?
        .edge(
            "articulation",
            "articulation.fermata",
            "variant",
            Some("fermata"),
        )?
        .edge(
            "articulation",
            "articulation.glissando",
            "variant",
            Some("glissando"),
        )?
        .edge(
            "articulation",
            "articulation.ornament",
            "variant",
            Some("ornament"),
        )?
        .edge(
            "articulation.ornament",
            "articulation.ornament.family",
            "prop",
            Some("family"),
        )?
        .edge(
            "articulation.ornament",
            "articulation.ornament.params",
            "prop",
            Some("params"),
        )?
        .build()
}

/// `EventDecoration` Schema: list of articulations + optional
/// notation hint.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn event_decoration_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("event_decoration", "record", None)?
        .vertex("event_decoration.articulations", "primitive", None)?
        .vertex("event_decoration.notation", "primitive", None)?
        .vertex("articulation", "record", None)?
        .vertex("notation_hint", "record", None)?
        .vertex("notation_hint.source", "primitive", None)?
        .vertex("notation_hint.payload", "primitive", None)?
        .edge(
            "event_decoration",
            "event_decoration.articulations",
            "prop",
            Some("articulations"),
        )?
        .edge(
            "event_decoration",
            "event_decoration.notation",
            "prop",
            Some("notation"),
        )?
        .edge(
            "event_decoration.articulations",
            "articulation",
            "type",
            Some("element_type"),
        )?
        .edge(
            "event_decoration.notation",
            "notation_hint",
            "type",
            Some("element_type"),
        )?
        .edge(
            "notation_hint",
            "notation_hint.source",
            "prop",
            Some("source"),
        )?
        .edge(
            "notation_hint",
            "notation_hint.payload",
            "prop",
            Some("payload"),
        )?
        .build()
}

/// `Direction` Schema: enum of `Crescendo` / `Decrescendo` (hairpin
/// directions).
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn direction_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("direction", "record", None)?
        .vertex("direction.crescendo", "enum_variant", None)?
        .vertex("direction.decrescendo", "enum_variant", None)?
        .edge(
            "direction",
            "direction.crescendo",
            "variant",
            Some("crescendo"),
        )?
        .edge(
            "direction",
            "direction.decrescendo",
            "variant",
            Some("decrescendo"),
        )?
        .build()
}

/// `Dynamic` Schema: enum of the 9 dynamic-mark variants.
///
/// Discrete levels: `pianissimo`, `piano`, `mezzo_piano`,
/// `mezzo_forte`, `forte`, `fortissimo`, `fortississimo`.
/// Gradient transitions: `hairpin_start` (carries `direction`),
/// `hairpin_end`.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn dynamic_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("dynamic", "record", None)?
        .vertex("dynamic.pianissimo", "enum_variant", None)?
        .vertex("dynamic.piano", "enum_variant", None)?
        .vertex("dynamic.mezzo_piano", "enum_variant", None)?
        .vertex("dynamic.mezzo_forte", "enum_variant", None)?
        .vertex("dynamic.forte", "enum_variant", None)?
        .vertex("dynamic.fortissimo", "enum_variant", None)?
        .vertex("dynamic.fortississimo", "enum_variant", None)?
        .vertex("dynamic.hairpin_start", "enum_variant", None)?
        .vertex("dynamic.hairpin_start.direction", "primitive", None)?
        .vertex("dynamic.hairpin_end", "enum_variant", None)?
        .edge(
            "dynamic",
            "dynamic.pianissimo",
            "variant",
            Some("pianissimo"),
        )?
        .edge("dynamic", "dynamic.piano", "variant", Some("piano"))?
        .edge(
            "dynamic",
            "dynamic.mezzo_piano",
            "variant",
            Some("mezzo_piano"),
        )?
        .edge(
            "dynamic",
            "dynamic.mezzo_forte",
            "variant",
            Some("mezzo_forte"),
        )?
        .edge("dynamic", "dynamic.forte", "variant", Some("forte"))?
        .edge(
            "dynamic",
            "dynamic.fortissimo",
            "variant",
            Some("fortissimo"),
        )?
        .edge(
            "dynamic",
            "dynamic.fortississimo",
            "variant",
            Some("fortississimo"),
        )?
        .edge(
            "dynamic",
            "dynamic.hairpin_start",
            "variant",
            Some("hairpin_start"),
        )?
        .edge(
            "dynamic.hairpin_start",
            "dynamic.hairpin_start.direction",
            "prop",
            Some("direction"),
        )?
        .edge(
            "dynamic",
            "dynamic.hairpin_end",
            "variant",
            Some("hairpin_end"),
        )?
        .build()
}

/// `DynamicTimeline` Schema: list of dynamic marks.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn dynamic_timeline_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("dynamic_timeline", "record", None)?
        .vertex("dynamic_timeline.marks", "primitive", None)?
        .vertex("dynamic_mark", "record", None)?
        .vertex("dynamic_mark.tick", "primitive", None)?
        .vertex("dynamic_mark.dynamic", "primitive", None)?
        .vertex("dynamic", "record", None)?
        .edge(
            "dynamic_timeline",
            "dynamic_timeline.marks",
            "prop",
            Some("marks"),
        )?
        .edge(
            "dynamic_timeline.marks",
            "dynamic_mark",
            "type",
            Some("element_type"),
        )?
        .edge("dynamic_mark", "dynamic_mark.tick", "prop", Some("tick"))?
        .edge(
            "dynamic_mark",
            "dynamic_mark.dynamic",
            "prop",
            Some("dynamic"),
        )?
        .edge(
            "dynamic_mark.dynamic",
            "dynamic",
            "type",
            Some("dynamic_type"),
        )?
        .build()
}

/// `SampleBankRef` Schema: bank + name + optional index.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn sample_bank_ref_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("sample_bank_ref", "record", None)?
        .vertex("sample_bank_ref.bank", "primitive", None)?
        .vertex("sample_bank_ref.name", "primitive", None)?
        .vertex("sample_bank_ref.index", "primitive", None)?
        .edge(
            "sample_bank_ref",
            "sample_bank_ref.bank",
            "prop",
            Some("bank"),
        )?
        .edge(
            "sample_bank_ref",
            "sample_bank_ref.name",
            "prop",
            Some("name"),
        )?
        .edge(
            "sample_bank_ref",
            "sample_bank_ref.index",
            "prop",
            Some("index"),
        )?
        .build()
}

/// `SectionMetadata` Schema: title / subtitle / composer / performer
/// / instrument hint / copyright / free-form extras.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn section_metadata_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("section_metadata", "record", None)?
        .vertex("section_metadata.title", "primitive", None)?
        .vertex("section_metadata.subtitle", "primitive", None)?
        .vertex("section_metadata.composer", "primitive", None)?
        .vertex("section_metadata.performer", "primitive", None)?
        .vertex("section_metadata.instrument_hint", "primitive", None)?
        .vertex("section_metadata.copyright", "primitive", None)?
        .vertex("section_metadata.extra", "primitive", None)?
        .edge(
            "section_metadata",
            "section_metadata.title",
            "prop",
            Some("title"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.subtitle",
            "prop",
            Some("subtitle"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.composer",
            "prop",
            Some("composer"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.performer",
            "prop",
            Some("performer"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.instrument_hint",
            "prop",
            Some("instrument_hint"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.copyright",
            "prop",
            Some("copyright"),
        )?
        .edge(
            "section_metadata",
            "section_metadata.extra",
            "prop",
            Some("extra"),
        )?
        .build()
}

/// `TimePattern<E>` Schema: tagged-union of finite-pattern and
/// stream-coalgebra constructors.
///
/// # Errors
///
/// As [`midi_event_schema`].
pub fn time_pattern_schema() -> Result<Schema, SchemaError> {
    let proto = neume_core_protocol();
    SchemaBuilder::new(&proto)
        .vertex("time_pattern", "record", None)?
        .vertex("time_pattern.finite", "enum_variant", None)?
        .vertex("time_pattern.stream", "enum_variant", None)?
        .vertex("time_pattern.finite.pattern", "primitive", None)?
        .vertex("time_pattern.stream.query", "primitive", None)?
        .edge(
            "time_pattern",
            "time_pattern.finite",
            "variant",
            Some("finite"),
        )?
        .edge(
            "time_pattern",
            "time_pattern.stream",
            "variant",
            Some("stream"),
        )?
        .edge(
            "time_pattern.finite",
            "time_pattern.finite.pattern",
            "prop",
            Some("pattern"),
        )?
        .edge(
            "time_pattern.stream",
            "time_pattern.stream.query",
            "prop",
            Some("query"),
        )?
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every schema constructor must succeed on a default invocation.
    /// The hand-coded structure cannot fail validation by construction;
    /// this is the regression check.
    #[test]
    fn every_neume_core_schema_constructs_without_error() {
        midi_event_schema().expect("midi_event");
        degree_event_schema().expect("degree_event");
        pitch_bend_event_schema().expect("pitch_bend_event");
        annotated_midi_event_schema().expect("annotated_midi_event");
        pattern_schema().expect("pattern");
        voice_schema().expect("voice");
        section_schema().expect("section");
        composition_schema().expect("composition");
        album_schema().expect("album");
        timeline_meter_schema().expect("timeline_meter");
        side_schema().expect("side");
        articulation_schema().expect("articulation");
        event_decoration_schema().expect("event_decoration");
        direction_schema().expect("direction");
        dynamic_schema().expect("dynamic");
        dynamic_timeline_schema().expect("dynamic_timeline");
        sample_bank_ref_schema().expect("sample_bank_ref");
        section_metadata_schema().expect("section_metadata");
        time_pattern_schema().expect("time_pattern");
    }

    /// The common `neume_core` Protocol has stable name + theory ids
    /// so schema cross-references remain valid across crate versions.
    #[test]
    fn neume_core_protocol_has_canonical_identifiers() {
        let p = neume_core_protocol();
        assert_eq!(&*p.name, "neume_core");
        assert_eq!(&*p.schema_theory, "ThNeumeCore");
        assert_eq!(&*p.instance_theory, "ThNeumeCoreInstance");
    }

    /// Each event-typed schema exposes the expected root kind.
    #[test]
    fn root_vertex_kinds_match_type_names() {
        for (name, schema) in [
            ("midi_event", midi_event_schema().unwrap()),
            ("degree_event", degree_event_schema().unwrap()),
            ("pitch_bend_event", pitch_bend_event_schema().unwrap()),
            (
                "annotated_midi_event",
                annotated_midi_event_schema().unwrap(),
            ),
            ("pattern", pattern_schema().unwrap()),
            ("voice", voice_schema().unwrap()),
            ("section", section_schema().unwrap()),
            ("composition", composition_schema().unwrap()),
            ("album", album_schema().unwrap()),
            ("timeline_meter", timeline_meter_schema().unwrap()),
            ("event_decoration", event_decoration_schema().unwrap()),
            ("dynamic_timeline", dynamic_timeline_schema().unwrap()),
            ("sample_bank_ref", sample_bank_ref_schema().unwrap()),
            ("section_metadata", section_metadata_schema().unwrap()),
            ("time_pattern", time_pattern_schema().unwrap()),
        ] {
            let found = schema.vertices.values().any(|v| {
                let k: &str = v.kind.as_ref();
                let id: &str = v.id.as_ref();
                id == name && (k == "record" || k == "enum_variant")
            });
            assert!(found, "schema `{name}` missing root vertex");
        }
    }

    /// Each schema's edge set is non-empty (every type has at least
    /// one property).
    #[test]
    fn every_schema_has_at_least_one_edge() {
        for schema in [
            midi_event_schema().unwrap(),
            degree_event_schema().unwrap(),
            pitch_bend_event_schema().unwrap(),
            annotated_midi_event_schema().unwrap(),
            pattern_schema().unwrap(),
            voice_schema().unwrap(),
            section_schema().unwrap(),
            composition_schema().unwrap(),
            album_schema().unwrap(),
            timeline_meter_schema().unwrap(),
            event_decoration_schema().unwrap(),
            dynamic_timeline_schema().unwrap(),
            sample_bank_ref_schema().unwrap(),
            section_metadata_schema().unwrap(),
            time_pattern_schema().unwrap(),
        ] {
            assert!(!schema.edges.is_empty());
        }
    }

    /// Articulation schema enumerates every Rust variant.
    #[test]
    fn articulation_schema_enumerates_every_carrier_variant() {
        let schema = articulation_schema().unwrap();
        for variant in [
            "articulation.accent",
            "articulation.marcato",
            "articulation.staccato",
            "articulation.tenuto",
            "articulation.tie",
            "articulation.slur",
            "articulation.grace",
            "articulation.trill",
            "articulation.turn",
            "articulation.mordent",
            "articulation.fermata",
            "articulation.glissando",
            "articulation.ornament",
        ] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    let k: &str = v.kind.as_ref();
                    id == variant && k == "enum_variant"
                }),
                "articulation schema missing variant `{variant}`"
            );
        }
    }

    /// Dynamic schema enumerates every Rust variant.
    #[test]
    fn dynamic_schema_enumerates_every_carrier_variant() {
        let schema = dynamic_schema().unwrap();
        for variant in [
            "dynamic.pianissimo",
            "dynamic.piano",
            "dynamic.mezzo_piano",
            "dynamic.mezzo_forte",
            "dynamic.forte",
            "dynamic.fortissimo",
            "dynamic.fortississimo",
            "dynamic.hairpin_start",
            "dynamic.hairpin_end",
        ] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    let k: &str = v.kind.as_ref();
                    id == variant && k == "enum_variant"
                }),
                "dynamic schema missing variant `{variant}`"
            );
        }
    }

    /// Side schema enumerates its two variants.
    #[test]
    fn side_schema_enumerates_start_and_end() {
        let schema = side_schema().unwrap();
        for variant in ["side.start", "side.end"] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    id == variant
                }),
                "side schema missing variant `{variant}`"
            );
        }
    }

    /// Direction schema enumerates its two variants.
    #[test]
    fn direction_schema_enumerates_crescendo_and_decrescendo() {
        let schema = direction_schema().unwrap();
        for variant in ["direction.crescendo", "direction.decrescendo"] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    id == variant
                }),
                "direction schema missing variant `{variant}`"
            );
        }
    }

    /// `annotated_midi_event`'s field vertices have `type` edges to
    /// every referenced sub-Schema's root.
    #[test]
    fn annotated_midi_event_cross_references_every_sub_schema() {
        let schema = annotated_midi_event_schema().unwrap();
        let expected_type_edges: &[(&str, &str)] = &[
            ("annotated_midi_event.event", "midi_event"),
            ("annotated_midi_event.decoration", "event_decoration"),
            ("annotated_midi_event.sample", "sample_bank_ref"),
            ("annotated_midi_event.bends", "pitch_bend_event"),
        ];
        for (src, tgt) in expected_type_edges {
            let found = schema.edges.keys().any(|e| {
                let kind: &str = e.kind.as_ref();
                let s: &str = e.src.as_ref();
                let t: &str = e.tgt.as_ref();
                kind == "type" && s == *src && t == *tgt
            });
            assert!(found, "missing type-edge {src} → {tgt}");
        }
    }

    /// `voice.pattern` cross-references the `pattern` Schema root.
    #[test]
    fn voice_cross_references_pattern() {
        let schema = voice_schema().unwrap();
        let found = schema.edges.keys().any(|e| {
            let kind: &str = e.kind.as_ref();
            let s: &str = e.src.as_ref();
            let t: &str = e.tgt.as_ref();
            kind == "type" && s == "voice.pattern" && t == "pattern"
        });
        assert!(found, "voice.pattern lacks type-edge to pattern");
    }

    /// `section` cross-references `voice` (element type) and
    /// `section_metadata`.
    #[test]
    fn section_cross_references_voice_and_metadata() {
        let schema = section_schema().unwrap();
        let pairs: &[(&str, &str)] = &[
            ("section.voices", "voice"),
            ("section.metadata", "section_metadata"),
        ];
        for (src, tgt) in pairs {
            let found = schema.edges.keys().any(|e| {
                let kind: &str = e.kind.as_ref();
                let s: &str = e.src.as_ref();
                let t: &str = e.tgt.as_ref();
                kind == "type" && s == *src && t == *tgt
            });
            assert!(found, "section schema missing type-edge {src} → {tgt}");
        }
    }

    /// `composition` cross-references `section`, `timeline_meter`,
    /// `section_metadata`.
    #[test]
    fn composition_cross_references_section_timeline_and_metadata() {
        let schema = composition_schema().unwrap();
        let pairs: &[(&str, &str)] = &[
            ("composition.sections", "section"),
            ("composition.timeline", "timeline_meter"),
            ("composition.metadata", "section_metadata"),
        ];
        for (src, tgt) in pairs {
            let found = schema.edges.keys().any(|e| {
                let kind: &str = e.kind.as_ref();
                let s: &str = e.src.as_ref();
                let t: &str = e.tgt.as_ref();
                kind == "type" && s == *src && t == *tgt
            });
            assert!(found, "composition schema missing type-edge {src} → {tgt}");
        }
    }

    /// `album.compositions` cross-references `composition`.
    #[test]
    fn album_cross_references_composition() {
        let schema = album_schema().unwrap();
        let found = schema.edges.keys().any(|e| {
            let kind: &str = e.kind.as_ref();
            let s: &str = e.src.as_ref();
            let t: &str = e.tgt.as_ref();
            kind == "type" && s == "album.compositions" && t == "composition"
        });
        assert!(found, "album.compositions lacks type-edge to composition");
    }

    /// Composition schema covers every field of the Rust carrier.
    #[test]
    fn composition_schema_includes_every_carrier_field() {
        let schema = composition_schema().unwrap();
        for field in [
            "composition.title",
            "composition.bpm",
            "composition.meter",
            "composition.sections",
            "composition.timeline",
            "composition.metadata",
        ] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    id == field
                }),
                "composition schema missing field vertex `{field}`"
            );
        }
    }
}
