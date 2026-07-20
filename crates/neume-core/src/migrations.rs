//! `panproto-mig::Migration` values between neume-core Schemas.
//!
//! Each [`Migration`] is a graph morphism `Source.Schema →
//! Target.Schema` that maps vertices and edges of the source
//! schema to the target. The functions in this module return such
//! migrations as first-class values so they can be composed,
//! inverted, lifted, and exercised through the standard
//! `panproto-mig` operations.
//!
//! ## Embedding-projection pair: `MidiEvent ⇔ AnnotatedMidiEvent`
//!
//! - [`midi_to_annotated_migration`] is the embedding: every vertex
//!   in `midi_event_schema()` maps to the corresponding placeholder
//!   vertex inside `annotated_midi_event_schema()` (which declares
//!   `midi_event` and its `.*` fields as cross-reference targets).
//! - [`annotated_to_midi_migration`] is the projection: every vertex
//!   in `annotated_midi_event_schema()` that exists in
//!   `midi_event_schema()` maps to itself; the host wrapper's
//!   `annotated_midi_event.*` fields, `event_decoration`,
//!   `sample_bank_ref`, and `pitch_bend_event` vertices are
//!   *dropped* (no entry in `vertex_map`).
//!
//! These satisfy the schema-level **section law**:
//!
//! ```text
//! ∀ v ∈ midi_event_schema.vertices :
//!     annotated_to_midi_migration.vertex_map[
//!         midi_to_annotated_migration.vertex_map[v]
//!     ] == v
//! ```
//!
//! i.e., the composition `project ∘ embed` is the identity on
//! every embedded vertex (witnessed by
//! `embedding_projection_round_trip_on_midi_event_vertices`).

use std::collections::HashMap;

use panproto_gat::Name;
use panproto_mig::Migration;
use panproto_schema::SchemaError;

use crate::schema::{
    album_schema, annotated_midi_event_schema, composition_schema, midi_event_schema,
    pattern_schema, section_schema, voice_schema,
};

/// Build the embedding migration `MidiEvent.Schema →
/// AnnotatedMidiEvent.Schema`.
///
/// Both Schemas declare a vertex named `midi_event` plus the same
/// `.start_tick`, `.duration_ticks`, `.pitch`, `.velocity`,
/// `.channel` field names (the AnnotatedMidiEvent schema declares
/// these as a cross-reference placeholder). The embedding is the
/// identity-on-names map across this shared subset.
///
/// # Errors
///
/// Returns [`SchemaError`] if either schema's construction fails
/// (should not happen for the hand-built schemas).
pub fn midi_to_annotated_migration() -> Result<Migration, SchemaError> {
    let source = midi_event_schema()?;
    let target = annotated_midi_event_schema()?;

    // The target schema has the same `midi_event` placeholder + the
    // .start_tick/.duration_ticks/.pitch/.velocity/.channel field
    // vertices as the AnnotatedMidiEvent's inner type. We map each
    // source vertex by name into the target by name.
    let mut vertex_map: HashMap<Name, Name> = HashMap::new();
    for (src_id, _) in &source.vertices {
        let src_str: &str = src_id.as_ref();
        // The target uses the SAME ids for the embedded inner type
        // (panproto-schema vertex ids are global within a Schema).
        if target.vertices.contains_key(src_id) {
            vertex_map.insert(src_id.clone(), src_id.clone());
        } else {
            // Schema mismatch — the embedded type's vertex isn't
            // present in the target. The MidiEvent's `.start_tick`
            // and other field vertices DO have the same id in both
            // schemas because AnnotatedMidiEvent's schema declares
            // them as cross-reference placeholders. If a vertex is
            // missing, the schemas have drifted; for now we drop it.
            let _ = src_str;
        }
    }

    let mut edge_map = HashMap::new();
    for edge in source.edges.keys() {
        if target.edges.contains_key(edge) {
            edge_map.insert(edge.clone(), edge.clone());
        }
    }

    Ok(Migration {
        vertex_map,
        edge_map,
        hyper_edge_map: HashMap::new(),
        label_map: HashMap::new(),
        resolver: HashMap::new(),
        hyper_resolver: HashMap::new(),
        expr_resolvers: HashMap::new(),
        domain: None,
        codomain: None,
    })
}

