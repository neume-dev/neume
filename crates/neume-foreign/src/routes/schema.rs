//! Shared navigation helpers for Panproto schemas used by semantic codecs.

use panproto_gat::Name;
use panproto_schema::{Schema, Vertex};

pub(crate) fn literal(schema: &Schema, vertex: &str) -> Option<String> {
    schema
        .constraints
        .get(&Name::from(vertex))?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == "literal-value")
        .map(|constraint| constraint.value.clone())
}

pub(crate) fn constraint(schema: &Schema, vertex: &str, sort: &str) -> Option<String> {
    schema
        .constraints
        .get(&Name::from(vertex))?
        .iter()
        .find(|constraint| constraint.sort.as_ref() == sort)
        .map(|constraint| constraint.value.clone())
}

pub(crate) fn start_byte(schema: &Schema, vertex: &str) -> i64 {
    constraint(schema, vertex, "start-byte")
        .and_then(|value| value.parse().ok())
        .unwrap_or(i64::MAX)
}

pub(crate) fn children<'a>(schema: &'a Schema, parent: &str) -> Vec<&'a Vertex> {
    let mut children = schema
        .outgoing
        .get(&Name::from(parent))
        .into_iter()
        .flatten()
        .filter(|edge| edge.kind.as_ref() == "child_of")
        .filter_map(|edge| schema.vertices.get(&edge.tgt))
        .collect::<Vec<_>>();
    children.sort_by_key(|vertex| start_byte(schema, vertex.id.as_ref()));
    children
}

pub(crate) fn descendants<'a>(schema: &'a Schema, parent: &str) -> Vec<&'a Vertex> {
    let mut output = Vec::new();
    let mut stack = vec![Name::from(parent)];
    let mut seen = std::collections::HashSet::new();
    while let Some(parent) = stack.pop() {
        for edge in schema.outgoing.get(&parent).into_iter().flatten() {
            if edge.kind.as_ref() == "child_of"
                && seen.insert(edge.tgt.clone())
                && let Some(vertex) = schema.vertices.get(&edge.tgt)
            {
                output.push(vertex);
                stack.push(edge.tgt.clone());
            }
        }
    }
    output.sort_by_key(|vertex| start_byte(schema, vertex.id.as_ref()));
    output
}

pub(crate) fn descendants_of_kind<'a>(
    schema: &'a Schema,
    parent: &str,
    kind: &str,
) -> Vec<&'a Vertex> {
    descendants(schema, parent)
        .into_iter()
        .filter(|vertex| vertex.kind.as_ref() == kind)
        .collect()
}
