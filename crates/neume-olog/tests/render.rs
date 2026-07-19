//! Deterministic DOT rendering of an olog.

use neume_core::{midi_event_schema, pattern_schema};
use neume_olog::{Olog, to_dot};

fn midi() -> Olog {
    Olog::from_schema(midi_event_schema().expect("midi_event_schema"))
}
fn pat() -> Olog {
    Olog::from_schema(pattern_schema().expect("pattern_schema"))
}

#[test]
fn rendering_is_deterministic() {
    let o = midi();
    let a = to_dot(&o);
    let b = to_dot(&o);
    assert_eq!(a, b);
}

#[test]
fn rendering_emits_one_node_line_per_concept() {
    let o = midi();
    let s = to_dot(&o);
    // Count node-definition lines (those carrying [label=...]). DOT
    // emits one per vertex. Edge lines also carry [label=...], so
    // count by the presence of `->`.
    let node_lines = s
        .lines()
        .filter(|l| !l.contains("->"))
        .filter(|l| l.contains("[label="))
        .count();
    assert_eq!(node_lines, o.concept_count());
}

#[test]
fn rendering_emits_one_arrow_line_per_relation() {
    let o = midi();
    let s = to_dot(&o);
    let arrow_lines = s.lines().filter(|l| l.contains("->")).count();
    assert_eq!(arrow_lines, o.relation_count());
}

#[test]
fn rendering_of_an_empty_olog_is_minimal_valid_dot() {
    let s = to_dot(&Olog::empty());
    let trimmed: Vec<&str> = s.lines().collect();
    assert_eq!(trimmed.first(), Some(&"digraph olog {"));
    assert_eq!(trimmed.last(), Some(&"}"));
    // No node or edge lines: exactly two structural lines.
    assert_eq!(trimmed.len(), 2);
}

#[test]
fn rendering_includes_every_concept_id() {
    let o = pat();
    let s = to_dot(&o);
    for v in o.concepts() {
        assert!(
            s.contains(v.id.as_str()),
            "DOT output missing concept id `{}`",
            v.id.as_str()
        );
    }
}

#[test]
fn rendering_escapes_special_characters() {
    use panproto_gat::Name;
    use panproto_schema::Vertex;

    let mut schema = Olog::empty().into_schema();
    schema.vertices.insert(
        Name::from("with\"quote"),
        Vertex {
            id: Name::from("with\"quote"),
            kind: Name::from("record"),
            nsid: None,
        },
    );
    let o = Olog::from_schema(schema);
    let s = to_dot(&o);
    // The double-quote inside the id must be escaped.
    assert!(
        s.contains("with\\\"quote"),
        "DOT output failed to escape embedded double-quote: {s}"
    );
}
