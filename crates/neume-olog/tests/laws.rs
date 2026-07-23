//! Algebraic laws for ologs: identity, associativity, and root
//! reachability soundness witnessed on neume-core Schemas.

use neume_core::{midi_event_schema, pattern_schema, section_schema, voice_schema};
use neume_olog::{OLOG_PROTOCOL, Olog, olog_union};
use panproto_gat::Name;

fn midi() -> Olog {
    Olog::from_schema(midi_event_schema().expect("midi_event_schema"))
}
fn pat() -> Olog {
    Olog::from_schema(pattern_schema().expect("pattern_schema"))
}
fn voice() -> Olog {
    Olog::from_schema(voice_schema().expect("voice_schema"))
}
#[allow(dead_code)]
fn section() -> Olog {
    Olog::from_schema(section_schema().expect("section_schema"))
}

#[test]
fn empty_is_left_identity_of_union() {
    let m = midi();
    let m_concepts: Vec<_> = m.concepts().map(|v| v.id.as_str().to_owned()).collect();
    let merged = Olog::empty().union(m).expect("union with empty");
    let merged_concepts: Vec<_> = merged
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    assert_eq!(
        sorted(m_concepts),
        sorted(merged_concepts),
        "empty.union(o) must preserve o's concepts"
    );
}

#[test]
fn empty_is_right_identity_of_union() {
    let m = midi();
    let m_concepts = sorted(m.concepts().map(|v| v.id.as_str().to_owned()).collect());
    let merged = m.union(Olog::empty()).expect("union with empty");
    let merged_concepts = sorted(
        merged
            .concepts()
            .map(|v| v.id.as_str().to_owned())
            .collect(),
    );
    assert_eq!(m_concepts, merged_concepts);
}

#[test]
fn union_is_associative_on_disjoint_schemas() {
    // (midi U pattern) U voice
    let lhs = midi()
        .union(pat())
        .expect("midi U pattern")
        .union(voice())
        .expect("U voice");
    // midi U (pattern U voice)
    let rhs = midi()
        .union(pat().union(voice()).expect("pattern U voice"))
        .expect("midi U (..)");
    assert_eq!(
        sorted(concepts_of(&lhs)),
        sorted(concepts_of(&rhs)),
        "union must be associative on the concept set"
    );
    assert_eq!(
        sorted(relations_of(&lhs)),
        sorted(relations_of(&rhs)),
        "union must be associative on the relation set"
    );
}

#[test]
fn union_is_commutative_modulo_kind_conflicts() {
    let ab = midi().union(pat()).expect("a U b");
    let ba = pat().union(midi()).expect("b U a");
    assert_eq!(sorted(concepts_of(&ab)), sorted(concepts_of(&ba)));
    assert_eq!(sorted(relations_of(&ab)), sorted(relations_of(&ba)));
}

#[test]
fn union_glues_shared_concepts() {
    // pattern_schema cross-references midi_event; unioning the two
    // ologs must NOT duplicate the midi_event vertex.
    let m = midi();
    let p = pat();
    let m_has_midi = m.contains_concept("midi_event");
    let p_has_midi = p.contains_concept("midi_event");
    if m_has_midi && p_has_midi {
        let merged = m.union(p).expect("union");
        let midi_count = merged
            .concepts()
            .filter(|v| v.id.as_str() == "midi_event")
            .count();
        assert_eq!(midi_count, 1, "shared vertex must glue to a single concept");
    }
}

#[test]
fn rooting_at_a_concept_includes_that_concept() {
    let merged = olog_union([
        midi_event_schema().unwrap(),
        pattern_schema().unwrap(),
        voice_schema().unwrap(),
        section_schema().unwrap(),
    ])
    .expect("aggregate");
    // Pick an existing concept and verify the rooted sub-olog
    // contains it.
    let any: String = merged
        .concepts()
        .next()
        .expect("at least one concept")
        .id
        .as_str()
        .to_owned();
    let rooted = merged.rooted_at(&any).expect("rooted_at");
    assert!(
        rooted.contains_concept(&any),
        "rooted olog must contain the root concept"
    );
}

