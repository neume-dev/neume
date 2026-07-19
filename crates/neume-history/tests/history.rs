//! Integration tests for the `neume-history` facade over panproto-vcs.

use neume_core::{midi_event_schema, pattern_schema, section_schema, voice_schema};
use neume_history::History;
use panproto_schema::Edge;

#[test]
fn commits_form_a_linear_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    for (name, factory) in [
        ("midi", midi_event_schema as fn() -> _),
        ("pattern", pattern_schema),
        ("voice", voice_schema),
        ("section", section_schema),
    ] {
        let schema = factory().expect(name);
        h.commit_schema(&schema, &format!("add {name}"), "neume-test")
            .expect("commit");
    }

    let revs = h.revisions().expect("revisions");
    assert_eq!(revs.len(), 4, "expected one revision per commit");
    let genesis_count = revs.iter().filter(|r| r.is_genesis()).count();
    assert_eq!(genesis_count, 1, "expected exactly one genesis revision");
    let single_parent = revs.iter().filter(|r| r.parents.len() == 1).count();
    assert_eq!(single_parent, 3, "expected three single-parent revisions");
    assert!(revs.iter().all(|r| !r.is_merge()));
}

#[test]
fn fresh_history_has_no_revisions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let h = History::init(dir.path()).expect("init");
    let revs = h.revisions().expect("revisions");
    assert!(revs.is_empty());
}

#[test]
fn branches_diverge_and_merge_cleanly() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    // Baseline on `main`.
    let baseline = midi_event_schema().expect("midi");
    let base_rev = h
        .commit_schema(&baseline, "baseline", "neume-test")
        .expect("commit baseline");

    h.branch("arrangement-b", base_rev).expect("branch");

    // `main`: add pattern.
    let pat = pattern_schema().expect("pattern");
    h.commit_schema(&pat, "main: pattern", "neume-test")
        .expect("main pattern");

    // `arrangement-b`: add voice.
    h.checkout("arrangement-b").expect("checkout b");
    let voice = voice_schema().expect("voice");
    h.commit_schema(&voice, "branch: voice", "neume-test")
        .expect("branch voice");

    // Back to `main`, merge.
    h.checkout("main").expect("checkout main");
    let outcome = h.merge("arrangement-b", "neume-test").expect("merge");
    assert!(
        outcome.is_clean(),
        "expected clean merge, got conflicts: {:?}",
        outcome.conflicts
    );

    let revs = h.revisions().expect("revisions");
    let merges = revs.iter().filter(|r| r.is_merge()).count();
    assert_eq!(merges, 1, "expected exactly one merge commit");
    assert!(
        revs.len() >= 4,
        "expected baseline + main tip + branch tip + merge; got {}",
        revs.len()
    );
}

#[test]
fn blame_attributes_a_vertex_to_its_introducing_commit() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    // Commit midi_event under author "alice".
    let midi = midi_event_schema().expect("midi");
    let alice_rev = h
        .commit_schema(&midi, "alice's commit", "alice")
        .expect("c1");

    // Commit pattern under author "bob".
    let pat = pattern_schema().expect("pattern");
    let bob_rev = h.commit_schema(&pat, "bob's commit", "bob").expect("c2");

    // The vertex "pattern" is the root of pattern_schema and first
    // appears in bob's commit; blame from bob's tip attributes it
    // to him.
    let attr = h.blame_vertex(bob_rev, "pattern").expect("blame pattern");
    assert_eq!(attr.author, "bob");
    assert_eq!(attr.message, "bob's commit");

    // The vertex "midi_event" is the root of midi_event_schema and
    // first appears in alice's commit; blame from alice's tip
    // attributes it to her. (Each commit replaces the entire
    // staged schema, so the vertex set at each tip is exactly the
    // staged schema's vertex set.)
    let attr = h
        .blame_vertex(alice_rev, "midi_event")
        .expect("blame midi_event");
    assert_eq!(attr.author, "alice");
}

#[test]
fn open_recovers_a_persisted_history() {
    let dir = tempfile::tempdir().expect("tempdir");
    {
        let mut h = History::init(dir.path()).expect("init");
        let s = midi_event_schema().expect("midi");
        h.commit_schema(&s, "persisted", "neume-test")
            .expect("commit");
    }
    let h = History::open(dir.path()).expect("open");
    let revs = h.revisions().expect("revisions");
    assert_eq!(revs.len(), 1);
    assert_eq!(revs[0].message, "persisted");
    assert_eq!(revs[0].author, "neume-test");
}

#[test]
fn blame_edge_attributes_a_first_appearance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    // Commit the pattern schema, which contains the edge
    // `pattern.events -> midi_event` (a type-cross-reference).
    let pat = pattern_schema().expect("pattern");
    // Pick an arbitrary edge from the schema to blame.
    let edge: Edge = pat.edges.keys().next().expect("at least one edge").clone();
    let rev = h
        .commit_schema(&pat, "introduce pattern + edges", "alice")
        .expect("commit");

    let attr = h.blame_edge(rev, &edge).expect("blame_edge");
    assert_eq!(attr.author, "alice");
    assert_eq!(attr.message, "introduce pattern + edges");
}
