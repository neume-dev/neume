//! Composition of `History` with `Olog`: the workspace plan's
//! "olog read of the registry" realised as a structural projection through the
//! schema_at projection.

use neume_core::{midi_event_schema, pattern_schema, voice_schema};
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