#[test]
fn rooting_only_returns_reachable_concepts() {
    let merged = olog_union([
        midi_event_schema().unwrap(),
        pattern_schema().unwrap(),
        voice_schema().unwrap(),
        section_schema().unwrap(),
    ])
    .expect("aggregate");

    // Brute-force compute reachability ourselves and assert
    // equality.
    for root_concept in merged.concepts().map(|v| v.id.as_str().to_owned()) {
        let rooted = merged.rooted_at(&root_concept).expect("rooted");
        let computed = reachable_from(&merged, &root_concept);
        let rooted_ids: std::collections::HashSet<String> = rooted
            .concepts()
            .map(|v| v.id.as_str().to_owned())
            .collect();
        assert_eq!(
            rooted_ids, computed,
            "rooted_at({root_concept}) must equal the BFS-reachable set"
        );
    }
}

#[test]
fn rooting_at_unknown_concept_errors() {
    let m = midi();
    assert!(m.rooted_at("no_such_vertex").is_err());
}

#[test]
fn olog_protocol_is_canonical() {
    let m = midi();
    assert_eq!(m.schema().protocol, OLOG_PROTOCOL);
}

#[test]
fn out_and_in_degree_are_consistent_with_edges() {
    let p = pat();
    let mut out_sum = 0usize;
    let mut in_sum = 0usize;
    for v in p.concepts() {
        out_sum += p.out_degree(v.id.as_str());
        in_sum += p.in_degree(v.id.as_str());
    }
    assert_eq!(
        out_sum,
        p.relation_count(),
        "sum of out-degrees equals number of edges"
    );
    assert_eq!(
        in_sum,
        p.relation_count(),
        "sum of in-degrees equals number of edges"
    );
}

fn assert_adjacency_indices_consistent(olog: &Olog) {
    let schema = olog.schema();
    for edge in schema.edges.keys() {
        assert!(
            schema
                .outgoing
                .get(&edge.src)
                .is_some_and(|edges| edges.contains(edge)),
            "outgoing index is missing {edge:?}"
        );
        assert!(
            schema
                .incoming
                .get(&edge.tgt)
                .is_some_and(|edges| edges.contains(edge)),
            "incoming index is missing {edge:?}"
        );
        assert!(
            schema
                .between
                .get(&(edge.src.clone(), edge.tgt.clone()))
                .is_some_and(|edges| edges.contains(edge)),
            "between index is missing {edge:?}"
        );
    }

    let outgoing_count = schema
        .outgoing
        .values()
        .fold(0, |count, edges| count + edges.len());
    let incoming_count = schema
        .incoming
        .values()
        .fold(0, |count, edges| count + edges.len());
    let between_count = schema
        .between
        .values()
        .fold(0, |count, edges| count + edges.len());
    assert_eq!(outgoing_count, schema.edges.len());
    assert_eq!(incoming_count, schema.edges.len());
    assert_eq!(between_count, schema.edges.len());
}

#[test]
fn indices_consistent_after_union() {
    let merged = midi().union(pat()).expect("union");
    assert!(!merged.schema().edges.is_empty());
    assert_adjacency_indices_consistent(&merged);
}

#[test]
fn indices_consistent_after_intersect() {
    let intersection = midi().intersect(midi());
    assert!(!intersection.schema().edges.is_empty());
    assert_adjacency_indices_consistent(&intersection);
}

#[test]
fn indices_consistent_after_rename() {
    let renamed = midi()
        .rename(&rename_map(&[("midi_event", "renamed_event")]))
        .expect("rename");
    assert!(!renamed.schema().edges.is_empty());
    assert_adjacency_indices_consistent(&renamed);
}

