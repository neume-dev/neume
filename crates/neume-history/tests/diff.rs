//! Schema-diff laws witnessed against neume-core Schemas.

use neume_core::{midi_event_schema, pattern_schema, voice_schema};
use neume_history::History;

#[test]
fn diff_of_a_revision_against_itself_is_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s = midi_event_schema().expect("midi");
    let rev = h.commit_schema(&s, "c", "alice").expect("commit");

    let d = h.diff(rev, rev).expect("diff");
    assert!(d.added_vertices.is_empty());
    assert!(d.removed_vertices.is_empty());
    assert!(d.added_edges.is_empty());
    assert!(d.removed_edges.is_empty());
    assert!(d.kind_changes.is_empty());
    assert!(d.modified_constraints.is_empty());
}

#[test]
fn diff_addremove_is_antisymmetric_on_vertices_and_edges() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s1 = midi_event_schema().expect("midi");
    let r1 = h.commit_schema(&s1, "midi", "alice").expect("c1");
    let s2 = pattern_schema().expect("pattern");
    let r2 = h.commit_schema(&s2, "pattern", "bob").expect("c2");

    let d12 = h.diff(r1, r2).expect("d12");
    let d21 = h.diff(r2, r1).expect("d21");

    let added_12: std::collections::BTreeSet<_> = d12.added_vertices.iter().collect();
    let removed_21: std::collections::BTreeSet<_> = d21.removed_vertices.iter().collect();
    assert_eq!(
        added_12, removed_21,
        "vertices added by 1->2 must be removed by 2->1"
    );

    let removed_12: std::collections::BTreeSet<_> = d12.removed_vertices.iter().collect();
    let added_21: std::collections::BTreeSet<_> = d21.added_vertices.iter().collect();
    assert_eq!(
        removed_12, added_21,
        "vertices removed by 1->2 must be added by 2->1"
    );

    let added_e_12: std::collections::BTreeSet<_> = d12.added_edges.iter().collect();
    let removed_e_21: std::collections::BTreeSet<_> = d21.removed_edges.iter().collect();
    assert_eq!(added_e_12, removed_e_21);
}

#[test]
fn diff_reveals_a_new_vertex_kind() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s1 = midi_event_schema().expect("midi");
    let r1 = h.commit_schema(&s1, "midi", "alice").expect("c1");
    let s2 = voice_schema().expect("voice");
    let r2 = h.commit_schema(&s2, "voice", "bob").expect("c2");
    let d = h.diff(r1, r2).expect("diff");
    assert!(
        d.added_vertices.iter().any(|v| v == "voice"),
        "expected the `voice` vertex to be added; got {:?}",
        d.added_vertices
    );
}

#[test]
fn classify_of_a_revision_against_itself_reports_compatible() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s = midi_event_schema().expect("midi");
    let rev = h.commit_schema(&s, "c", "alice").expect("commit");
    let report = h.classify(rev, rev).expect("classify");
    assert!(report.compatible);
    assert!(report.breaking.is_empty());
    assert!(report.non_breaking.is_empty());
}

#[test]
fn classify_a_to_b_then_b_to_a_inverts_breaking_kinds() {
    // Going from a smaller schema to a larger one: only additions
    // (non-breaking by default). Going back: removals (breaking).
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s1 = midi_event_schema().expect("midi");
    let r1 = h.commit_schema(&s1, "small", "alice").expect("c1");
    let s2 = pattern_schema().expect("pattern");
    let r2 = h.commit_schema(&s2, "wider", "bob").expect("c2");

    let forward = h.classify(r1, r2).expect("forward");
    let backward = h.classify(r2, r1).expect("backward");

    // The forward direction may or may not be fully compatible
    // depending on what the patterns' vertex sets contain, but the
    // backward direction must include at least one RemovedVertex
    // breaking change for every vertex present in s1 but absent
    // from s2.
    let forward_added = forward
        .non_breaking
        .iter()
        .filter(|c| {
            matches!(
                c,
                panproto_check::classify::NonBreakingChange::AddedVertex { .. }
            )
        })
        .count();
    let backward_removed = backward
        .breaking
        .iter()
        .filter(|c| {
            matches!(
                c,
                panproto_check::classify::BreakingChange::RemovedVertex { .. }
            )
        })
        .count();
    assert_eq!(
        forward_added, backward_removed,
        "AddedVertex count forward must equal RemovedVertex count backward"
    );
}

#[test]
fn is_ancestor_is_reflexive() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s = midi_event_schema().expect("midi");
    let rev = h.commit_schema(&s, "c", "alice").expect("commit");
    assert!(h.is_ancestor(rev, rev).expect("self-ancestor"));
}

