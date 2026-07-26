//! `panproto-schema` Schema declarations for `Port` and `TypedBus`.
//!
//! The schemas reflect the structural shape of the Rust types so that
//! `Bus` and `Port` values can flow through `panproto-lens`,
//! `panproto-mig`, and `panproto-vcs` pipelines without ad-hoc serialisation. The protocol is open
//! (`obj_kinds` and `edge_rules` empty), which permits any vertex/edge
//! kind: the discipline is provided by the construction here.
//!
//! ### Port schema
//!
//! - `port` (record) with two fields:
//!   - `port.name` (primitive string)
//!   - `port.kind` (enum-variant referring to `PortKind`)
//!
//! ### TypedBus schema
//!
//! Tagged-union shape: one record per `TypedBus` variant:
//!
//! - `typed_bus` (record, the union)
//! - `typed_bus.hole` (record): edge `kind` → port-kind
//! - `typed_bus.sink` (record): edges `name` → string, `kind` → port-kind
//! - `typed_bus.series` (record): edges `left` → typed_bus, `right` → typed_bus
//! - `typed_bus.parallel` (record): edges `left` → typed_bus, `right` → typed_bus
//!
//! ### PortKind schema
//!
//! - `port_kind` (record, the union)
//! - one `port_kind.<name>` enum variant for every Rust `PortKind`
//!   variant; `port_kind.custom` has a `tag` field for its opaque tag.

use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

use crate::port::PORT_KIND_VARIANTS;

/// Build the canonical `neume_bus` Protocol: an open protocol with no
/// per-kind constraints; the builder's structural construction is the
/// discipline.
#[must_use]
pub fn neume_bus_protocol() -> Protocol {
    Protocol {
        name: "neume_bus".into(),
        schema_theory: "ThNeumeBus".into(),
        instance_theory: "ThNeumeBusInstance".into(),
        ..Protocol::default()
    }
}

/// Build the canonical `Port` schema.
///
/// # Errors
///
/// Returns [`SchemaError`] if any vertex or edge fails the builder's
/// validation (should not happen for the hand-constructed schema below).
pub fn port_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_bus_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex("port", "record", None)?
        .vertex("port.name", "primitive", None)?
        .vertex("port.kind", "enum_variant", None)?
        .vertex("port_kind", "record", None)?;
    for (_, vertex) in PORT_KIND_VARIANTS {
        builder = builder.vertex(vertex, "enum_variant", None)?;
    }
    builder = builder
        .vertex("port_kind.custom.tag", "primitive", None)?
        .edge("port", "port.name", "prop", Some("name"))?
        .edge("port", "port.kind", "prop", Some("kind"))?
        .edge("port.kind", "port_kind", "type", Some("kind_type"))?;
    for (variant, vertex) in PORT_KIND_VARIANTS {
        builder = builder.edge("port_kind", vertex, "variant", Some(variant))?;
    }
    builder
        .edge(
            "port_kind.custom",
            "port_kind.custom.tag",
            "prop",
            Some("tag"),
        )?
        .build()
}