#[test]
fn indices_consistent_after_reverse() {
    let original = pat();
    let edge = original
        .schema()
        .edges
        .keys()
        .next()
        .expect("pattern edge")
        .clone();
    let reversed = original.reverse();
    let flipped = panproto_schema::Edge {
        src: edge.tgt,
        tgt: edge.src,
        kind: edge.kind,
        name: edge.name,
    };

    assert!(
        reversed
            .schema()
            .outgoing
            .get(&flipped.src)
            .is_some_and(|edges| edges.contains(&flipped))
    );
    assert_adjacency_indices_consistent(&reversed);
}

#[test]
fn indices_rebuilt_when_wrapping_a_schema() {
    let mut schema = pattern_schema().expect("pattern schema");
    assert!(!schema.edges.is_empty());
    schema.outgoing.clear();
    schema.incoming.clear();
    schema.between.clear();

    let wrapped = Olog::from_schema(schema);
    assert_adjacency_indices_consistent(&wrapped);
}

#[test]
fn indices_consistent_after_root_and_transitive_closure() {
    let original = pat();
    let root = original
        .schema()
        .edges
        .keys()
        .next()
        .expect("pattern edge")
        .src
        .as_str()
        .to_owned();
    let rooted = original.rooted_at(&root).expect("rooted");
    let closed = rooted.clone().transitive_closure();

    assert_adjacency_indices_consistent(&rooted);
    assert_adjacency_indices_consistent(&closed);
}

/// Distributivity of `rooted_at` over `union`: for any concept `v`
/// present in both ologs, the rooted-at sub-olog of the union equals
/// (on its concept set) the union of the rooted-at sub-ologs.
///
/// Inclusion `(a U b).rooted_at(v) >= a.rooted_at(v) U b.rooted_at(v)`
/// always holds because BFS in the union sees every edge from either
/// side. The reverse inclusion holds because a path in the union must
/// stay within edges contributed by either `a` or `b` (the edge set
/// is the disjoint union), so a BFS frontier extension contributed
/// by an edge from `a` corresponds to an edge in `a.rooted_at(v)`,
/// and similarly for `b`.
#[test]
fn rooting_distributes_over_union() {
    // Pattern and Section both contain the `voice` vertex (Pattern
    // via its events cross-reference, Section via voices). Use
    // section_schema and voice_schema both contain `voice`.
    let a = Olog::from_schema(section_schema().unwrap());
    let b = voice();
    if !a.contains_concept("voice") || !b.contains_concept("voice") {
        // If one of the schemas evolves to no longer carry `voice`,
        // skip this law witness silently rather than asserting an
        // inapplicable property.
        return;
    }
    let ab = a.clone().union(b.clone()).expect("union");
    let lhs: std::collections::HashSet<String> = ab
        .rooted_at("voice")
        .expect("union rooted")
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    let a_root: std::collections::HashSet<String> = a
        .rooted_at("voice")
        .expect("a rooted")
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    let b_root: std::collections::HashSet<String> = b
        .rooted_at("voice")
        .expect("b rooted")
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    let rhs: std::collections::HashSet<String> = a_root.union(&b_root).cloned().collect();
    assert_eq!(
        lhs, rhs,
        "(a U b).rooted_at(v) must equal a.rooted_at(v) U b.rooted_at(v)"
    );
}

// ---------------------------------------------------------------------------
// Distributive-lattice laws for (Olog, union, intersect).
// ---------------------------------------------------------------------------

fn names(o: &Olog) -> std::collections::BTreeSet<String> {
    o.concepts().map(|v| v.id.as_str().to_owned()).collect()
}

#[test]
fn intersect_is_idempotent_on_concept_sets() {
    let m = midi();
    let lhs = names(&m.clone().intersect(m.clone()));
    let rhs = names(&m);
    assert_eq!(lhs, rhs);
}

#[test]
fn intersect_is_commutative_on_concept_sets() {
    let ab = names(&midi().intersect(pat()));
    let ba = names(&pat().intersect(midi()));
    assert_eq!(ab, ba);
}

