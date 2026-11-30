//! Capstone integration: exercise the full History + Olog pipeline
//! end-to-end through a representative composition-evolution scenario.
//!
//! The test walks an entire panproto-vcs lifecycle:
//!
//! 1. Initialise a fresh history.
//! 2. Commit a sequence of schemas representing a composition under
//!    iterative development.
//! 3. Branch off an alternative arrangement at a known baseline.
//! 4. Diverge: add commits on both branches.
//! 5. Merge the alternative back into the main line.
//! 6. Bisect to recover the introducing revision of a specific
//!    concept (a "blame" probe via binary search).
//! 7. Project the final HEAD's schema into an Olog presentation graph.
//! 8. Verify the union-of-all-revisions olog covers every concept
//!    that any revision ever carried.
//!
//! This is the closest end-to-end witness of the workspace plan's
//! panproto-vcs+olog story available at the library level: every
//! method on `History` and the principal structural Olog operations exercised in a
//! single linear scenario, with the invariants of each step asserted
//! against the others.

use neume_core::{
    album_schema, composition_schema, midi_event_schema, pattern_schema, section_schema,
    voice_schema,
};
use neume_history::History;
use neume_olog::Olog;
use panproto_gat::Name;

#[test]
fn capstone_composition_lifecycle_through_history_and_olog() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut h = History::init(dir.path()).expect("init");

    // --- step 1: baseline commits, building up a composition's
    // structural surface one schema at a time. ---
    let r_midi = h
        .commit_schema(
            &midi_event_schema().expect("midi"),
            "introduce midi_event",
            "composer",
        )
        .expect("c1");
    let r_pat = h
        .commit_schema(
            &pattern_schema().expect("pattern"),
            "introduce pattern",
            "composer",
        )
        .expect("c2");
    let baseline = h
        .commit_schema(
            &voice_schema().expect("voice"),
            "introduce voice",
            "composer",
        )
        .expect("c3 (baseline)");

    // Linear-chain invariant: every step except the first is an
    // ancestor of every later step.
    assert!(h.is_ancestor(r_midi, r_pat).expect("ancestor mp"));
    assert!(h.is_ancestor(r_midi, baseline).expect("ancestor mb"));
    assert!(h.is_ancestor(r_pat, baseline).expect("ancestor pb"));
    assert!(!h.is_ancestor(baseline, r_midi).expect("strict order"));

    // --- step 2: branch an alternative arrangement off the baseline. ---
    h.branch("alt-arrangement", baseline)
        .expect("branch alt-arrangement");

    // --- step 3: continue main with section + composition. ---
    let main_sec = h
        .commit_schema(
            &section_schema().expect("section"),
            "main: add section",
            "composer",
        )
        .expect("main: section");
    let main_comp = h
        .commit_schema(
            &composition_schema().expect("composition"),
            "main: add composition",
            "composer",
        )
        .expect("main: composition");

    // --- step 4: switch to alt and commit a single album-schema-only
    // arrangement (a thematic divergence). ---
    h.checkout("alt-arrangement")
        .expect("checkout alt-arrangement");
    let alt_album = h
        .commit_schema(
            &album_schema().expect("album"),
            "alt: collect into album",
            "arranger",
        )
        .expect("alt: album");

    // The branches share the baseline as their lowest common
    // ancestor (the merge base).
    assert_eq!(
        h.merge_base(main_comp, alt_album).expect("merge_base"),
        Some(baseline),
        "merge base of main_comp and alt_album must be the baseline"
    );

    // --- step 5: switch back to main and merge alt-arrangement in. ---
    h.checkout("main").expect("checkout main");
    let outcome = h
        .merge("alt-arrangement", "composer")
        .expect("merge alt-arrangement");
    assert!(
        outcome.is_clean(),
        "merge must be clean; got conflicts: {:?}",
        outcome.conflicts
    );

    // --- step 6: bisect to find the introducing commit of the
    // `composition` vertex, which we know appeared at main_comp. ---
    let found = h
        .bisect(r_midi, main_comp, |schema| {
            schema.vertices.contains_key(&Name::from("composition"))
        })
        .expect("bisect");
    assert_eq!(
        found, main_comp,
        "bisect should pinpoint main_comp as the introducing revision of `composition`"
    );

    // --- step 7: olog at HEAD. Each schema commit replaces the
    // schema entirely, so HEAD's olog is the three-way merge of the
    // composition_schema (main tip) and the album_schema (alt tip)
    // over the baseline (voice_schema). The merge result must
    // contain the top-level concepts from both sides. ---
    let head_revs = h.revisions().expect("revisions");
    let head = head_revs[0].revision;
    let head_olog = h.olog_at(head).expect("olog_at HEAD");
    for expected in ["composition", "album"] {
        assert!(
            head_olog.contains_concept(expected),
            "HEAD olog must contain `{expected}` after merge; got concepts: {:?}",
            head_olog
                .concepts()
                .map(|v| v.id.as_str().to_owned())
                .collect::<Vec<_>>()
        );
    }

    // --- step 8: the union-of-all-revisions olog accumulates every
    // concept any revision ever carried. The voice concept was
    // present at the baseline (voice_schema was committed there) so
    // it must appear in the union olog even if it was displaced
    // from HEAD by the merge. ---
    let union_olog = h.olog_of_all_revisions().expect("olog union");
    assert!(
        union_olog.contains_concept("voice"),
        "union olog must retain `voice` from the baseline commit"
    );
    assert!(
        union_olog.contains_concept("midi_event"),
        "union olog must retain `midi_event` from the genesis commit"
    );
    let head_concepts: std::collections::BTreeSet<String> = head_olog
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    let union_concepts: std::collections::BTreeSet<String> = union_olog
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    assert!(
        head_concepts.is_subset(&union_concepts),
        "HEAD olog concepts must be a subset of the union olog"
    );

    // The path through the commit DAG from r_midi to main_comp is
    // the linear chain (r_midi, r_pat, baseline, main_sec, main_comp).
    let path = h.path(r_midi, main_comp).expect("path");
    assert_eq!(path.len(), 5);
    assert_eq!(path.first(), Some(&r_midi));
    assert_eq!(path[1], r_pat);
    assert_eq!(path[2], baseline);
    assert_eq!(path[3], main_sec);
    assert_eq!(path.last(), Some(&main_comp));

    // The path's one-step diffs decompose the composite diff
    // (sound: every vertex added by diff(r_midi, main_comp) appears
    // in at least one path step).
    let composite = h.diff(r_midi, main_comp).expect("composite diff");
    let steps = h.path_diffs(r_midi, main_comp).expect("path diffs");
    let any_step_added: std::collections::BTreeSet<String> = steps
        .iter()
        .flat_map(|s| s.added_vertices.iter().cloned())
        .collect();
    for v in &composite.added_vertices {
        assert!(
            any_step_added.contains(v),
            "composite-added vertex `{v}` must appear in a step diff"
        );
    }

    // --- step 9: DOT rendering of the HEAD olog is deterministic and
    // contains every concept's id. ---
    let dot_once = neume_olog::to_dot(&head_olog);
    let dot_twice = neume_olog::to_dot(&head_olog);
    assert_eq!(dot_once, dot_twice, "DOT rendering must be deterministic");
    for v in head_olog.concepts() {
        assert!(
            dot_once.contains(v.id.as_str()),
            "DOT output missing concept `{}`",
            v.id.as_str()
        );
    }

    // --- step 10: olog reverse + transitive closure on HEAD compose
    // soundly: every reachable pair in head_olog appears as a direct
    // edge after applying transitive_closure to it. ---
    let tc = head_olog.clone().transitive_closure();
    let ids: Vec<String> = head_olog
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    for v in &ids {
        for w in &ids {
            if v == w {
                continue;
            }
            if head_olog.has_directed_path(v, w) {
                assert!(
                    tc.relations()
                        .any(|(e, _)| e.src.as_str() == v && e.tgt.as_str() == w),
                    "tc(HEAD olog) must carry direct edge {v}->{w}"
                );
            }
        }
    }

    // The final state's olog is a non-empty, fully-protocol-tagged
    // Olog instance.
    assert!(head_olog.concept_count() > 0);
    assert_eq!(head_olog.schema().protocol, neume_olog::OLOG_PROTOCOL);
    let _ = Olog::empty(); // type-check witness that Olog is in scope
}
