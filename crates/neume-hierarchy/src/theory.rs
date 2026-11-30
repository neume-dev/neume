//! panproto-gat Theory declaration for `FreeHierarchy`.
//!
//! Sorts: `Leaf`, `Label`, `Hierarchy`, `Children`.
//! Operations:
//!
//! * `leaf : (Leaf) -> Hierarchy` embeds an event as a hierarchy.
//! * `empty_children : () -> Children` constructs an empty child list.
//! * `prepend_child : (Hierarchy, Children) -> Children` constructs an
//!   ordered child list.
//! * `node : (Label, Children) -> Hierarchy` constructs a labelled internal
//!   node with any number of children.
//!
//! The explicit list algebra matches
//! `FreeHierarchy::Node { label, children: Vec<_> }`, including empty and
//! branching nodes.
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

/// Sort name for node labels.
pub const LABEL_SORT: &str = "Label";

/// Sort name for ordered lists of child hierarchies.
pub const CHILDREN_SORT: &str = "Children";

/// Operation name for the leaf-embedding constructor.
pub const LEAF_OP: &str = "leaf";

/// Operation name for the empty child-list constructor.
pub const EMPTY_CHILDREN_OP: &str = "empty_children";

/// Operation name for prepending a hierarchy to a child list.
pub const PREPEND_CHILD_OP: &str = "prepend_child";

/// Operation name for the labelled variadic node constructor.
pub const NODE_OP: &str = "node";

