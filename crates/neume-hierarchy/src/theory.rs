//! panproto-gat Theory declaration for `FreeHierarchy`.
//!
//! Sorts: `Leaf`, `Hierarchy`.
//! Operations:
//!
//! * `leaf : (Leaf) -> Hierarchy` — embed an event as a hierarchy.
//! * `node : (Hierarchy) -> Hierarchy` — wrap a hierarchy as a
//!   labelled internal node. Variadic node composition is realised
//!   by repeated application of this single-child constructor; the
//!   tree's branching shape is recovered at the Rust carrier level
//!   (`FreeHierarchy::Node { children: Vec<_> }`).
//!
//! The Theory has no axioms: the free hierarchy IS the initial
//! algebra of the underlying functor, and the only equations one
//! can write at this level are tautological. Catamorphism uniqueness
//! is the structural content; it's a property of the data type, not
//! a Theory equation.

use panproto_gat::{Operation, Sort, SortExpr, Theory};
use panproto_schema::{Protocol, Schema, SchemaBuilder, SchemaError};

/// Sort name for a single event leaf.
pub const LEAF_SORT: &str = "Leaf";

/// Sort name for the hierarchy carrier.
pub const HIERARCHY_SORT: &str = "Hierarchy";

/// Operation name for the leaf-embedding constructor.
pub const LEAF_OP: &str = "leaf";

/// Operation name for the single-child node constructor.
pub const NODE_OP: &str = "node";

/// Build the canonical FreeHierarchy Theory.
#[must_use]
pub fn free_hierarchy_theory() -> Theory {
    let leaf = SortExpr::app(LEAF_SORT, Vec::new());
    let hierarchy = SortExpr::app(HIERARCHY_SORT, Vec::new());
    let sorts = vec![Sort::simple(LEAF_SORT), Sort::simple(HIERARCHY_SORT)];
    let ops = vec![
        Operation::unary(LEAF_OP, "e", leaf, hierarchy.clone()),
        Operation::unary(NODE_OP, "h", hierarchy.clone(), hierarchy),
    ];
    Theory::new("FreeHierarchy", sorts, ops, Vec::new())
}

// ────────────────────────────────────────────────────────────────────
// panproto-schema Schema
// ────────────────────────────────────────────────────────────────────

/// The canonical `neume_hierarchy` Protocol.
#[must_use]
pub fn neume_hierarchy_protocol() -> Protocol {
    Protocol {
        name: "neume_hierarchy".into(),
        schema_theory: "ThNeumeHierarchy".into(),
        instance_theory: "ThNeumeHierarchyInstance".into(),
        ..Protocol::default()
    }
}

/// `FreeHierarchy<E>` Schema: tagged-union of leaf and labelled
/// internal node.
///
/// Variants:
///
/// * `free_hierarchy.leaf` (enum_variant) carrying an event `E`.
/// * `free_hierarchy.node` (enum_variant) with `label` (string) and
///   `children` (list of `free_hierarchy`).
///
/// # Errors
///
/// Returns [`SchemaError`] if any vertex or edge fails the builder's
/// validation (should not happen for the hand-constructed schema below).
pub fn free_hierarchy_schema() -> Result<Schema, SchemaError> {
    let proto = neume_hierarchy_protocol();
    SchemaBuilder::new(&proto)
        .vertex("free_hierarchy", "record", None)?
        .vertex("free_hierarchy.leaf", "enum_variant", None)?
        .vertex("free_hierarchy.leaf.event", "primitive", None)?
        .vertex("free_hierarchy.node", "enum_variant", None)?
        .vertex("free_hierarchy.node.label", "primitive", None)?
        .vertex("free_hierarchy.node.children", "primitive", None)?
        .edge(
            "free_hierarchy",
            "free_hierarchy.leaf",
            "variant",
            Some("leaf"),
        )?
        .edge(
            "free_hierarchy.leaf",
            "free_hierarchy.leaf.event",
            "prop",
            Some("event"),
        )?
        .edge(
            "free_hierarchy",
            "free_hierarchy.node",
            "variant",
            Some("node"),
        )?
        .edge(
            "free_hierarchy.node",
            "free_hierarchy.node.label",
            "prop",
            Some("label"),
        )?
        .edge(
            "free_hierarchy.node",
            "free_hierarchy.node.children",
            "prop",
            Some("children"),
        )?
        .edge(
            "free_hierarchy.node.children",
            "free_hierarchy",
            "type",
            Some("element_type"),
        )?
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theory_has_expected_shape() {
        let th = free_hierarchy_theory();
        assert_eq!(&*th.name, "FreeHierarchy");
        assert!(th.has_sort(LEAF_SORT));
        assert!(th.has_sort(HIERARCHY_SORT));
        assert!(th.has_op(LEAF_OP));
        assert!(th.has_op(NODE_OP));
        // Initial algebra: no axioms beyond the functor structure.
        assert!(th.eqs.is_empty());
    }

    #[test]
    fn schema_constructs_without_error() {
        free_hierarchy_schema().expect("free_hierarchy");
    }

    #[test]
    fn schema_includes_both_variants() {
        let schema = free_hierarchy_schema().unwrap();
        for variant in ["free_hierarchy.leaf", "free_hierarchy.node"] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    let k: &str = v.kind.as_ref();
                    id == variant && k == "enum_variant"
                }),
                "free_hierarchy schema missing variant `{variant}`"
            );
        }
    }

    #[test]
    fn schema_node_variant_has_label_and_children_fields() {
        let schema = free_hierarchy_schema().unwrap();
        for field in [
            "free_hierarchy.node.label",
            "free_hierarchy.node.children",
        ] {
            assert!(
                schema.vertices.values().any(|v| {
                    let id: &str = v.id.as_ref();
                    id == field
                }),
                "free_hierarchy schema missing field `{field}`"
            );
        }
    }

    #[test]
    fn neume_hierarchy_protocol_identifiers_are_canonical() {
        let p = neume_hierarchy_protocol();
        assert_eq!(&*p.name, "neume_hierarchy");
        assert_eq!(&*p.schema_theory, "ThNeumeHierarchy");
        assert_eq!(&*p.instance_theory, "ThNeumeHierarchyInstance");
    }
}