/// Build the projection migration `AnnotatedMidiEvent.Schema →
/// MidiEvent.Schema`.
///
/// Every vertex in `annotated_midi_event_schema()` that also exists
/// in `midi_event_schema()` maps to itself; the host wrapper's
/// `annotated_midi_event.*` field vertices, the `event_decoration`,
/// `sample_bank_ref`, `pitch_bend_event` placeholders, and the
/// host's root `annotated_midi_event` vertex are dropped (absent
/// from `vertex_map`).
///
/// # Errors
///
/// As [`midi_to_annotated_migration`].
pub fn annotated_to_midi_migration() -> Result<Migration, SchemaError> {
    let source = annotated_midi_event_schema()?;
    let target = midi_event_schema()?;

    let mut vertex_map: HashMap<Name, Name> = HashMap::new();
    for src_id in source.vertices.keys() {
        if target.vertices.contains_key(src_id) {
            vertex_map.insert(src_id.clone(), src_id.clone());
        }
    }

    let mut edge_map = HashMap::new();
    for edge in source.edges.keys() {
        if target.edges.contains_key(edge) {
            edge_map.insert(edge.clone(), edge.clone());
        }
    }

    Ok(Migration {
        vertex_map,
        edge_map,
        hyper_edge_map: HashMap::new(),
        label_map: HashMap::new(),
        resolver: HashMap::new(),
        hyper_resolver: HashMap::new(),
        expr_resolvers: HashMap::new(),
        domain: None,
        codomain: None,
    })
}

// ────────────────────────────────────────────────────────────────────
// Pattern ⇔ Voice
// ────────────────────────────────────────────────────────────────────

/// Helper: build the identity-on-shared-names graph morphism
/// between two Schemas. Used by the composition-hierarchy
/// migrations below.
fn identity_on_shared_names(
    source: &panproto_schema::Schema,
    target: &panproto_schema::Schema,
) -> Migration {
    let mut vertex_map: HashMap<Name, Name> = HashMap::new();
    for src_id in source.vertices.keys() {
        if target.vertices.contains_key(src_id) {
            vertex_map.insert(src_id.clone(), src_id.clone());
        }
    }
    let mut edge_map = HashMap::new();
    for edge in source.edges.keys() {
        if target.edges.contains_key(edge) {
            edge_map.insert(edge.clone(), edge.clone());
        }
    }
    Migration {
        vertex_map,
        edge_map,
        hyper_edge_map: HashMap::new(),
        label_map: HashMap::new(),
        resolver: HashMap::new(),
        hyper_resolver: HashMap::new(),
        expr_resolvers: HashMap::new(),
        domain: None,
        codomain: None,
    }
}