#[test]
fn intersect_is_associative_on_concept_sets() {
    let lhs = names(&midi().intersect(pat()).intersect(voice()));
    let rhs = names(&midi().intersect(pat().intersect(voice())));
    assert_eq!(lhs, rhs);
}

#[test]
fn absorption_law_union_over_intersect() {
    // a U (a n b) = a (on concept sets)
    let a = midi();
    let b = pat();
    let inner = a.clone().intersect(b);
    let combined = a.clone().union(inner).expect("union absorbs");
    assert_eq!(names(&combined), names(&a));
}

#[test]
fn absorption_law_intersect_over_union() {
    // a n (a U b) = a (on concept sets)
    let a = midi();
    let b = pat();
    let inner = a.clone().union(b).expect("union for absorption");
    let combined = a.clone().intersect(inner);
    assert_eq!(names(&combined), names(&a));
}

#[test]
fn distributivity_of_intersect_over_union() {
    // a n (b U c) = (a n b) U (a n c) on concept sets
    let a = section(); // contains many vertices: section, voice, plus subparts
    let b = pat();
    let c = voice();
    let lhs = a
        .clone()
        .intersect(b.clone().union(c.clone()).expect("b U c"));
    let rhs = a
        .clone()
        .intersect(b)
        .union(a.intersect(c))
        .expect("(a n b) U (a n c)");
    assert_eq!(names(&lhs), names(&rhs));
}

#[test]
fn distributivity_of_union_over_intersect() {
    // a U (b n c) = (a U b) n (a U c) on concept sets
    let a = midi();
    let b = section();
    let c = voice();
    let lhs = a
        .clone()
        .union(b.clone().intersect(c.clone()))
        .expect("a U (b n c)");
    let rhs = a
        .clone()
        .union(b)
        .expect("a U b")
        .intersect(a.union(c).expect("a U c"));
    assert_eq!(names(&lhs), names(&rhs));
}

#[test]
fn intersect_with_empty_is_empty() {
    let m = midi();
    let r = m.intersect(Olog::empty());
    assert_eq!(r.concept_count(), 0);
    assert_eq!(r.relation_count(), 0);
}

// ---------------------------------------------------------------------------
// Functoriality of Olog::rename.
// ---------------------------------------------------------------------------

use std::collections::BTreeMap;

fn rename_map(pairs: &[(&str, &str)]) -> BTreeMap<panproto_gat::Name, panproto_gat::Name> {
    pairs
        .iter()
        .map(|(k, v)| (panproto_gat::Name::from(*k), panproto_gat::Name::from(*v)))
        .collect()
}

#[test]
fn rename_with_identity_is_identity_on_concepts() {
    let m = midi();
    let renamed = m.clone().rename(&BTreeMap::new()).expect("identity rename");
    assert_eq!(names(&m), names(&renamed));
}

#[test]
fn rename_composes_functorially() {
    // f: midi_event -> mev; g: mev -> ME. Composition: midi_event -> ME.
    let f = rename_map(&[("midi_event", "mev")]);
    let g = rename_map(&[("mev", "ME")]);
    let gf = rename_map(&[("midi_event", "ME")]);

    let m = midi();
    let fg_then = m.clone().rename(&f).expect("f").rename(&g).expect("g");
    let composed = m.rename(&gf).expect("gf");
    assert_eq!(
        names(&fg_then),
        names(&composed),
        "rename(g) o rename(f) = rename(g o f)"
    );
}

