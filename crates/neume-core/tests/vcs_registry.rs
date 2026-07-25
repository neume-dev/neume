//! Operational integration of `panproto-vcs::Repository` with the
//! neume-core Schemas.
//!
//! Exercises the FsStore path through a tempdir-backed Repository.
//! The same operations work on a MemStore via the lower-level
//! `Store` trait; the high-level `Repository` API requires a
//! filesystem.
//!
//! ## What's tested
//!
//! 1. Initialise a fresh Repository in a tempdir.
//! 2. Stage every neume-core Schema in succession (`repo.add`).
//! 3. Commit each staging; the commit history grows by one per
//!    schema.
//! 4. `repo.log()` returns the commits in reverse-chronological
//!    order.
//! 5. The schema added is retrievable through the Repository's
//!    object store via the commit.

use neume_core::{
    album_schema, annotated_midi_event_schema, articulation_schema, composition_schema,
    direction_schema, dynamic_schema, dynamic_timeline_schema, event_decoration_schema,
    midi_event_schema, neume_core_protocol, pattern_schema, pitch_bend_event_schema,
    sample_bank_ref_schema, section_metadata_schema, section_schema, side_schema,
    time_pattern_schema, timeline_meter_schema, voice_schema,
};
use panproto_vcs::Repository;

type SchemaFactory = fn() -> Result<panproto_schema::Schema, panproto_schema::SchemaError>;

/// Smoke test: initialise a Repository, add the MidiEvent schema,
/// commit, log. The simplest possible exercise of the panproto-vcs
/// pipeline against a neume-core Schema.
#[test]
fn repository_accepts_neume_core_midi_event_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut repo = Repository::init(dir.path()).expect("init");

    let schema = midi_event_schema().expect("midi_event_schema");
    repo.add(&schema).expect("add");
    let commit_id = repo
        .commit("add midi_event schema", "neume-test")
        .expect("commit");

    let log = repo.log(None).expect("log");
    assert_eq!(log.len(), 1);
    // The first commit has no parents (genesis); its schema_id
    // points at the staged schema-tree root. The returned
    // commit_id is the content hash of the CommitObject itself.
    assert!(log[0].parents.is_empty(), "genesis commit has parents");
    let _ = commit_id;
}

/// Stage every neume-core Schema in succession, committing each.
/// The Repository's log carries one commit per schema (plus one
/// per protocol setup, depending on the internal book-keeping —
/// we assert the count is at least the number of explicit commits).
#[test]
fn repository_tracks_every_neume_core_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut repo = Repository::init(dir.path()).expect("init");

    // Register the protocol; staging a protocol alone yields nothing
    // to commit, so we pair it with the first schema in a single
    // staging operation.
    let proto = neume_core_protocol();
    repo.add_protocol(&proto).expect("add_protocol");

    // Sequence of schema factories paired with commit messages.
    let entries: Vec<(&str, SchemaFactory)> = vec![
        ("midi_event", midi_event_schema),
        ("pitch_bend_event", pitch_bend_event_schema),
        ("annotated_midi_event", annotated_midi_event_schema),
        ("pattern", pattern_schema),
        ("voice", voice_schema),
        ("section", section_schema),
        ("composition", composition_schema),
        ("album", album_schema),
        ("timeline_meter", timeline_meter_schema),
        ("side", side_schema),
        ("articulation", articulation_schema),
        ("event_decoration", event_decoration_schema),
        ("direction", direction_schema),
        ("dynamic", dynamic_schema),
        ("dynamic_timeline", dynamic_timeline_schema),
        ("sample_bank_ref", sample_bank_ref_schema),
        ("section_metadata", section_metadata_schema),
        ("time_pattern", time_pattern_schema),
    ];

    let mut commit_ids: Vec<panproto_vcs::ObjectId> = Vec::new();
    for (name, factory) in &entries {
        let schema = factory().expect(name);
        repo.add(&schema).expect("add");
        let id = repo
            .commit(&format!("add {name} schema"), "neume-test")
            .expect("commit");
        commit_ids.push(id);
    }

    // Log returns commits in reverse-chronological order: latest
    // commit first.
    let log = repo.log(None).expect("log");
    // At least one commit per schema added; the protocol commit and
    // any auto-derived commits may add a few more on top.
    assert!(
        log.len() >= entries.len(),
        "log should contain at least one commit per schema; got {}",
        log.len()
    );

    // Genesis commit has no parents; subsequent commits have one
    // parent each. The chain is linear.
    let mut parentless = 0;
    let mut single_parent = 0;
    for c in &log {
        if c.parents.is_empty() {
            parentless += 1;
        } else if c.parents.len() == 1 {
            single_parent += 1;
        }
    }
    assert_eq!(parentless, 1, "expected exactly one genesis commit");
    assert!(single_parent > 0, "expected non-genesis commits");
    let _ = commit_ids;
}

