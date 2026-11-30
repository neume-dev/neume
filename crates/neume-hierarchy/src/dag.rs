//! Identity-preserving analytical hierarchies with shared subgraphs.
//!
//! [`FreeHierarchy`](crate::FreeHierarchy) is the canonical free-tree carrier.
//! [`SharedHierarchyDag`] complements it for analyses in which one structural
//! entity participates in more than one analytical path. Nodes are stored once
//! under stable caller-supplied identities, while ordered child edges refer to
//! those identities.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::FreeHierarchy;

/// Stable identity of one node in a [`SharedHierarchyDag`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HierarchyNodeId(String);

impl HierarchyNodeId {
    /// Construct a canonical nonempty node identity.
    ///
    /// # Errors
    ///
    /// Returns [`SharedHierarchyError::InvalidIdentity`] when `value` is
    /// empty, has surrounding whitespace, or contains a control character.
    pub fn new(value: impl Into<String>) -> Result<Self, SharedHierarchyError> {
        let value = value.into();
        if value.is_empty() || value.trim() != value || value.chars().any(char::is_control) {
            return Err(SharedHierarchyError::InvalidIdentity(value));
        }
        Ok(Self(value))
    }

    /// Borrow the canonical identity text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One identity-bearing node in a [`SharedHierarchyDag`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SharedHierarchyNode<E> {
    /// Event-bearing leaf.
    Leaf(E),
    /// Labelled analytical node with ordered identity references.
    Node {
        /// Human-readable analytical label.
        label: String,
        /// Ordered child node identities.
        children: Vec<HierarchyNodeId>,
    },
}

/// A validated acyclic analytical graph with stable shared node identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedHierarchyDag<E> {
    roots: Vec<HierarchyNodeId>,
    nodes: BTreeMap<HierarchyNodeId, SharedHierarchyNode<E>>,
}

impl<E> SharedHierarchyDag<E> {
    /// Construct and validate a shared analytical graph.
    ///
    /// Empty roots and nodes form the unique empty graph. Every nonempty node
    /// must be reachable from a root, every child reference must resolve, and
    /// the directed graph must be acyclic.
    ///
    /// # Errors
    ///
    /// Returns [`SharedHierarchyError`] for duplicate roots, missing
    /// references, cycles, or unreachable nodes.
    pub fn new(
        roots: Vec<HierarchyNodeId>,
        nodes: BTreeMap<HierarchyNodeId, SharedHierarchyNode<E>>,
    ) -> Result<Self, SharedHierarchyError> {
        let mut unique_roots = BTreeSet::new();
        for root in &roots {
            if !unique_roots.insert(root.clone()) {
                return Err(SharedHierarchyError::DuplicateRoot(root.clone()));
            }
            if !nodes.contains_key(root) {
                return Err(SharedHierarchyError::MissingNode(root.clone()));
            }
        }
        if roots.is_empty() && !nodes.is_empty() {
            return Err(SharedHierarchyError::NoRoots);
        }

        for node in nodes.values() {
            if let SharedHierarchyNode::Node { children, .. } = node {
                for child in children {
                    if !nodes.contains_key(child) {
                        return Err(SharedHierarchyError::MissingNode(child.clone()));
                    }
                }
            }
        }

        let mut state = BTreeMap::<HierarchyNodeId, VisitState>::new();
        for root in &roots {
            visit(root, &nodes, &mut state)?;
        }
        if let Some(unreachable) = nodes.keys().find(|id| !state.contains_key(*id)) {
            return Err(SharedHierarchyError::UnreachableNode(unreachable.clone()));
        }

        Ok(Self { roots, nodes })
    }

    /// Borrow the ordered root identities.
    #[must_use]
    pub fn roots(&self) -> &[HierarchyNodeId] {
        &self.roots
    }

    /// Borrow all nodes in canonical identity order.
    pub fn nodes(
        &self,
    ) -> impl ExactSizeIterator<Item = (&HierarchyNodeId, &SharedHierarchyNode<E>)> {
        self.nodes.iter()
    }

    /// Borrow one node by stable identity.
    #[must_use]
    pub fn node(&self, id: &HierarchyNodeId) -> Option<&SharedHierarchyNode<E>> {
        self.nodes.get(id)
    }

