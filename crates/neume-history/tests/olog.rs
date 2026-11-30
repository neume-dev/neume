//! Composition of `History` with `Olog`: the workspace plan's
//! "olog read of the registry" realised as a structural projection through the
//! schema_at projection.

use std::collections::BTreeSet;

use neume_core::{midi_event_schema, pattern_schema, voice_schema};
use neume_dsl::{denote::denote, parse};
use neume_history::History;

#[test]
fn olog_at_returns_the_concepts_of_the_committed_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s = midi_event_schema().expect("midi");
    let rev = h.commit_schema(&s, "c", "alice").expect("commit");
    let olog = h.olog_at(rev).expect("olog_at");
    let names: Vec<String> = olog.concepts().map(|v| v.id.as_str().to_owned()).collect();
    assert!(names.iter().any(|n| n == "midi_event"));
}

#[test]
fn olog_of_all_revisions_aggregates_concepts_across_the_dag() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    h.commit_schema(&midi_event_schema().unwrap(), "c1", "a")
        .unwrap();
    h.commit_schema(&pattern_schema().unwrap(), "c2", "a")
        .unwrap();
    h.commit_schema(&voice_schema().unwrap(), "c3", "a")
        .unwrap();

    let olog = h.olog_of_all_revisions().expect("olog_of_all");
    assert!(olog.contains_concept("midi_event"));
    assert!(olog.contains_concept("pattern"));
    assert!(olog.contains_concept("voice"));
}

#[test]
fn olog_of_an_empty_history_is_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let h = History::init(dir.path()).expect("init");
    let olog = h.olog_of_all_revisions().expect("olog_of_all");
    assert_eq!(olog.concept_count(), 0);
    assert_eq!(olog.relation_count(), 0);
}

#[test]
fn committed_structural_value_remains_traversable_through_history_and_olog() {
    let program = parse(
        "changes = [\
            tonal.chord(root=:c, quality=:major), \
            tonal.chord(root=:d, quality=:minor)\
        ]\n",
    )
    .expect("parse structural harmony");
    let schema = denote(&program).expect("denote structural harmony");
    let leaves = schema
        .vertices
        .values()
        .filter(|vertex| {
            vertex.id.as_str().starts_with("value.changes")
                && vertex.kind.as_str() == "expression-string"
        })
        .map(|vertex| vertex.id.to_string())
        .collect::<BTreeSet<_>>();
    assert!(!leaves.is_empty(), "expression leaves");

    let dir = tempfile::tempdir().expect("tempdir");
    let mut history = History::init(dir.path()).expect("init");
    let revision = history
        .commit_schema(&schema, "introduce changes", "composer")
        .expect("commit");
    let restored = history.schema_at(revision).expect("schema_at");
    for leaf in &leaves {
        assert_eq!(
            restored.vertex(leaf).expect("restored leaf").kind.as_str(),
            "expression-string"
        );
    }

    let olog = history.olog_at(revision).expect("olog_at");
    let paths = leaves
        .iter()
        .map(|leaf| {
            let path = olog
                .shortest_directed_path("value.changes", leaf)
                .expect("value-to-leaf path");
            (leaf, path)
        })
        .collect::<Vec<_>>();
    let (leaf, path) = paths
        .iter()
        .max_by(|(left_leaf, left_path), (right_leaf, right_path)| {
            left_path
                .len()
                .cmp(&right_path.len())
                .then_with(|| left_leaf.cmp(right_leaf))
        })
        .expect("deepest expression leaf");
    assert_eq!(
        path.first().map(panproto_gat::Name::as_str),
        Some("value.changes")
    );
    assert_eq!(
        path.last().map(panproto_gat::Name::as_str),
        Some(leaf.as_str())
    );
    assert!(
        path.len() >= 5,
        "expected value → list → constructor → field → typed leaf"
    );
}
