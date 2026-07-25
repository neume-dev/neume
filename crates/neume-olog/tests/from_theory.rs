//! Projection of `panproto_gat::Theory` into an olog.

use neume_olog::Olog;

#[test]
fn group_theory_projects_to_one_sort_and_three_morphism_classes() {
    let th = neume_cat::theories::group::theory();
    let olog = Olog::from_theory(&th);

    // Exactly one sort: Carrier.
    assert_eq!(olog.concept_count(), 1);
    let carrier_name = th.sorts[0].name.as_ref();
    assert!(olog.contains_concept(carrier_name));

    // Operations: identity (nullary, 0 edges), op (binary, 2 edges:
    // both Carrier -> Carrier), inverse (unary, 1 edge: Carrier ->
    // Carrier). Total: 3 edges in the olog.
    assert_eq!(olog.relation_count(), 3);

    // Every edge is from Carrier to Carrier; check the kinds present.
    let kinds: std::collections::BTreeSet<String> = olog
        .relations()
        .map(|(_, k)| k.as_str().to_owned())
        .collect();
    assert!(kinds.contains("op"));
    assert!(kinds.contains("inverse"));
    // identity is nullary, so should NOT contribute an edge.
    assert!(!kinds.contains("identity"));
}

#[test]
fn group_theory_each_operation_contributes_one_edge_per_input() {
    let th = neume_cat::theories::group::theory();
    let olog = Olog::from_theory(&th);
    let mut by_kind: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (_, k) in olog.relations() {
        *by_kind.entry(k.as_str().to_owned()).or_default() += 1;
    }
    // Each operation contributes exactly its arity many edges.
    for op in &th.ops {
        let arity = op.inputs.len();
        let count = by_kind.get(op.name.as_ref()).copied().unwrap_or(0);
        assert_eq!(
            count, arity,
            "operation `{}` should contribute {} edges, got {}",
            op.name, arity, count
        );
    }
}

#[test]
fn theory_projection_builds_adjacency_indices() {
    let th = neume_cat::theories::group::theory();
    let olog = Olog::from_theory(&th);
    let schema = olog.schema();

    assert_eq!(
        schema
            .outgoing
            .values()
            .fold(0, |count, edges| count + edges.len()),
        schema.edges.len()
    );
    assert_eq!(
        schema
            .incoming
            .values()
            .fold(0, |count, edges| count + edges.len()),
        schema.edges.len()
    );
    assert_eq!(
        schema
            .between
            .values()
            .fold(0, |count, edges| count + edges.len()),
        schema.edges.len()
    );
}

#[test]
fn theory_projection_uses_sort_kind() {
    let th = neume_cat::theories::group::theory();
    let olog = Olog::from_theory(&th);
    for v in olog.concepts() {
        assert_eq!(v.kind.as_str(), "sort");
    }
}

#[test]
fn theory_projection_assigns_correct_olog_protocol() {
    let th = neume_cat::theories::group::theory();
    let olog = Olog::from_theory(&th);
    assert_eq!(olog.schema().protocol, neume_olog::OLOG_PROTOCOL);
}

/// Sweep every theory bundled by `neume-cat::theories` through
/// `Olog::from_theory` and check three well-formedness invariants:
///
/// 1. every concept appears at most once (handled by the underlying
///    HashMap, but verified via `concept_count == |distinct ids|`);
/// 2. every edge endpoint resolves to a declared vertex (`Olog`'s
///    construction skips dangling endpoints, but we verify nothing
///    survived that shouldn't);
/// 3. the total edge count equals the sum of arities over operations
///    whose every input sort and output sort were declared in this
///    theory's own `sorts` list (operations referencing inherited
///    sorts contribute 0 because the projection skips them).
#[test]
fn every_bundled_theory_projects_to_a_wellformed_olog() {
    use neume_cat::theories;
    let theories: Vec<(&str, panproto_gat::Theory)> = vec![
        ("group", theories::group::theory()),
        ("group_action", theories::group_action::theory()),
        ("gis", theories::gis::theory()),
        ("groupoid", theories::groupoid::theory()),
        ("lattice", theories::lattice::theory()),
        ("cyclic_tower", theories::cyclic_tower::theory()),
        ("default_merge", theories::default_merge::theory()),
        ("ensemble_operad", theories::ensemble_operad::theory()),
        (
            "temporal_media_algebra",
            theories::temporal_media_algebra::theory(),
        ),
        ("functor", theories::functor::theory()),
        ("monad", theories::monad::theory()),
        ("comonad", theories::comonad::theory()),
        ("applicative", theories::applicative::theory()),
        ("articulation", theories::articulation::theory()),
        ("coalgebra", theories::coalgebra::theory()),
        ("dynamics", theories::dynamics::theory()),
        ("sample_bank", theories::sample_bank::theory()),
        ("section_metadata", theories::section_metadata::theory()),
        ("time_pattern", theories::time_pattern::theory()),
        ("timeline_meter", theories::timeline_meter::theory()),
    ];

    for (label, th) in &theories {
        let olog = Olog::from_theory(th);

        // (1) Vertex count equals number of declared sorts.
        assert_eq!(
            olog.concept_count(),
            th.sorts.len(),
            "theory `{label}`: |concepts| ({}) != |sorts| ({})",
            olog.concept_count(),
            th.sorts.len()
        );

        // (2) Every edge endpoint is a vertex in this olog.
        for (edge, _) in olog.relations() {
            assert!(
                olog.contains_concept(edge.src.as_str()),
                "theory `{label}`: edge src `{}` not a vertex",
                edge.src.as_str()
            );
            assert!(
                olog.contains_concept(edge.tgt.as_str()),
                "theory `{label}`: edge tgt `{}` not a vertex",
                edge.tgt.as_str()
            );
        }

        // (3) Edge count equals the sum of arities over operations
        // whose input sorts and output sort all resolve to declared
        // vertices.
        let declared: std::collections::HashSet<&str> =
            th.sorts.iter().map(|s| s.name.as_ref()).collect();
        let mut expected_edges = 0usize;
        for op in &th.ops {
            let out_ok = declared.contains(op.output.head().as_ref());
            for (_param, input_sort_expr, _imp) in &op.inputs {
                if out_ok && declared.contains(input_sort_expr.head().as_ref()) {
                    expected_edges += 1;
                }
            }
        }
        assert_eq!(
            olog.relation_count(),
            expected_edges,
            "theory `{label}`: |edges| ({}) != Σ arity over fully-resolved ops ({})",
            olog.relation_count(),
            expected_edges
        );
    }
}

#[test]
fn temporal_media_algebra_projects_to_one_sort_with_seq_and_par_edges() {
    let th = neume_cat::theories::temporal_media_algebra::theory();
    let olog = Olog::from_theory(&th);
    // The temporal-media algebra carries a single media sort plus seq/par
    // operations. Every input and output is that sort, so the olog has one
    // vertex and a number of edges equal to the total arity across ops.
    let total_arity: usize = th.ops.iter().map(|o| o.inputs.len()).sum();
    assert_eq!(olog.concept_count(), th.sorts.len());
    assert_eq!(olog.relation_count(), total_arity);
}