/// Build the canonical FreeHierarchy Theory.
#[must_use]
pub fn free_hierarchy_theory() -> Theory {
    let leaf = SortExpr::app(LEAF_SORT, Vec::new());
    let label = SortExpr::app(LABEL_SORT, Vec::new());
    let hierarchy = SortExpr::app(HIERARCHY_SORT, Vec::new());
    let children = SortExpr::app(CHILDREN_SORT, Vec::new());
    let sorts = vec![
        Sort::simple(LEAF_SORT),
        Sort::simple(LABEL_SORT),
        Sort::simple(HIERARCHY_SORT),
        Sort::simple(CHILDREN_SORT),
    ];
    let ops = vec![
        Operation::unary(LEAF_OP, "e", leaf, hierarchy.clone()),
        Operation::nullary(EMPTY_CHILDREN_OP, children.clone()),
        Operation::new(
            PREPEND_CHILD_OP,
            vec![
                ("head".into(), hierarchy.clone()),
                ("tail".into(), children.clone()),
            ],
            children.clone(),
        ),
        Operation::new(
            NODE_OP,
            vec![("label".into(), label), ("children".into(), children)],
            hierarchy,
        ),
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

/// `SharedHierarchyDag<E>` schema.
///
/// Nodes carry stable identities, while roots and ordered child lists contain
/// references to those identities. A shared child is therefore encoded once
/// in `shared_hierarchy_dag.nodes` and may be referenced by multiple parent
/// entries without duplicating its identity.
///
/// # Errors
///
/// Returns [`SchemaError`] if the hand-built schema is invalid.
pub fn shared_hierarchy_dag_schema() -> Result<Schema, SchemaError> {
    let proto = neume_hierarchy_protocol();
    SchemaBuilder::new(&proto)
        .entry("shared_hierarchy_dag")
        .vertex("shared_hierarchy_dag", "record", None)?
        .vertex("shared_hierarchy_dag.roots", "list", None)?
        .vertex("shared_hierarchy_dag.nodes", "list", None)?
        .vertex("shared_hierarchy_node_id", "primitive", None)?
        .vertex("shared_hierarchy_node", "record", None)?
        .vertex("shared_hierarchy_node.id", "primitive", None)?
        .vertex("shared_hierarchy_node.kind", "sum", None)?
        .vertex("shared_hierarchy_node.leaf", "enum_variant", None)?
        .vertex("shared_hierarchy_node.leaf.event", "primitive", None)?
        .vertex("shared_hierarchy_node.branch", "enum_variant", None)?
        .vertex("shared_hierarchy_node.branch.label", "primitive", None)?
        .vertex("shared_hierarchy_node.branch.children", "list", None)?
        .edge(
            "shared_hierarchy_dag",
            "shared_hierarchy_dag.roots",
            "prop",
            Some("roots"),
        )?
        .edge(
            "shared_hierarchy_dag.roots",
            "shared_hierarchy_node_id",
            "type",
            Some("element_type"),
        )?
        .edge(
            "shared_hierarchy_dag",
            "shared_hierarchy_dag.nodes",
            "prop",
            Some("nodes"),
        )?
        .edge(
            "shared_hierarchy_dag.nodes",
            "shared_hierarchy_node",
            "type",
            Some("element_type"),
        )?
        .edge(
            "shared_hierarchy_node",
            "shared_hierarchy_node.id",
            "prop",
            Some("id"),
        )?
        .edge(
            "shared_hierarchy_node.id",
            "shared_hierarchy_node_id",
            "type",
            Some("identity_type"),
        )?
        .edge(
            "shared_hierarchy_node",
            "shared_hierarchy_node.kind",
            "prop",
            Some("kind"),
        )?
        .edge(
            "shared_hierarchy_node.kind",
            "shared_hierarchy_node.leaf",
            "variant",
            Some("leaf"),
        )?
        .edge(
            "shared_hierarchy_node.leaf",
            "shared_hierarchy_node.leaf.event",
            "prop",
            Some("event"),
        )?
        .edge(
            "shared_hierarchy_node.kind",
            "shared_hierarchy_node.branch",
            "variant",
            Some("branch"),
        )?
        .edge(
            "shared_hierarchy_node.branch",
            "shared_hierarchy_node.branch.label",
            "prop",
            Some("label"),
        )?
        .edge(
            "shared_hierarchy_node.branch",
            "shared_hierarchy_node.branch.children",
            "prop",
            Some("children"),
        )?
        .edge(
            "shared_hierarchy_node.branch.children",
            "shared_hierarchy_node_id",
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
        assert!(th.has_sort(LABEL_SORT));
        assert!(th.has_sort(HIERARCHY_SORT));
        assert!(th.has_sort(CHILDREN_SORT));
        assert!(th.has_op(LEAF_OP));
        assert!(th.has_op(EMPTY_CHILDREN_OP));
        assert!(th.has_op(PREPEND_CHILD_OP));
        assert!(th.has_op(NODE_OP));
        let empty_children = th
            .ops
            .iter()
            .find(|operation| operation.name.as_ref() == EMPTY_CHILDREN_OP)
            .expect("empty_children operation");
        assert_eq!(empty_children.arity(), 0);
        let node = th
            .ops
            .iter()
            .find(|operation| operation.name.as_ref() == NODE_OP)
            .expect("node operation");
        assert_eq!(node.arity(), 2, "node takes a label and child list");
        let prepend = th
            .ops
            .iter()
            .find(|operation| operation.name.as_ref() == PREPEND_CHILD_OP)
            .expect("prepend_child operation");
        assert_eq!(prepend.arity(), 2);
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
        for field in ["free_hierarchy.node.label", "free_hierarchy.node.children"] {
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
    fn shared_dag_schema_stores_identity_references() {
        let schema = shared_hierarchy_dag_schema().unwrap();
        assert_eq!(
            schema.entries.iter().map(AsRef::as_ref).collect::<Vec<_>>(),
            vec!["shared_hierarchy_dag"]
        );
        let identity_edges = schema
            .edges
            .keys()
            .filter(|edge| edge.tgt.as_ref() == "shared_hierarchy_node_id")
            .map(|edge| edge.src.as_ref())
            .collect::<Vec<_>>();
        assert!(identity_edges.contains(&"shared_hierarchy_dag.roots"));
        assert!(identity_edges.contains(&"shared_hierarchy_node.id"));
        assert!(identity_edges.contains(&"shared_hierarchy_node.branch.children"));
    }

    #[test]
    fn neume_hierarchy_protocol_identifiers_are_canonical() {
        let p = neume_hierarchy_protocol();
        assert_eq!(&*p.name, "neume_hierarchy");
        assert_eq!(&*p.schema_theory, "ThNeumeHierarchy");
        assert_eq!(&*p.instance_theory, "ThNeumeHierarchyInstance");
    }
}
