//! Predicate-driven bisect over the commit DAG: soundness,
//! minimality, and log-time properties.

use neume_core::{midi_event_schema, pattern_schema, section_schema, voice_schema};
use neume_history::History;
use panproto_gat::Name;

#[test]
fn bisect_finds_the_introducing_commit_of_a_vertex() {
    // Linear chain of 10 commits, alternating distinct schemas so
    // panproto-vcs records a real diff at every step. Indices 0..5
    // carry schemas without a `voice` vertex; indices 5..10 carry
    // schemas that do. Hence the introducing commit is index 5.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    let midi = midi_event_schema().expect("midi");
    let pat = pattern_schema().expect("pattern");
    let voice = voice_schema().expect("voice");
    let section = section_schema().expect("section");

    let no_voice = [&midi, &pat];
    let has_voice = [&voice, &section];

    let mut revs = Vec::new();
    for i in 0..5 {
        let s = no_voice[i % 2];
        revs.push(
            h.commit_schema(s, &format!("good {i}"), "alice")
                .expect("commit good"),
        );
    }
    for i in 0..5 {
        let s = has_voice[i % 2];
        revs.push(
            h.commit_schema(s, &format!("bad {i}"), "bob")
                .expect("commit bad"),
        );
    }

    let good = revs[0];
    let bad = revs[9];
    let result = h
        .bisect(good, bad, |schema| {
            schema.vertices.contains_key(&Name::from("voice"))
        })
        .expect("bisect");

    // Soundness: the predicate holds at the result.
    let s_result = h.schema_at(result).expect("schema_at result");
    assert!(s_result.vertices.contains_key(&Name::from("voice")));

    // Minimality: the result is index 5 — the first commit whose
    // schema is the voice schema. We don't assert the exact id
    // because revisions are content-addressed and the bisect path
    // computes its own indexing, but we *can* assert minimality by
    // walking parents: the parent of the result must NOT contain
    // the vertex.
    let parents = h
        .revisions()
        .unwrap()
        .into_iter()
        .find(|r| r.revision == result)
        .expect("result in revisions")
        .parents;
    assert_eq!(
        parents.len(),
        1,
        "linear chain; result should have one parent"
    );
    let parent_schema = h.schema_at(parents[0]).expect("parent schema");
    assert!(
        !parent_schema.vertices.contains_key(&Name::from("voice")),
        "parent of the introducing commit must not contain the vertex"
    );
}

#[test]
fn bisect_with_adjacent_good_bad_returns_bad() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");
    let good = h
        .commit_schema(&midi_event_schema().unwrap(), "g", "a")
        .unwrap();
    let bad = h.commit_schema(&voice_schema().unwrap(), "b", "a").unwrap();

    let result = h
        .bisect(good, bad, |s| s.vertices.contains_key(&Name::from("voice")))
        .expect("bisect");
    assert_eq!(result, bad);
}

#[test]
fn bisect_log_time_step_bound() {
    // 16-commit linear chain: bisect must converge in at most
    // ceil(log2(16)) + 1 = 5 predicate evaluations.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    let midi = midi_event_schema().expect("midi");
    let pat = pattern_schema().expect("pattern");
    let voice = voice_schema().expect("voice");
    let section = section_schema().expect("section");

    let no_section = [&midi, &pat];

    let mut revs = Vec::new();
    for i in 0..8 {
        let s = no_section[i % 2];
        revs.push(
            h.commit_schema(s, &format!("good {i}"), "a")
                .expect("commit good"),
        );
    }
    // Strict alternation in the "bad" half: every commit toggles
    // between section and voice, so each is a real diff against
    // the previous one, while the vertex `section` first appears
    // at index 8 (when section is staged).
    let bad_seq = [
        &section, &voice, &section, &voice, &section, &voice, &section, &voice,
    ];
    for (i, s) in bad_seq.iter().enumerate() {
        revs.push(
            h.commit_schema(s, &format!("bad {i}"), "a")
                .expect("commit bad"),
        );
    }

    let mut evaluations = 0usize;
    let result = h
        .bisect(revs[0], revs[15], |s| {
            evaluations += 1;
            s.vertices.contains_key(&Name::from("section"))
        })
        .expect("bisect");

    // log2(16) = 4; with the start step that's at most 5.
    assert!(
        evaluations <= 5,
        "bisect over 16 commits should take at most 5 predicate evaluations; took {evaluations}"
    );

    // Soundness still holds.
    let s = h.schema_at(result).expect("schema_at");
    assert!(s.vertices.contains_key(&Name::from("section")));
}