/// Build the canonical `TypedBus` schema.
///
/// # Errors
///
/// As [`port_schema`].
pub fn typed_bus_schema() -> Result<Schema, SchemaError> {
    let protocol = neume_bus_protocol();
    SchemaBuilder::new(&protocol)
        // Union root.
        .vertex("typed_bus", "record", None)?
        // Variants.
        .vertex("typed_bus.hole", "record", None)?
        .vertex("typed_bus.sink", "record", None)?
        .vertex("typed_bus.series", "record", None)?
        .vertex("typed_bus.parallel", "record", None)?
        // Variant fields.
        .vertex("typed_bus.hole.kind", "primitive", None)?
        .vertex("typed_bus.sink.name", "primitive", None)?
        .vertex("typed_bus.sink.kind", "primitive", None)?
        .vertex("typed_bus.series.left", "primitive", None)?
        .vertex("typed_bus.series.right", "primitive", None)?
        .vertex("typed_bus.parallel.left", "primitive", None)?
        .vertex("typed_bus.parallel.right", "primitive", None)?
        // Variant edges.
        .edge("typed_bus", "typed_bus.hole", "variant", Some("hole"))?
        .edge("typed_bus", "typed_bus.sink", "variant", Some("sink"))?
        .edge("typed_bus", "typed_bus.series", "variant", Some("series"))?
        .edge(
            "typed_bus",
            "typed_bus.parallel",
            "variant",
            Some("parallel"),
        )?
        // Per-variant field edges.
        .edge(
            "typed_bus.hole",
            "typed_bus.hole.kind",
            "prop",
            Some("kind"),
        )?
        .edge(
            "typed_bus.sink",
            "typed_bus.sink.name",
            "prop",
            Some("name"),
        )?
        .edge(
            "typed_bus.sink",
            "typed_bus.sink.kind",
            "prop",
            Some("kind"),
        )?
        .edge(
            "typed_bus.series",
            "typed_bus.series.left",
            "prop",
            Some("left"),
        )?
        .edge(
            "typed_bus.series",
            "typed_bus.series.right",
            "prop",
            Some("right"),
        )?
        .edge(
            "typed_bus.parallel",
            "typed_bus.parallel.left",
            "prop",
            Some("left"),
        )?
        .edge(
            "typed_bus.parallel",
            "typed_bus.parallel.right",
            "prop",
            Some("right"),
        )?
        // Recursive type-edges: series/parallel.left/right reference the
        // typed_bus union (the recursion). We use a "type" edge to
        // express the typing relation.
        .edge(
            "typed_bus.series.left",
            "typed_bus",
            "type",
            Some("typed_bus"),
        )?
        .edge(
            "typed_bus.series.right",
            "typed_bus",
            "type",
            Some("typed_bus"),
        )?
        .edge(
            "typed_bus.parallel.left",
            "typed_bus",
            "type",
            Some("typed_bus"),
        )?
        .edge(
            "typed_bus.parallel.right",
            "typed_bus",
            "type",
            Some("typed_bus"),
        )?
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_schema_covers_every_portkind_variant() {
        let schema = port_schema().expect("port_schema");
        // Spot-check structural content: every named vertex is present.
        for v in [
            "port",
            "port.name",
            "port.kind",
            "port_kind",
            "port_kind.midi",
            "port_kind.osc",
            "port_kind.cv",
            "port_kind.audio",
            "port_kind.synth",
            "port_kind.device",
            "port_kind.vst3",
            "port_kind.clap",
            "port_kind.custom",
            "port_kind.custom.tag",
        ] {
            assert!(
                schema.vertices.contains_key(v),
                "port schema missing vertex {v}"
            );
        }
        let variants: Vec<_> = schema
            .edges
            .keys()
            .filter(|edge| {
                let kind: &str = edge.kind.as_ref();
                let src: &str = edge.src.as_ref();
                kind == "variant" && src == "port_kind"
            })
            .collect();
        assert_eq!(variants.len(), PORT_KIND_VARIANTS.len());
        for (variant, vertex) in PORT_KIND_VARIANTS {
            assert!(
                variants.iter().any(|edge| {
                    let target: &str = edge.tgt.as_ref();
                    target == vertex
                }),
                "port schema missing variant edge for {variant}"
            );
        }
    }

    #[test]
    fn typed_bus_schema_builds() {
        let schema = typed_bus_schema().expect("typed_bus_schema");
        for v in [
            "typed_bus",
            "typed_bus.hole",
            "typed_bus.sink",
            "typed_bus.series",
            "typed_bus.parallel",
            "typed_bus.hole.kind",
            "typed_bus.sink.name",
            "typed_bus.sink.kind",
            "typed_bus.series.left",
            "typed_bus.series.right",
            "typed_bus.parallel.left",
            "typed_bus.parallel.right",
        ] {
            assert!(
                schema.vertices.contains_key(v),
                "typed_bus schema missing vertex {v}"
            );
        }
        // 4 variant + 7 prop + 4 recursion type edges = 15.
        assert!(schema.edges.len() >= 15, "edges = {}", schema.edges.len());
    }

    #[test]
    fn typed_bus_schema_has_recursive_type_edges() {
        let schema = typed_bus_schema().expect("typed_bus_schema");
        // series.left -> typed_bus, series.right -> typed_bus, parallel.{left,right} -> typed_bus.
        let recursive_count = schema
            .edges
            .keys()
            .filter(|e| {
                let kind: &str = e.kind.as_ref();
                let src: &str = e.src.as_ref();
                let tgt: &str = e.tgt.as_ref();
                kind == "type"
                    && tgt == "typed_bus"
                    && matches!(src.rsplit_once('.'), Some((_, "left" | "right")))
            })
            .count();
        assert_eq!(recursive_count, 4, "expected 4 recursive type edges");
    }

    #[test]
    fn port_and_typed_bus_schemas_are_distinct_disjoint_namespaces() {
        let p = port_schema().expect("port_schema");
        let b = typed_bus_schema().expect("typed_bus_schema");
        // Vertex IDs in `port_schema` start with `port` or `port_kind`; in
        // `typed_bus_schema` they start with `typed_bus`. No overlap.
        for v_id in p.vertices.keys() {
            let v_str: &str = v_id.as_ref();
            assert!(
                v_str.starts_with("port"),
                "port_schema vertex {v_str:?} should start with `port`"
            );
        }
        for v_id in b.vertices.keys() {
            let v_str: &str = v_id.as_ref();
            assert!(
                v_str.starts_with("typed_bus"),
                "typed_bus_schema vertex {v_str:?} should start with `typed_bus`"
            );
        }
    }
}