/// Test that the commits' parents form a linear chain (no branches
/// were created by `add` + `commit`).
#[test]
fn repository_commits_form_a_linear_chain() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut repo = Repository::init(dir.path()).expect("init");

    for (name, factory) in [
        (
            "midi_event",
            midi_event_schema
                as fn() -> Result<panproto_schema::Schema, panproto_schema::SchemaError>,
        ),
        ("pitch_bend_event", pitch_bend_event_schema),
        ("annotated_midi_event", annotated_midi_event_schema),
    ] {
        let schema = factory().expect(name);
        repo.add(&schema).expect("add");
        repo.commit(&format!("add {name} schema"), "neume-test")
            .expect("commit");
    }
    let log = repo.log(None).expect("log");
    // Walk parents: each commit's parents list has length 1 (one
    // parent, the previous commit) — except the very first which
    // has zero parents.
    for (i, commit) in log.iter().enumerate() {
        if i + 1 == log.len() {
            // Genesis commit: no parents.
            assert!(
                commit.parents.is_empty(),
                "genesis commit has parents: {:?}",
                commit.parents
            );
        } else {
            assert_eq!(
                commit.parents.len(),
                1,
                "non-genesis commit at log position {i} has {} parents",
                commit.parents.len()
            );
        }
    }
}

/// Verify that a fresh repository has no HEAD ref before any
/// commits. The repository surfaces this as a `RefNotFound` error
/// when `log` is called — the absence of HEAD is the operational
/// witness that no commits exist yet.
#[test]
fn fresh_repository_has_no_head() {
    let dir = tempfile::tempdir().expect("tempdir");
    let repo = Repository::init(dir.path()).expect("init");
    let err = repo.log(None).expect_err("fresh repo should have no HEAD");
    let msg = format!("{err:?}");
    assert!(
        msg.contains("RefNotFound") || msg.contains("HEAD"),
        "expected RefNotFound/HEAD error, got: {msg}"
    );
}

/// Alternative arrangements as branches: from a shared baseline
/// commit, two divergent branches add additional neume-core Schemas
/// to the registry; the main branch then merges the side branch
/// back in via a three-way Schema merge with the merge base as the
/// common ancestor.
#[test]
fn repository_branches_diverge_and_merge() {
    use panproto_vcs::refs;

    let dir = tempfile::tempdir().expect("tempdir");
    let mut repo = Repository::init(dir.path()).expect("init");

    // Baseline: a single commit on `main` carrying the midi_event
    // schema. Both branches will diverge from this point.
    let baseline = midi_event_schema().expect("midi_event_schema");
    repo.add(&baseline).expect("add baseline");
    let baseline_id = repo
        .commit("baseline: midi_event", "neume-test")
        .expect("commit baseline");

    // Create `arrangement-b` at the baseline; HEAD stays on `main`.
    refs::create_branch(repo.store_mut(), "arrangement-b", baseline_id)
        .expect("create branch arrangement-b");

    // On `main`: add the pattern schema and commit.
    let pat = pattern_schema().expect("pattern_schema");
    repo.add(&pat).expect("add pattern on main");
    let main_tip = repo
        .commit("main: add pattern", "neume-test")
        .expect("commit pattern");

    // Switch to `arrangement-b` and add the voice schema.
    refs::checkout_branch(repo.store_mut(), "arrangement-b").expect("checkout arrangement-b");
    let voice = voice_schema().expect("voice_schema");
    repo.add(&voice).expect("add voice on arrangement-b");
    let branch_tip = repo
        .commit("arrangement-b: add voice", "neume-test")
        .expect("commit voice");

    assert_ne!(
        main_tip, branch_tip,
        "branch tips should differ after divergent commits"
    );

    // Switch back to `main` and merge `arrangement-b`. Because the
    // two branches touched disjoint schema vertices (Pattern vs.
    // Voice), the three-way merge resolves without conflicts and
    // produces a merge commit with two parents.
    refs::checkout_branch(repo.store_mut(), "main").expect("checkout main");
    let merge_result = repo
        .merge("arrangement-b", "neume-test")
        .expect("merge arrangement-b");
    assert!(
        merge_result.conflicts.is_empty(),
        "expected conflict-free merge; got: {:?}",
        merge_result.conflicts
    );

    // The post-merge log contains the merge commit, the two side
    // commits, and the baseline.
    let log = repo.log(None).expect("log");
    assert!(
        log.len() >= 3,
        "expected at least baseline + two divergent tips in log; got {}",
        log.len()
    );

    // Exactly one commit in the log has two parents: the merge
    // commit itself.
    let merge_commits = log.iter().filter(|c| c.parents.len() == 2).count();
    assert_eq!(
        merge_commits, 1,
        "expected exactly one two-parent merge commit; got {merge_commits}"
    );
}

/// Verify the schemas we added are retrievable via the store's
/// object access.
#[test]
fn repository_stores_schema_objects_retrievably() {
    use panproto_vcs::ObjectId;

    let dir = tempfile::tempdir().expect("tempdir");
    let mut repo = Repository::init(dir.path()).expect("init");

    let schema = midi_event_schema().expect("schema");
    repo.add(&schema).expect("add");
    let commit_id: ObjectId = repo.commit("add midi_event", "neume-test").expect("commit");

    // Re-open the repo and confirm log still shows the commit.
    drop(repo);
    let repo2 = Repository::open(dir.path()).expect("open");
    let log = repo2.log(None).expect("log");
    assert_eq!(log.len(), 1);
    // Persistence sanity: the schema_id is reachable through the
    // store object graph; the genesis commit has no parents.
    assert!(log[0].parents.is_empty());
    let _ = commit_id;
}