    /// Fold every root while evaluating each shared node at most once.
    ///
    /// Results are returned in root order. The memoized result for a shared
    /// node is cloned for each incoming analytical path.
    pub fn fold_shared<R, L, N>(&self, leaf: &L, node: &N) -> Vec<R>
    where
        R: Clone,
        L: Fn(&HierarchyNodeId, &E) -> R,
        N: Fn(&HierarchyNodeId, &str, Vec<R>) -> R,
    {
        let mut memo = BTreeMap::<HierarchyNodeId, R>::new();
        self.roots
            .iter()
            .map(|root| self.fold_node(root, leaf, node, &mut memo))
            .collect()
    }

    fn fold_node<R, L, N>(
        &self,
        id: &HierarchyNodeId,
        leaf: &L,
        node: &N,
        memo: &mut BTreeMap<HierarchyNodeId, R>,
    ) -> R
    where
        R: Clone,
        L: Fn(&HierarchyNodeId, &E) -> R,
        N: Fn(&HierarchyNodeId, &str, Vec<R>) -> R,
    {
        if let Some(result) = memo.get(id) {
            return result.clone();
        }
        let result = match self
            .nodes
            .get(id)
            .expect("validated shared hierarchy reference")
        {
            SharedHierarchyNode::Leaf(event) => leaf(id, event),
            SharedHierarchyNode::Node { label, children } => {
                let children = children
                    .iter()
                    .map(|child| self.fold_node(child, leaf, node, memo))
                    .collect();
                node(id, label, children)
            }
        };
        memo.insert(id.clone(), result.clone());
        result
    }

    /// Map leaf payloads while preserving every node identity and edge.
    pub fn map_leaves<E2, F>(&self, map: &F) -> SharedHierarchyDag<E2>
    where
        F: Fn(&E) -> E2,
    {
        let nodes = self
            .nodes
            .iter()
            .map(|(id, node)| {
                let node = match node {
                    SharedHierarchyNode::Leaf(event) => SharedHierarchyNode::Leaf(map(event)),
                    SharedHierarchyNode::Node { label, children } => SharedHierarchyNode::Node {
                        label: label.clone(),
                        children: children.clone(),
                    },
                };
                (id.clone(), node)
            })
            .collect();
        SharedHierarchyDag {
            roots: self.roots.clone(),
            nodes,
        }
    }
}

impl<E: Clone> SharedHierarchyDag<E> {
    /// Expand every root to a free tree.
    ///
    /// Shared nodes are deliberately duplicated in the returned tree values.
    /// Use the DAG itself whenever shared identity must remain observable.
    #[must_use]
    pub fn expand_to_trees(&self) -> Vec<FreeHierarchy<E>> {
        self.roots
            .iter()
            .map(|root| self.expand_node(root))
            .collect()
    }