#[test]
fn is_ancestor_holds_along_a_linear_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let r1 = h
        .commit_schema(&midi_event_schema().unwrap(), "c1", "a")
        .expect("c1");
    let r2 = h
        .commit_schema(&pattern_schema().unwrap(), "c2", "a")
        .expect("c2");
    let r3 = h
        .commit_schema(&voice_schema().unwrap(), "c3", "a")
        .expect("c3");
    assert!(h.is_ancestor(r1, r3).expect("r1 < r3"));
    assert!(h.is_ancestor(r2, r3).expect("r2 < r3"));
    assert!(h.is_ancestor(r1, r2).expect("r1 < r2"));
    // Antisymmetry on the strict relation: r3 is not an ancestor
    // of r1.
    assert!(!h.is_ancestor(r3, r1).expect("r3 !< r1"));
}

#[test]
fn merge_base_is_idempotent_and_symmetric() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let baseline = h
        .commit_schema(&midi_event_schema().unwrap(), "baseline", "a")
        .expect("baseline");
    h.branch("alt", baseline).expect("branch");

    let main_tip = h
        .commit_schema(&pattern_schema().unwrap(), "main", "a")
        .expect("main");
    h.checkout("alt").expect("checkout alt");
    let alt_tip = h
        .commit_schema(&voice_schema().unwrap(), "alt", "b")
        .expect("alt");

    // Idempotency.
    assert_eq!(h.merge_base(main_tip, main_tip).unwrap(), Some(main_tip));
    // Symmetry.
    let ab = h.merge_base(main_tip, alt_tip).expect("base ab");
    let ba = h.merge_base(alt_tip, main_tip).expect("base ba");
    assert_eq!(ab, ba);
    // And the merge base of the two divergent tips is the baseline.
    assert_eq!(ab, Some(baseline));
}

#[test]
fn path_starts_at_from_and_ends_at_to() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let r1 = h
        .commit_schema(&midi_event_schema().unwrap(), "c1", "a")
        .expect("c1");
    let r2 = h
        .commit_schema(&pattern_schema().unwrap(), "c2", "a")
        .expect("c2");
    let r3 = h
        .commit_schema(&voice_schema().unwrap(), "c3", "a")
        .expect("c3");
    let path = h.path(r1, r3).expect("path");
    assert_eq!(path.first(), Some(&r1));
    assert_eq!(path.last(), Some(&r3));
    // Linear chain: path is exactly [r1, r2, r3].
    assert_eq!(path.len(), 3);
    assert_eq!(path[1], r2);
}

#[test]
fn path_diffs_decompose_the_composite_diff() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let r1 = h
        .commit_schema(&midi_event_schema().unwrap(), "c1", "a")
        .expect("c1");
    let _r2 = h
        .commit_schema(&pattern_schema().unwrap(), "c2", "a")
        .expect("c2");
    let r3 = h
        .commit_schema(&voice_schema().unwrap(), "c3", "a")
        .expect("c3");

    let composite = h.diff(r1, r3).expect("composite diff");
    let steps = h.path_diffs(r1, r3).expect("path diffs");
    assert_eq!(steps.len(), 2, "two one-step diffs on a 3-commit chain");

    // Every vertex added by the composite diff must be added by at
    // least one step diff (modulo cancellation: schemas replace
    // entirely between commits, so a vertex present in r3 but
    // absent from r1 must have appeared at exactly one of the steps).
    let added_composite: std::collections::BTreeSet<_> = composite.added_vertices.iter().collect();
    let added_any_step: std::collections::BTreeSet<_> =
        steps.iter().flat_map(|s| s.added_vertices.iter()).collect();
    for v in &added_composite {
        assert!(
            added_any_step.contains(*v),
            "composite added vertex `{v}` must appear in at least one step diff"
        );
    }
}

#[test]
fn path_of_a_revision_against_itself_is_singleton() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let r = h
        .commit_schema(&midi_event_schema().unwrap(), "c", "a")
        .expect("c");
    let path = h.path(r, r).expect("self-path");
    assert_eq!(path, vec![r]);
    let steps = h.path_diffs(r, r).expect("self diffs");
    assert!(steps.is_empty());
}

#[test]
fn schema_at_loads_the_committed_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let s = pattern_schema().expect("pattern");
    let rev = h.commit_schema(&s, "p", "alice").expect("commit");
    let loaded = h.schema_at(rev).expect("schema_at");
    // The vertex `pattern` is present in the loaded schema.
    assert!(loaded.vertices.keys().any(|n| n.as_str() == "pattern"));
}
