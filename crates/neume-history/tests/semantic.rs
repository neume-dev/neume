//! Semantic history keeps musical edit families separate while retaining the
//! exact Panproto diff and conflict carriers.

use neume_history::{
    History,
    semantic::{SemanticChangeAspect, SemanticNodeKind},
};
use panproto_schema::{Schema, SchemaBuilder};

fn fixture(structure: &str, policy: &str) -> Schema {
    SchemaBuilder::new(&neume_core::neume_core_protocol())
        .vertex("phrase", "musical_diagram", None)
        .unwrap()
        .constraint("phrase", "value", structure)
        .vertex("voicing-policy", "realization_policy", None)
        .unwrap()
        .constraint("voicing-policy", "value", policy)
        .build()
        .unwrap()
}

#[test]
fn independent_structure_and_policy_edits_merge_cleanly() {
    let directory = tempfile::tempdir().unwrap();
    let mut history = History::init(directory.path()).unwrap();
    let base = history
        .commit_schema(&fixture("A", "close"), "base", "composer")
        .unwrap();
    history.branch("policy-edit", base).unwrap();

    let structure_revision = history
        .commit_schema(&fixture("B", "close"), "reshape phrase", "composer")
        .unwrap();
    let semantic = history.semantic_diff(base, structure_revision).unwrap();
    let phrase = semantic.node("phrase").unwrap();
    assert_eq!(phrase.kind, SemanticNodeKind::AbstractStructure);
    assert!(phrase.aspects.contains(&SemanticChangeAspect::Value));
    assert!(semantic.node("voicing-policy").is_none());
    let blame = history
        .blame_semantic(structure_revision, "phrase")
        .unwrap();
    assert_eq!(blame.node_id, "phrase");
    assert_eq!(blame.kind, SemanticNodeKind::AbstractStructure);
    assert_eq!(blame.attribution.message, "base");
    assert_eq!(blame.values.len(), 1);
    assert_eq!(blame.values[0].sort, "value");
    assert_eq!(blame.values[0].attribution.message, "reshape phrase");

    history.checkout("policy-edit").unwrap();
    history
        .commit_schema(&fixture("A", "open"), "change voicing policy", "arranger")
        .unwrap();
    history.checkout("main").unwrap();
    let outcome = history.merge("policy-edit", "composer").unwrap();
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    assert!(outcome.semantic_conflicts.is_empty());

    let phrase_values = &outcome.merged_schema.constraints["phrase"];
    assert!(phrase_values.iter().any(|value| value.value == "B"));
    let policy_values = &outcome.merged_schema.constraints["voicing-policy"];
    assert!(policy_values.iter().any(|value| value.value == "open"));
}

#[test]
fn conflicting_structure_edits_report_the_exact_semantic_node() {
    let directory = tempfile::tempdir().unwrap();
    let mut history = History::init(directory.path()).unwrap();
    let base = history
        .commit_schema(&fixture("A", "close"), "base", "composer")
        .unwrap();
    history.branch("alternate-phrase", base).unwrap();
    history
        .commit_schema(&fixture("B", "close"), "main phrase", "composer")
        .unwrap();

    history.checkout("alternate-phrase").unwrap();
    history
        .commit_schema(&fixture("C", "close"), "alternate phrase", "arranger")
        .unwrap();
    history.checkout("main").unwrap();
    let outcome = history.merge("alternate-phrase", "composer").unwrap();
    assert!(!outcome.is_clean());
    let conflict = outcome
        .semantic_conflicts
        .iter()
        .find(|conflict| conflict.node_ids.iter().any(|id| id == "phrase"))
        .expect("semantic conflict names the changed phrase");
    let index = conflict
        .node_ids
        .iter()
        .position(|id| id == "phrase")
        .unwrap();
    assert_eq!(
        conflict.node_kinds[index],
        SemanticNodeKind::AbstractStructure
    );
}
