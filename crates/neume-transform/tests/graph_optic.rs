//! Bounded executable law certification for generic graph projections.

use std::sync::Arc;

use neume_structure::{
    DeterministicSeedPath, Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey,
    ExtensionPayload, ExtensionValue, GraphNodeProjection, GraphRelationProjection,
    GraphViewDocument, ModelContextRequirements, ModelRef, MusicalContext, MusicalDiagram,
    Relation, RelationEndpoint, RelationKey, RelationKind, StructuralGraphProjection,
    TemporalContext, TheoryRef,
};
use neume_transform::{FocusRegistry, StructuralGraphOptic};

fn extension_key(value: &str) -> ExtensionKey {
    ExtensionKey::new(value).expect("key is valid")
}

fn diagram() -> MusicalDiagram {
    let theory = TheoryRef::new("neume.graph.optic.test", "1").expect("theory is valid");
    let model = ModelRef::new(
        &theory,
        "neume.graph.optic.test.model",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("model is valid");
    let context = MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(71),
    )
    .build()
    .expect("context is valid");
    let left = Entity::new(
        &context,
        EntityKey::new("neume.graph.optic.left").expect("key is valid"),
        EntityKind::new("neume.graph.optic.node").expect("kind is valid"),
        ExtensionPayload::new(),
    );
    let right = Entity::new(
        &context,
        EntityKey::new("neume.graph.optic.right").expect("key is valid"),
        EntityKind::new("neume.graph.optic.node").expect("kind is valid"),
        ExtensionPayload::new(),
    );
    let edge = Relation::new(
        &context,
        RelationKey::new("neume.graph.optic.edge").expect("key is valid"),
        RelationKind::new("neume.graph.optic.edge_kind").expect("kind is valid"),
        [
            RelationEndpoint::new(extension_key("left"), left.id()),
            RelationEndpoint::new(extension_key("right"), right.id()),
        ],
        ExtensionPayload::new(),
    )
    .expect("edge is valid");
    let mut builder = MusicalDiagram::builder(&context);
    builder.add_entity(left).expect("left is unique");
    builder.add_entity(right).expect("right is unique");
    builder.add_relation(edge).expect("edge is unique");
    builder.build().expect("diagram is valid")
}

fn context(value: u64) -> ExtensionPayload {
    ExtensionPayload::from_fields([ExtensionField::new(
        extension_key("neume.graph.optic.unselected"),
        ExtensionValue::Count(value),
    )])
    .expect("field is unique")
}

fn projection(diagram: &MusicalDiagram, offset: i64) -> StructuralGraphProjection {
    StructuralGraphProjection::new(
        diagram,
        diagram
            .entities()
            .enumerate()
            .map(|(index, entity)| {
                GraphNodeProjection::new(
                    entity.id(),
                    offset + i64::try_from(index).expect("index fits"),
                    -offset,
                )
            })
            .collect::<Vec<_>>(),
        diagram
            .relations()
            .map(|relation| GraphRelationProjection::new(relation.id()))
            .collect::<Vec<_>>(),
    )
    .expect("projection covers every stable identity")
}

#[test]
fn focus_registry_certifies_graph_get_put_put_get_put_put_and_complement() {
    let diagram = diagram();
    let subjects = [
        GraphViewDocument::new(diagram.clone(), projection(&diagram, 10), context(17))
            .expect("document is valid"),
        GraphViewDocument::new(diagram.clone(), projection(&diagram, 20), context(29))
            .expect("document is valid"),
    ];
    let replacements = [projection(&diagram, 30), projection(&diagram, 40)];
    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(
            Arc::new(StructuralGraphOptic::new()),
            &subjects,
            &replacements,
        )
        .expect("bounded graph optic laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 2);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("stable-ID graph edit succeeds");
            assert_eq!(edited.diagram(), subject.diagram());
            assert_eq!(edited.context(), subject.context());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("edited focus remains readable"),
                *replacement
            );
        }
    }
}
