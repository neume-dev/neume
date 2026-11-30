//! Pure law checks for schema-level structural graph projections.

use neume_structure::{
    DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey,
    ExtensionPayload, ExtensionValue, GraphNodeProjection, GraphProjectionFidelity,
    GraphRelationProjection, GraphViewDocument, GraphViewError, ModelContextRequirements, ModelRef,
    MusicalContext, MusicalDiagram, Relation, RelationEndpoint, RelationKey, RelationKind,
    StructuralGraphProjection, TemporalContext, TheoryRef,
};

fn key(value: &str) -> ExtensionKey {
    ExtensionKey::new(value).expect("key is valid")
}

fn context() -> MusicalContext {
    let theory = TheoryRef::new("neume.graph.test.theory", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.graph.test.model",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(17),
    )
    .build()
    .expect("context is valid")
}

fn graph() -> MusicalDiagram {
    let context = context();
    let entities = ["alpha", "beta", "gamma"]
        .map(|name| {
            Entity::new(
                &context,
                EntityKey::new(format!("neume.graph.test.{name}")).expect("key is valid"),
                EntityKind::new("neume.graph.test.node").expect("kind is valid"),
                ExtensionPayload::new(),
            )
        })
        .to_vec();
    let relation = |name: &str, left: usize, right: usize| {
        Relation::new(
            &context,
            RelationKey::new(format!("neume.graph.test.{name}")).expect("key is valid"),
            RelationKind::new("neume.graph.test.edge").expect("kind is valid"),
            [
                RelationEndpoint::new(key("left"), entities[left].id()),
                RelationEndpoint::new(key("right"), entities[right].id()),
            ],
            ExtensionPayload::new(),
        )
        .expect("relation is valid")
    };
    let relations = [relation("alpha_beta", 0, 1), relation("beta_gamma", 1, 2)];
    let mut builder = MusicalDiagram::builder(&context);
    for entity in entities {
        builder.add_entity(entity).expect("entity is unique");
    }
    for relation in relations {
        builder.add_relation(relation).expect("relation is unique");
    }
    builder.build().expect("graph is valid")
}

fn schema_context(value: u64) -> ExtensionPayload {
    ExtensionPayload::from_fields([ExtensionField::new(
        key("neume.graph.test.unselected"),
        ExtensionValue::Count(value),
    )])
    .expect("context field is unique")
}

fn projection(diagram: &MusicalDiagram, offset: i64) -> StructuralGraphProjection {
    let mut nodes = diagram
        .entities()
        .enumerate()
        .map(|(index, entity)| {
            GraphNodeProjection::new(
                entity.id(),
                offset + i64::try_from(index).expect("index fits"),
                offset - i64::try_from(index).expect("index fits"),
            )
        })
        .collect::<Vec<_>>();
    nodes.reverse();
    let mut relations = diagram
        .relations()
        .map(|relation| GraphRelationProjection::new(relation.id()))
        .collect::<Vec<_>>();
    relations.reverse();
    StructuralGraphProjection::new(diagram, nodes, relations).expect("projection is complete")
}

#[test]
fn pure_decompose_rebuild_obeys_get_put_put_get_and_put_put() {
    let diagram = graph();
    let subjects = [
        GraphViewDocument::new(
            diagram.clone(),
            projection(&diagram, 10),
            schema_context(17),
        )
        .expect("document is valid"),
        GraphViewDocument::new(
            diagram.clone(),
            projection(&diagram, 20),
            schema_context(29),
        )
        .expect("document is valid"),
    ];
    let replacements = [projection(&diagram, 30), projection(&diagram, 40)];

    for subject in &subjects {
        let (focus, complement) = subject.decompose();
        assert_eq!(
            GraphViewDocument::rebuild(focus, complement).expect("GetPut rebuild succeeds"),
            *subject
        );
        for first in &replacements {
            let put = GraphViewDocument::rebuild(first.clone(), subject.decompose().1)
                .expect("first replacement succeeds");
            let (got, preserved) = put.decompose();
            assert_eq!(got, *first);
            assert_eq!(preserved, subject.decompose().1);
            for second in &replacements {
                let sequential = GraphViewDocument::rebuild(second.clone(), preserved.clone())
                    .expect("second replacement succeeds");
                let direct = GraphViewDocument::rebuild(second.clone(), subject.decompose().1)
                    .expect("direct replacement succeeds");
                assert_eq!(sequential, direct);
            }
        }
    }
}

#[test]
fn stable_ids_are_required_and_lossy_adjacency_rejects_write_back() {
    let diagram = graph();
    let document = GraphViewDocument::new(
        diagram.clone(),
        StructuralGraphProjection::canonical(&diagram),
        schema_context(53),
    )
    .expect("document is valid");
    let summary = document
        .adjacency_summary()
        .expect("adjacency can inspect graph");
    assert_eq!(summary.fidelity(), GraphProjectionFidelity::LossyReadOnly);
    assert_eq!(summary.complement().diagram(), &diagram);
    assert_eq!(summary.complement().context(), document.context());
    assert!(matches!(
        summary.write_back([]),
        Err(GraphViewError::ReadOnlyWriteBack {
            projection: "undirected_adjacency",
            ..
        })
    ));

    let mut missing = StructuralGraphProjection::canonical(&diagram)
        .nodes()
        .to_vec();
    missing.pop();
    assert!(matches!(
        StructuralGraphProjection::new(
            &diagram,
            missing,
            StructuralGraphProjection::canonical(&diagram)
                .relations()
                .to_vec()
        ),
        Err(GraphViewError::MissingNode { .. })
    ));
}