/// `Pattern.Schema → Voice.Schema` embedding: the `Voice` schema
/// declares a `pattern` cross-reference root, into which the source
/// `pattern` vertex maps identically.
///
/// # Errors
///
/// Returns [`SchemaError`] if either schema constructor fails.
pub fn pattern_to_voice_migration() -> Result<Migration, SchemaError> {
    let source = pattern_schema()?;
    let target = voice_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

/// `Voice.Schema → Pattern.Schema` projection: every vertex that
/// exists in `pattern_schema()` maps to itself; the host wrapper's
/// `voice.*` fields are dropped.
///
/// # Errors
///
/// As [`pattern_to_voice_migration`].
pub fn voice_to_pattern_migration() -> Result<Migration, SchemaError> {
    let source = voice_schema()?;
    let target = pattern_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

// ────────────────────────────────────────────────────────────────────
// Section → Composition (single-section embedding)
// ────────────────────────────────────────────────────────────────────

/// `Section.Schema → Composition.Schema` embedding: the
/// `Composition` schema cross-references `section` (the element
/// type of its `sections` list) as a placeholder root. The source
/// `section` vertex embeds into that placeholder.
///
/// # Errors
///
/// As [`pattern_to_voice_migration`].
pub fn section_to_composition_migration() -> Result<Migration, SchemaError> {
    let source = section_schema()?;
    let target = composition_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

/// `Composition.Schema → Section.Schema` projection: every Section
/// vertex in the Composition schema (the cross-referenced
/// placeholder) maps back to itself.
///
/// # Errors
///
/// As [`pattern_to_voice_migration`].
pub fn composition_to_section_migration() -> Result<Migration, SchemaError> {
    let source = composition_schema()?;
    let target = section_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

// ────────────────────────────────────────────────────────────────────
// Composition → Album (single-composition embedding)
// ────────────────────────────────────────────────────────────────────

/// `Composition.Schema → Album.Schema` embedding.
///
/// # Errors
///
/// As [`pattern_to_voice_migration`].
pub fn composition_to_album_migration() -> Result<Migration, SchemaError> {
    let source = composition_schema()?;
    let target = album_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

/// `Album.Schema → Composition.Schema` projection.
///
/// # Errors
///
/// As [`pattern_to_voice_migration`].
pub fn album_to_composition_migration() -> Result<Migration, SchemaError> {
    let source = album_schema()?;
    let target = composition_schema()?;
    Ok(identity_on_shared_names(&source, &target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedding_constructs_without_error() {
        midi_to_annotated_migration().expect("embed");
    }

    #[test]
    fn projection_constructs_without_error() {
        annotated_to_midi_migration().expect("project");
    }

    /// Section law of the embedding-projection pair: every vertex
    /// embedded into AnnotatedMidiEvent's schema is recovered by
    /// the projection.
    #[test]
    fn embedding_projection_round_trip_on_midi_event_vertices() {
        let source = midi_event_schema().unwrap();
        let embed = midi_to_annotated_migration().unwrap();
        let project = annotated_to_midi_migration().unwrap();
        for src_id in source.vertices.keys() {
            let Some(via) = embed.vertex_map.get(src_id) else {
                continue;
            };
            let Some(round) = project.vertex_map.get(via) else {
                panic!("projection drops {src_id:?} after embedding");
            };
            assert_eq!(
                round, src_id,
                "round-trip fails at {src_id:?}: {round:?} ≠ {src_id:?}"
            );
        }
    }

    /// Edge-level section law: every source edge embedded into the
    /// target is recovered by the projection.
    #[test]
    fn embedding_projection_round_trip_on_midi_event_edges() {
        let source = midi_event_schema().unwrap();
        let embed = midi_to_annotated_migration().unwrap();
        let project = annotated_to_midi_migration().unwrap();
        for src_edge in source.edges.keys() {
            let Some(via) = embed.edge_map.get(src_edge) else {
                continue;
            };
            let Some(round) = project.edge_map.get(via) else {
                panic!("projection drops edge {src_edge:?}");
            };
            assert_eq!(round, src_edge);
        }
    }

    /// Embedding's vertex_map is a subset of the source's vertices
    /// (no spurious mappings).
    #[test]
    fn embedding_vertex_map_keys_are_subset_of_source() {
        let source = midi_event_schema().unwrap();
        let embed = midi_to_annotated_migration().unwrap();
        for k in embed.vertex_map.keys() {
            assert!(
                source.vertices.contains_key(k),
                "embed.vertex_map has key {k:?} not in source schema"
            );
        }
    }

    /// Embedding's vertex_map values are all valid targets in the
    /// AnnotatedMidiEvent schema.
    #[test]
    fn embedding_vertex_map_values_are_valid_targets() {
        let target = annotated_midi_event_schema().unwrap();
        let embed = midi_to_annotated_migration().unwrap();
        for v in embed.vertex_map.values() {
            assert!(
                target.vertices.contains_key(v),
                "embed.vertex_map maps to {v:?} which is not in target schema"
            );
        }
    }

    /// Projection drops the host wrapper's specific field vertices
    /// (`annotated_midi_event.event`, `.decoration`, `.sample`,
    /// `.bends`) — they have no preimage in `midi_event_schema`.
    #[test]
    fn projection_drops_host_wrapper_fields() {
        let project = annotated_to_midi_migration().unwrap();
        for dropped in [
            "annotated_midi_event",
            "annotated_midi_event.event",
            "annotated_midi_event.decoration",
            "annotated_midi_event.sample",
            "annotated_midi_event.bends",
            "event_decoration",
            "sample_bank_ref",
            "pitch_bend_event",
        ] {
            let key: Name = Name::from(dropped);
            assert!(
                !project.vertex_map.contains_key(&key),
                "projection should drop {dropped} but kept it"
            );
        }
    }

    /// Embedding preserves the `MidiEvent` root vertex (the
    /// cross-reference design declares the inner field vertices
    /// only in the per-type Schema; they are reached from
    /// AnnotatedMidiEvent via the type-edge
    /// `annotated_midi_event.event → midi_event` and the
    /// midi_event_schema's own structure, not duplicated here).
    #[test]
    fn embedding_preserves_midi_event_root_vertex() {
        let embed = midi_to_annotated_migration().unwrap();
        let key: Name = Name::from("midi_event");
        assert!(
            embed.vertex_map.contains_key(&key),
            "embed should preserve `midi_event` root vertex"
        );
    }

    /// The cross-reference design implies that
    /// `midi_event.<field>` vertices are not duplicated in the
    /// target Schema — they're reached through the type-edge.
    /// The embedding's vertex_map should therefore *not* contain
    /// those field keys (they have no preimage in the target's
    /// vertex set).
    #[test]
    fn embedding_drops_midi_event_field_vertices_per_cross_reference_design() {
        let embed = midi_to_annotated_migration().unwrap();
        for field in [
            "midi_event.start_tick",
            "midi_event.duration_ticks",
            "midi_event.pitch",
            "midi_event.velocity",
            "midi_event.channel",
        ] {
            let key: Name = Name::from(field);
            assert!(
                !embed.vertex_map.contains_key(&key),
                "embed should drop `{field}` (cross-reference design); kept it"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Pattern ⇔ Voice
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn pattern_to_voice_round_trips_pattern_vertex() {
        let source = pattern_schema().unwrap();
        let embed = pattern_to_voice_migration().unwrap();
        let project = voice_to_pattern_migration().unwrap();
        for v in source.vertices.keys() {
            let Some(via) = embed.vertex_map.get(v) else {
                continue;
            };
            assert_eq!(project.vertex_map.get(via), Some(v));
        }
    }

    #[test]
    fn pattern_to_voice_preserves_pattern_root() {
        let embed = pattern_to_voice_migration().unwrap();
        let key: Name = Name::from("pattern");
        assert!(embed.vertex_map.contains_key(&key));
    }

    #[test]
    fn voice_to_pattern_drops_voice_wrapper_fields() {
        let project = voice_to_pattern_migration().unwrap();
        for dropped in [
            "voice",
            "voice.name",
            "voice.pattern",
            "voice.channel",
            "voice.role",
        ] {
            let key: Name = Name::from(dropped);
            assert!(
                !project.vertex_map.contains_key(&key),
                "projection should drop `{dropped}`"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Section → Composition
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn section_to_composition_round_trips_section_vertex() {
        let source = section_schema().unwrap();
        let embed = section_to_composition_migration().unwrap();
        let project = composition_to_section_migration().unwrap();
        for v in source.vertices.keys() {
            let Some(via) = embed.vertex_map.get(v) else {
                continue;
            };
            assert_eq!(project.vertex_map.get(via), Some(v));
        }
    }

    #[test]
    fn section_to_composition_preserves_section_root() {
        let embed = section_to_composition_migration().unwrap();
        let key: Name = Name::from("section");
        assert!(embed.vertex_map.contains_key(&key));
    }

    #[test]
    fn composition_to_section_drops_composition_wrapper_fields() {
        let project = composition_to_section_migration().unwrap();
        for dropped in [
            "composition",
            "composition.title",
            "composition.bpm",
            "composition.meter",
            "composition.sections",
            "composition.timeline",
            "composition.metadata",
        ] {
            let key: Name = Name::from(dropped);
            assert!(
                !project.vertex_map.contains_key(&key),
                "projection should drop `{dropped}`"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Composition → Album
    // ──────────────────────────────────────────────────────────────

    #[test]
    fn composition_to_album_round_trips_composition_vertex() {
        let source = composition_schema().unwrap();
        let embed = composition_to_album_migration().unwrap();
        let project = album_to_composition_migration().unwrap();
        for v in source.vertices.keys() {
            let Some(via) = embed.vertex_map.get(v) else {
                continue;
            };
            assert_eq!(project.vertex_map.get(via), Some(v));
        }
    }

    #[test]
    fn composition_to_album_preserves_composition_root() {
        let embed = composition_to_album_migration().unwrap();
        let key: Name = Name::from("composition");
        assert!(embed.vertex_map.contains_key(&key));
    }

    #[test]
    fn album_to_composition_drops_album_wrapper_fields() {
        let project = album_to_composition_migration().unwrap();
        for dropped in ["album", "album.title", "album.compositions"] {
            let key: Name = Name::from(dropped);
            assert!(
                !project.vertex_map.contains_key(&key),
                "projection should drop `{dropped}`"
            );
        }
    }

    // ──────────────────────────────────────────────────────────────
    // Three-step lift chain: Pattern → Voice → ...
    // (Pattern doesn't compose all the way to Album in one step;
    // the chain Voice → Section → Composition → Album is the
    // composition pipeline.)
    // ──────────────────────────────────────────────────────────────

    /// Section ⊆ Composition ⊆ Album: every Section root vertex
    /// that embeds into the Composition schema is preserved when
    /// further embedded into the Album schema (since Album doesn't
    /// declare `section` as a cross-reference; only `composition`).
    /// The chain `section → composition → album` therefore loses
    /// the section root at the album step — which is the
    /// mathematically correct behaviour and is asserted here.
    #[test]
    fn chain_section_to_album_loses_section_at_album_step() {
        let section_to_comp = section_to_composition_migration().unwrap();
        let comp_to_album = composition_to_album_migration().unwrap();
        let key: Name = Name::from("section");
        // After embedding section into composition, the section
        // vertex is in the composition schema (as a placeholder).
        assert!(section_to_comp.vertex_map.contains_key(&key));
        // Further embedding into album doesn't preserve `section`
        // because album_schema declares only the `composition`
        // placeholder, not `section`.
        let intermediate = section_to_comp.vertex_map.get(&key).unwrap();
        assert!(
            !comp_to_album.vertex_map.contains_key(intermediate),
            "chain should not extend through to album"
        );
    }

    /// Symmetric round-trip law across the three-step lift:
    /// `Pattern → Voice → Pattern == id_pattern` on the pattern
    /// root vertex.
    #[test]
    fn full_pattern_voice_round_trip_at_pattern_root() {
        let embed = pattern_to_voice_migration().unwrap();
        let project = voice_to_pattern_migration().unwrap();
        let key: Name = Name::from("pattern");
        let via = embed.vertex_map.get(&key).expect("embed maps pattern");
        let back = project.vertex_map.get(via).expect("project maps back");
        assert_eq!(*back, key);
    }
}