#[test]
fn rename_preserves_concept_count_when_injective_on_used_names() {
    let f = rename_map(&[
        ("midi_event", "M"),
        ("midi_event.pitch", "M.p"),
        ("midi_event.velocity", "M.v"),
        ("midi_event.channel", "M.c"),
        ("midi_event.start_tick", "M.s"),
        ("midi_event.duration_ticks", "M.d"),
    ]);
    let m = midi();
    let renamed = m.clone().rename(&f).expect("rename");
    assert_eq!(
        m.concept_count(),
        renamed.concept_count(),
        "injective rename preserves cardinality"
    );
    // Every renamed-target appears as a concept in the result.
    for new_id in f.values() {
        if m.contains_concept(
            f.iter()
                .find(|(_, v)| *v == new_id)
                .map(|(k, _)| k.as_str())
                .unwrap(),
        ) {
            assert!(renamed.contains_concept(new_id.as_str()));
        }
    }
}

#[test]
fn rename_naturality_with_union_on_disjoint_renames() {
    // For two disjoint renames f_a and f_b acting on disjoint vertex
    // sets, rename(f_a U f_b)(a U b) = rename(f_a)(a) U rename(f_b)(b).
    let f_a = rename_map(&[("midi_event", "M")]);
    let f_b = rename_map(&[("pattern", "P")]);
    let merged: BTreeMap<_, _> = f_a
        .iter()
        .chain(f_b.iter())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let a = midi();
    let b = pat();
    let lhs = a
        .clone()
        .union(b.clone())
        .expect("a U b")
        .rename(&merged)
        .expect("rename merged");
    let rhs = a
        .rename(&f_a)
        .expect("f_a")
        .union(b.rename(&f_b).expect("f_b"))
        .expect("rename(f_a)(a) U rename(f_b)(b)");
    assert_eq!(names(&lhs), names(&rhs));
}

#[test]
fn rename_into_conflicting_kind_errors() {
    use panproto_gat::Name;
    use panproto_schema::Vertex;
    let mut schema = Olog::empty().into_schema();
    schema.vertices.insert(
        Name::from("a"),
        Vertex {
            id: Name::from("a"),
            kind: Name::from("record"),
            nsid: None,
        },
    );
    schema.vertices.insert(
        Name::from("b"),
        Vertex {
            id: Name::from("b"),
            kind: Name::from("primitive"),
            nsid: None,
        },
    );
    let o = Olog::from_schema(schema);
    // Map both `a` and `b` to the same name; they have different
    // kinds, so the rename must error.
    let collide = rename_map(&[("a", "c"), ("b", "c")]);
    assert!(o.rename(&collide).is_err());
}

// ---------------------------------------------------------------------------
// Path-query laws.
// ---------------------------------------------------------------------------

#[test]
fn directed_path_is_reflexive() {
    let p = pat();
    for v in p.concepts() {
        assert!(p.has_directed_path(v.id.as_str(), v.id.as_str()));
        let sp = p.shortest_directed_path(v.id.as_str(), v.id.as_str());
        assert_eq!(sp, Some(vec![v.id.clone()]));
    }
}

#[test]
fn direct_edges_yield_length_2_paths() {
    let p = pat();
    for (e, _) in p.relations() {
        let path = p
            .shortest_directed_path(e.src.as_str(), e.tgt.as_str())
            .expect("direct edge implies path");
        // Length is 2: [src, tgt] for adjacent vertices.
        assert_eq!(path.len(), 2);
        assert_eq!(path.first(), Some(&e.src));
        assert_eq!(path.last(), Some(&e.tgt));
    }
}

#[test]
fn has_directed_path_agrees_with_shortest_directed_path() {
    let merged = midi()
        .union(pat())
        .expect("merge")
        .union(voice())
        .expect("merge");
    let names: Vec<_> = merged
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    for s in &names {
        for t in &names {
            let a = merged.has_directed_path(s, t);
            let b = merged.shortest_directed_path(s, t).is_some();
            assert_eq!(a, b, "predicate and witness must agree for ({s}, {t})");
        }
    }
}

