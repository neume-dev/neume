//! Identity-preserving olog projection for shared analytical hierarchies.

use std::collections::BTreeMap;

use neume_hierarchy::{HierarchyNodeId, SharedHierarchyDag, SharedHierarchyNode};
use neume_olog::hierarchy_dag_olog;

fn id(value: &str) -> HierarchyNodeId {
    HierarchyNodeId::new(value).unwrap()
}

#[test]
fn olog_projection_keeps_one_vertex_for_a_shared_node() {
    let hierarchy = SharedHierarchyDag::new(
        vec![id("phrase-a"), id("phrase-b")],
        BTreeMap::from([
            (
                id("background"),
                SharedHierarchyNode::Node {
                    label: "background".to_owned(),
                    children: vec![id("tone")],
                },
            ),
            (
                id("phrase-a"),
                SharedHierarchyNode::Node {
                    label: "phrase-a".to_owned(),
                    children: vec![id("background")],
                },
            ),
            (
                id("phrase-b"),
                SharedHierarchyNode::Node {
                    label: "phrase-b".to_owned(),
                    children: vec![id("background")],
                },
            ),
            (id("tone"), SharedHierarchyNode::Leaf(60)),
        ]),
    )
    .unwrap();

    let olog = hierarchy_dag_olog(&hierarchy).unwrap();
    assert_eq!(olog.concept_count(), 5);
    assert!(olog.contains_concept("hierarchy.node.background"));
    assert_eq!(olog.in_degree("hierarchy.node.background"), 2);
    assert_eq!(olog.out_degree("hierarchy.node.background"), 1);
}