    fn expand_node(&self, id: &HierarchyNodeId) -> FreeHierarchy<E> {
        match self
            .nodes
            .get(id)
            .expect("validated shared hierarchy reference")
        {
            SharedHierarchyNode::Leaf(event) => FreeHierarchy::leaf(event.clone()),
            SharedHierarchyNode::Node { label, children } => FreeHierarchy::node(
                label,
                children
                    .iter()
                    .map(|child| self.expand_node(child))
                    .collect(),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Complete,
}

fn visit<E>(
    id: &HierarchyNodeId,
    nodes: &BTreeMap<HierarchyNodeId, SharedHierarchyNode<E>>,
    state: &mut BTreeMap<HierarchyNodeId, VisitState>,
) -> Result<(), SharedHierarchyError> {
    match state.get(id) {
        Some(VisitState::Visiting) => return Err(SharedHierarchyError::Cycle(id.clone())),
        Some(VisitState::Complete) => return Ok(()),
        None => {}
    }
    state.insert(id.clone(), VisitState::Visiting);
    if let SharedHierarchyNode::Node { children, .. } = nodes
        .get(id)
        .expect("references validated before traversal")
    {
        for child in children {
            visit(child, nodes, state)?;
        }
    }
    state.insert(id.clone(), VisitState::Complete);
    Ok(())
}

/// Invalid shared analytical hierarchy.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SharedHierarchyError {
    /// Node identity is not canonical.
    #[error("invalid hierarchy node identity `{0}`")]
    InvalidIdentity(String),
    /// Root identity appears more than once.
    #[error("duplicate hierarchy root `{0:?}`")]
    DuplicateRoot(HierarchyNodeId),
    /// A nonempty graph has no traversal root.
    #[error("nonempty shared hierarchy has no roots")]
    NoRoots,
    /// Root or child identity does not resolve.
    #[error("missing hierarchy node `{0:?}`")]
    MissingNode(HierarchyNodeId),
    /// Directed child references contain a cycle.
    #[error("hierarchy cycle reaches `{0:?}`")]
    Cycle(HierarchyNodeId),
    /// A stored node cannot be reached from any root.
    #[error("unreachable hierarchy node `{0:?}`")]
    UnreachableNode(HierarchyNodeId),
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn id(value: &str) -> HierarchyNodeId {
        HierarchyNodeId::new(value).unwrap()
    }

    fn shared() -> SharedHierarchyDag<i32> {
        SharedHierarchyDag::new(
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
        .unwrap()
    }

    #[test]
    fn shared_node_is_stored_and_evaluated_once() {
        let dag = shared();
        let background_visits = Cell::new(0);
        let roots = dag.fold_shared(&|_, event| *event, &|node_id, _, children| {
            if node_id.as_str() == "background" {
                background_visits.set(background_visits.get() + 1);
            }
            children.into_iter().sum()
        });
        assert_eq!(roots, vec![60, 60]);
        assert_eq!(background_visits.get(), 1);
        assert_eq!(dag.nodes().len(), 4);
    }

    #[test]
    fn tree_expansion_is_explicitly_lossy_for_sharing() {
        let trees = shared().expand_to_trees();
        assert_eq!(trees.len(), 2);
        assert_eq!(crate::events(&trees[0]), vec![60]);
        assert_eq!(crate::events(&trees[1]), vec![60]);
        assert_ne!(trees[0], trees[1], "root labels remain distinct");
    }

    #[test]
    fn mapping_preserves_identity_and_edges() {
        let dag = shared();
        let mapped = dag.map_leaves(&|event| event.to_string());
        assert_eq!(dag.roots(), mapped.roots());
        assert!(matches!(
            mapped.node(&id("tone")),
            Some(SharedHierarchyNode::Leaf(event)) if event == "60"
        ));
    }

    #[test]
    fn cycles_are_rejected() {
        let error = SharedHierarchyDag::<i32>::new(
            vec![id("a")],
            BTreeMap::from([
                (
                    id("a"),
                    SharedHierarchyNode::Node {
                        label: "a".to_owned(),
                        children: vec![id("b")],
                    },
                ),
                (
                    id("b"),
                    SharedHierarchyNode::Node {
                        label: "b".to_owned(),
                        children: vec![id("a")],
                    },
                ),
            ]),
        )
        .unwrap_err();
        assert!(matches!(error, SharedHierarchyError::Cycle(_)));
    }

    #[test]
    fn missing_and_unreachable_nodes_are_rejected() {
        let missing = SharedHierarchyDag::<i32>::new(
            vec![id("root")],
            BTreeMap::from([(
                id("root"),
                SharedHierarchyNode::Node {
                    label: "root".to_owned(),
                    children: vec![id("absent")],
                },
            )]),
        )
        .unwrap_err();
        assert_eq!(missing, SharedHierarchyError::MissingNode(id("absent")));

        let unreachable = SharedHierarchyDag::new(
            vec![id("root")],
            BTreeMap::from([
                (id("root"), SharedHierarchyNode::Leaf(1)),
                (id("orphan"), SharedHierarchyNode::Leaf(2)),
            ]),
        )
        .unwrap_err();
        assert_eq!(
            unreachable,
            SharedHierarchyError::UnreachableNode(id("orphan"))
        );
    }

    #[test]
    fn serde_round_trip_preserves_shared_identity() {
        let dag = shared();
        let encoded = serde_json::to_string(&dag).unwrap();
        let decoded: SharedHierarchyDag<i32> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, dag);
    }
}