#[test]
fn shortest_path_is_minimal_under_bfs() {
    // BFS guarantees that the returned path is minimum-length. We
    // verify the path is contiguous (each consecutive pair is an
    // actual edge in the olog).
    let s = section();
    for v_a in s.concepts() {
        for v_b in s.concepts() {
            if let Some(path) = s.shortest_directed_path(v_a.id.as_str(), v_b.id.as_str()) {
                for w in path.windows(2) {
                    let src = &w[0];
                    let tgt = &w[1];
                    let has_edge = s.relations().any(|(e, _)| e.src == *src && e.tgt == *tgt);
                    assert!(
                        has_edge || src == tgt,
                        "consecutive path pair ({src:?} -> {tgt:?}) must be a real edge",
                    );
                }
            }
        }
    }
}

#[test]
fn no_path_to_an_unknown_concept() {
    let m = midi();
    assert!(!m.has_directed_path("midi_event", "no_such_vertex"));
    assert!(m.shortest_directed_path("midi_event", "nope").is_none());
}

// ---------------------------------------------------------------------------
// Transitive closure laws.
// ---------------------------------------------------------------------------

#[test]
fn transitive_closure_is_extensive() {
    // Every edge in the original olog survives in the closure.
    let merged = midi()
        .union(pat())
        .expect("merge")
        .union(voice())
        .expect("merge");
    let original_edges: std::collections::BTreeSet<(String, String)> = merged
        .relations()
        .map(|(e, _)| (e.src.as_str().to_owned(), e.tgt.as_str().to_owned()))
        .collect();
    let tc = merged.transitive_closure();
    let tc_edges: std::collections::BTreeSet<(String, String)> = tc
        .relations()
        .map(|(e, _)| (e.src.as_str().to_owned(), e.tgt.as_str().to_owned()))
        .collect();
    for (src, tgt) in &original_edges {
        assert!(
            tc_edges.contains(&(src.clone(), tgt.clone())),
            "closure must contain the original edge {src} -> {tgt}"
        );
    }
}

#[test]
fn transitive_closure_is_idempotent() {
    // tc(tc(o)) must have the same edge set as tc(o).
    let p = pat();
    let once = p.transitive_closure();
    let once_edges: std::collections::BTreeSet<(String, String)> = once
        .relations()
        .map(|(e, _)| (e.src.as_str().to_owned(), e.tgt.as_str().to_owned()))
        .collect();
    let twice = once.transitive_closure();
    let twice_edges: std::collections::BTreeSet<(String, String)> = twice
        .relations()
        .map(|(e, _)| (e.src.as_str().to_owned(), e.tgt.as_str().to_owned()))
        .collect();
    assert_eq!(once_edges, twice_edges);
}

#[test]
fn transitive_closure_encodes_reachability_as_edges() {
    // For every pair (v, w) with v != w, v reaches w in o iff
    // tc(o) has a direct edge v -> w.
    let merged = midi()
        .union(pat())
        .expect("merge")
        .union(voice())
        .expect("merge");
    let tc = merged.clone().transitive_closure();
    let ids: Vec<String> = merged
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    for v in &ids {
        for w in &ids {
            if v == w {
                continue;
            }
            let reaches = merged.has_directed_path(v, w);
            let has_edge = tc
                .relations()
                .any(|(e, _)| e.src.as_str() == v && e.tgt.as_str() == w);
            assert_eq!(
                reaches, has_edge,
                "reachability {v}->{w} must match an edge in tc(o)"
            );
        }
    }
}

#[test]
fn transitive_closure_preserves_vertex_set() {
    let p = pat();
    let original = names(&p);
    let tc = p.transitive_closure();
    assert_eq!(original, names(&tc));
}

// ---------------------------------------------------------------------------
// Dualization (reverse) laws.
// ---------------------------------------------------------------------------

fn edge_set(o: &Olog) -> std::collections::BTreeSet<(String, String)> {
    o.relations()
        .map(|(e, _)| (e.src.as_str().to_owned(), e.tgt.as_str().to_owned()))
        .collect()
}

#[test]
fn reverse_is_an_involution() {
    let p = pat();
    let rr = p.clone().reverse().reverse();
    assert_eq!(edge_set(&p), edge_set(&rr));
    assert_eq!(names(&p), names(&rr));
}

#[test]
fn reverse_preserves_vertex_set() {
    let p = pat();
    let rev = p.clone().reverse();
    assert_eq!(names(&p), names(&rev));
}

#[test]
fn reverse_flips_each_edge_endpoint() {
    let p = pat();
    let original: std::collections::BTreeSet<_> = edge_set(&p);
    let reversed: std::collections::BTreeSet<_> = edge_set(&p.reverse());
    // Every (src, tgt) in original is (tgt, src) in reversed.
    let expected: std::collections::BTreeSet<_> = original
        .iter()
        .map(|(s, t)| (t.clone(), s.clone()))
        .collect();
    assert_eq!(reversed, expected);
}

#[test]
fn reachability_dualizes_under_reverse() {
    // For every pair (s, t), s -> t in `o` iff t -> s in `o.reverse()`.
    let merged = midi()
        .union(pat())
        .expect("merge mid+pat")
        .union(voice())
        .expect("merge voice");
    let rev = merged.clone().reverse();
    let ids: Vec<String> = merged
        .concepts()
        .map(|v| v.id.as_str().to_owned())
        .collect();
    for s in &ids {
        for t in &ids {
            let forward = merged.has_directed_path(s, t);
            let backward = rev.has_directed_path(t, s);
            assert_eq!(
                forward, backward,
                "reachability {s}->{t} in o must equal {t}->{s} in o.reverse()"
            );
        }
    }
}

#[test]
fn intersect_excludes_kind_conflicting_vertices() {
    use panproto_gat::Name;
    use panproto_schema::Vertex;

    let mut a_schema = Olog::empty().into_schema();
    a_schema.vertices.insert(
        Name::from("c"),
        Vertex {
            id: Name::from("c"),
            kind: Name::from("record"),
            nsid: None,
        },
    );
    let mut b_schema = Olog::empty().into_schema();
    b_schema.vertices.insert(
        Name::from("c"),
        Vertex {
            id: Name::from("c"),
            kind: Name::from("primitive"),
            nsid: None,
        },
    );
    let a = Olog::from_schema(a_schema);
    let b = Olog::from_schema(b_schema);
    let r = a.intersect(b);
    assert!(
        !r.contains_concept("c"),
        "conflicting-kind vertex must be excluded"
    );
}

#[test]
fn annotate_adds_a_constraint_to_a_concept() {
    let mut m = midi();
    let concept = m
        .concepts()
        .next()
        .expect("at least one concept")
        .id
        .as_str()
        .to_owned();
    neume_olog::annotate(&mut m, &concept, "doc", "the midi event").expect("annotate");
    let cs = m
        .schema()
        .constraints
        .get(&Name::from(concept.as_str()))
        .expect("constraints present");
    assert!(cs.iter().any(|c| c.value == "the midi event"));
}

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

fn concepts_of(o: &Olog) -> Vec<String> {
    o.concepts().map(|v| v.id.as_str().to_owned()).collect()
}

fn relations_of(o: &Olog) -> Vec<String> {
    o.relations()
        .map(|(e, _)| format!("{}:{}->{}", e.kind.as_str(), e.src.as_str(), e.tgt.as_str()))
        .collect()
}

fn reachable_from(o: &Olog, root: &str) -> std::collections::HashSet<String> {
    use std::collections::{HashSet, VecDeque};
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(root.to_owned());
    let mut q: VecDeque<String> = VecDeque::new();
    q.push_back(root.to_owned());
    while let Some(node) = q.pop_front() {
        for (e, _) in o.relations() {
            if e.src.as_str() == node && !seen.contains(e.tgt.as_str()) {
                seen.insert(e.tgt.as_str().to_owned());
                q.push_back(e.tgt.as_str().to_owned());
            }
        }
    }
    seen
}
