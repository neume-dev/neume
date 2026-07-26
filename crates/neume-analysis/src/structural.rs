//! Hierarchical reduction analyzers over the existing free hierarchy.

use std::collections::BTreeMap;

use neume_core::{MidiEvent, Pattern};
use neume_features::{Metric, MetricKind};
use neume_hierarchy::{
    FreeHierarchy, NarmourCategory, collapse_unary_chains, depth, gttm_prolongational,
    gttm_time_span, leaf_count, narmour, nested_cyclic, prune_to_depth, schenker,
};
use serde::{Deserialize, Serialize};

use crate::{AnalysisCtx, Analyzer, Axis, FeatureSpace, FeatureVec};

/// Data-selected constructor for a structural reduction tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeBuilder {
    /// GTTM time-span reduction using the analysis meter.
    GttmTimeSpan,
    /// GTTM prolongational reduction using the analysis meter.
    GttmProlongational,
    /// Passing-tone elimination skeleton.
    Schenker,
    /// Narmour implication-realization triples.
    Narmour,
    /// Bar and beat grouping with an explicit uniform beat count.
    NestedCyclic {
        /// Beats represented inside each bar node.
        beats_per_bar: u32,
    },
}

impl TreeBuilder {
    fn build(
        &self,
        pattern: &Pattern<MidiEvent>,
        context: &AnalysisCtx,
    ) -> FreeHierarchy<MidiEvent> {
        match self {
            Self::GttmTimeSpan => {
                let meter = context
                    .meter
                    .cycle_form(context.ppq)
                    .expect("AnalysisCtx validates its meter");
                gttm_time_span(pattern, &meter, context.meter.subdivision_depth)
            }
            Self::GttmProlongational => {
                let meter = context
                    .meter
                    .cycle_form(context.ppq)
                    .expect("AnalysisCtx validates its meter");
                gttm_prolongational(pattern, &meter, context.meter.subdivision_depth)
            }
            Self::Schenker => schenker(pattern),
            Self::Narmour => narmour(pattern),
            Self::NestedCyclic { beats_per_bar } => nested_cyclic(pattern, *beats_per_bar),
        }
    }
}

/// Data-selected catamorphism from a structural tree to scalar features.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeFold {
    /// Surviving representative-event counts at the requested prune depths.
    SalienceProfile {
        /// Maximum tree depths, each clamped to at least one for non-leaf trees.
        depths: Vec<usize>,
    },
    /// Mean branching factor, maximum depth, and leaf count.
    ShapeStats,
    /// Counts for all nine Narmour implication-realization classes.
    NarmourHistogram,
    /// Fraction of internal-node heads occupied by the most stable pitch.
    HeadStability,
}

impl TreeFold {
    fn dimensions(&self) -> usize {
        match self {
            Self::SalienceProfile { depths } => depths.len(),
            Self::ShapeStats => 3,
            Self::NarmourHistogram => 9,
            Self::HeadStability => 1,
        }
    }

    fn apply(&self, tree: &FreeHierarchy<MidiEvent>) -> Vec<f64> {
        match self {
            Self::SalienceProfile { depths } => {
                let collapsed = collapse_unary_chains(tree);
                depths
                    .iter()
                    .map(|requested| {
                        let depth = (*requested).max(1);
                        let pruned = prune_to_depth(&collapsed, depth)
                            .expect("positive prune depth is valid");
                        leaf_count(&pruned) as f64
                    })
                    .collect()
            }
            Self::ShapeStats => {
                let stats = tree.fold(&|_| ShapeStats::leaf(), &|_, children| {
                    ShapeStats::node(&children)
                });
                let branching = if stats.internal_nodes == 0 {
                    0.0
                } else {
                    stats.child_edges as f64 / stats.internal_nodes as f64
                };
                vec![branching, depth(tree) as f64, stats.leaves as f64]
            }
            Self::NarmourHistogram => {
                tree.fold(&|_| vec![0.0; 9], &|label, children: Vec<Vec<f64>>| {
                    let mut counts = vec![0.0; 9];
                    for child in children {
                        for (total, value) in counts.iter_mut().zip(child) {
                            *total += value;
                        }
                    }
                    if let Some(index) = narmour_index(label) {
                        counts[index] += 1.0;
                    }
                    counts
                })
            }
            Self::HeadStability => {
                let summary = tree.fold(&HeadSummary::leaf, &|_, children| {
                    HeadSummary::node(children)
                });
                let stable = summary.heads.values().copied().max().unwrap_or(0);
                let total: usize = summary.heads.values().sum();
                vec![if total == 0 {
                    0.0
                } else {
                    stable as f64 / total as f64
                }]
            }
        }
    }
}

/// Registered composition of a hierarchy builder and a hierarchy fold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReductionAnalyzer {
    /// Stable registry-facing analyzer name.
    pub name: String,
    /// Pattern-to-tree stage.
    pub builder: TreeBuilder,
    /// Tree-to-vector stage.
    pub fold: TreeFold,
}

impl Analyzer for ReductionAnalyzer {
    fn name(&self) -> &str {
        &self.name
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name.clone(),
            axis: Axis::Form,
            dims: self.fold.dimensions(),
            metric: Metric {
                kind: MetricKind::L1,
                is_pseudometric: false,
            },
            symmetries: Vec::new(),
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, context: &AnalysisCtx) -> FeatureVec {
        let tree = self.builder.build(pattern, context);
        FeatureVec::new(self.name.clone(), self.fold.apply(&tree))
    }
}

/// Ordered tree-edit distance between two built structural skeletons.
///
/// Node insertion and deletion cost the size of the inserted or deleted
/// subtree. Substitution costs one when node labels or leaf events differ.
#[must_use]
pub fn skeleton_distance(
    builder: &TreeBuilder,
    left: &Pattern<MidiEvent>,
    right: &Pattern<MidiEvent>,
    context: &AnalysisCtx,
) -> f64 {
    let left = builder.build(left, context);
    let right = builder.build(right, context);
    tree_edit_distance(&left, &right) as f64
}

#[derive(Clone, Copy)]
struct ShapeStats {
    internal_nodes: usize,
    child_edges: usize,
    leaves: usize,
}

impl ShapeStats {
    const fn leaf() -> Self {
        Self {
            internal_nodes: 0,
            child_edges: 0,
            leaves: 1,
        }
    }

    fn node(children: &[Self]) -> Self {
        Self {
            internal_nodes: 1 + children
                .iter()
                .map(|child| child.internal_nodes)
                .sum::<usize>(),
            child_edges: children.len()
                + children
                    .iter()
                    .map(|child| child.child_edges)
                    .sum::<usize>(),
            leaves: children.iter().map(|child| child.leaves).sum(),
        }
    }
}

#[derive(Default)]
struct HeadSummary {
    leaves: BTreeMap<u8, usize>,
    heads: BTreeMap<u8, usize>,
}

impl HeadSummary {
    fn leaf(event: &MidiEvent) -> Self {
        Self {
            leaves: BTreeMap::from([(event.pitch(), 1)]),
            heads: BTreeMap::new(),
        }
    }

    fn node(children: Vec<Self>) -> Self {
        let mut summary = Self::default();
        for child in children {
            add_counts(&mut summary.leaves, child.leaves);
            add_counts(&mut summary.heads, child.heads);
        }
        if let Some((&head, _)) = summary
            .leaves
            .iter()
            .max_by_key(|(pitch, count)| (**count, **pitch))
        {
            *summary.heads.entry(head).or_default() += 1;
        }
        summary
    }
}

fn add_counts(target: &mut BTreeMap<u8, usize>, source: BTreeMap<u8, usize>) {
    for (key, count) in source {
        *target.entry(key).or_default() += count;
    }
}

fn narmour_index(label: &str) -> Option<usize> {
    [
        NarmourCategory::Process,
        NarmourCategory::IntervallicProcess,
        NarmourCategory::Reversal,
        NarmourCategory::IntervallicReversal,
        NarmourCategory::Duplication,
        NarmourCategory::IntervallicDuplication,
        NarmourCategory::RegistralProcess,
        NarmourCategory::RegistralReversal,
        NarmourCategory::None,
    ]
    .iter()
    .position(|category| format!("{category:?}") == label)
}

fn subtree_size(tree: &FreeHierarchy<MidiEvent>) -> usize {
    tree.fold(&|_| 1, &|_, children: Vec<usize>| {
        1 + children.into_iter().sum::<usize>()
    })
}

fn tree_edit_distance(left: &FreeHierarchy<MidiEvent>, right: &FreeHierarchy<MidiEvent>) -> usize {
    match (left, right) {
        (FreeHierarchy::Leaf(left), FreeHierarchy::Leaf(right)) => usize::from(left != right),
        (FreeHierarchy::Leaf(_), FreeHierarchy::Node { .. })
        | (FreeHierarchy::Node { .. }, FreeHierarchy::Leaf(_)) => {
            subtree_size(left).max(subtree_size(right))
        }
        (
            FreeHierarchy::Node {
                label: left_label,
                children: left_children,
            },
            FreeHierarchy::Node {
                label: right_label,
                children: right_children,
            },
        ) => {
            usize::from(left_label != right_label)
                + child_sequence_distance(left_children, right_children)
        }
    }
}

fn child_sequence_distance(
    left: &[FreeHierarchy<MidiEvent>],
    right: &[FreeHierarchy<MidiEvent>],
) -> usize {
    let mut previous = vec![0; right.len() + 1];
    for (index, tree) in right.iter().enumerate() {
        previous[index + 1] = previous[index] + subtree_size(tree);
    }
    for left_tree in left {
        let mut current = vec![0; right.len() + 1];
        current[0] = previous[0] + subtree_size(left_tree);
        for (index, right_tree) in right.iter().enumerate() {
            let delete = previous[index + 1] + subtree_size(left_tree);
            let insert = current[index] + subtree_size(right_tree);
            let substitute = previous[index] + tree_edit_distance(left_tree, right_tree);
            current[index + 1] = delete.min(insert).min(substitute);
        }
        previous = current;
    }
    previous[right.len()]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use neume_core::{Meter, MeterSpec as CoreMeterSpec, QUARTER};

    use super::*;
    use crate::{AnalyzerRegistry, DistKind, MeterSpec, Objective, Target, Term, ic_vector, score};

    fn event(tick: i64, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, QUARTER, pitch, 100, 0).unwrap()
    }

    fn melody() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                event(0, 60),
                event(QUARTER / 2, 67),
                event(QUARTER, 62),
                event(2 * QUARTER, 64),
                event(3 * QUARTER, 65),
                event(4 * QUARTER, 60),
            ],
            "melody",
        )
    }

    fn context(beats: u32) -> AnalysisCtx {
        AnalysisCtx::new(
            neume_core::PPQ as u32,
            12,
            MeterSpec::new(CoreMeterSpec::Simple(Meter::new(beats, 4)), 1).unwrap(),
        )
        .unwrap()
    }

    fn analyzer(name: &str, builder: TreeBuilder, fold: TreeFold) -> ReductionAnalyzer {
        ReductionAnalyzer {
            name: name.to_owned(),
            builder,
            fold,
        }
    }

    #[test]
    fn every_builder_and_fold_produces_finite_registered_features() {
        let builders = [
            TreeBuilder::GttmTimeSpan,
            TreeBuilder::GttmProlongational,
            TreeBuilder::Schenker,
            TreeBuilder::Narmour,
            TreeBuilder::NestedCyclic { beats_per_bar: 4 },
        ];
        let folds = [
            TreeFold::SalienceProfile {
                depths: vec![1, 2, 3],
            },
            TreeFold::ShapeStats,
            TreeFold::NarmourHistogram,
            TreeFold::HeadStability,
        ];
        let mut registry = AnalyzerRegistry::new();
        for (builder_index, builder) in builders.iter().enumerate() {
            for (fold_index, fold) in folds.iter().enumerate() {
                let name = format!("structural_{builder_index}_{fold_index}");
                registry.insert(Arc::new(analyzer(&name, builder.clone(), fold.clone())));
                let feature = registry.get(&name).unwrap().analyze(&melody(), &context(4));
                assert_eq!(feature.values.len(), fold.dimensions());
                assert!(feature.values.iter().all(|value| value.is_finite()));
            }
        }
        assert_eq!(registry.len(), builders.len() * folds.len());
    }

    #[test]
    fn salience_counts_shrink_when_pruning_becomes_shallower() {
        let analyzer = analyzer(
            "salience",
            TreeBuilder::GttmTimeSpan,
            TreeFold::SalienceProfile {
                depths: vec![1, 2, 3, 4, 5],
            },
        );
        let feature = analyzer.analyze(&melody(), &context(4));
        assert!(
            feature.values.windows(2).all(|pair| pair[0] <= pair[1]),
            "{:?}",
            feature.values
        );
    }

    #[test]
    fn skeleton_distance_is_a_symmetric_nonnegative_identity() {
        let left = melody();
        let right = Pattern::from_events(
            [
                event(0, 60),
                event(QUARTER, 64),
                event(QUARTER + QUARTER / 2, 67),
                event(3 * QUARTER, 72),
            ],
            "right",
        );
        for builder in [
            TreeBuilder::GttmTimeSpan,
            TreeBuilder::GttmProlongational,
            TreeBuilder::Schenker,
            TreeBuilder::Narmour,
            TreeBuilder::NestedCyclic { beats_per_bar: 4 },
        ] {
            assert!(skeleton_distance(&builder, &left, &left, &context(4)).abs() <= f64::EPSILON);
            let forward = skeleton_distance(&builder, &left, &right, &context(4));
            let backward = skeleton_distance(&builder, &right, &left, &context(4));
            assert!(forward >= 0.0);
            assert!((forward - backward).abs() <= f64::EPSILON);
        }
    }

    #[test]
    fn structural_analyzer_scores_finitely_inside_an_objective() {
        let analyzer = analyzer(
            "gttm_salience",
            TreeBuilder::GttmTimeSpan,
            TreeFold::SalienceProfile {
                depths: vec![1, 2, 3],
            },
        );
        let target = analyzer.analyze(&melody(), &context(4));
        let mut registry = AnalyzerRegistry::new();
        registry.insert(Arc::new(analyzer));
        let objective = Objective::new(
            "structural",
            vec![
                Term::new(
                    "lead",
                    "gttm_salience",
                    Target::Vector(target.values),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let voices = BTreeMap::from([("lead".to_owned(), melody())]);
        assert!(
            score(&objective, &registry, &voices, &context(4))
                .unwrap()
                .is_finite()
        );
    }

    #[test]
    fn equal_interval_content_can_have_distinct_structural_profiles() {
        let first = melody();
        let second = Pattern::from_events(
            [
                event(0, 60),
                event(QUARTER / 2, 67),
                event(QUARTER, 62),
                event(QUARTER + QUARTER / 2, 64),
                event(2 * QUARTER, 65),
                event(2 * QUARTER + QUARTER / 2, 60),
            ],
            "rephrased",
        );
        assert_eq!(
            ic_vector(12).unwrap().analyze(&first, &context(4)),
            ic_vector(12).unwrap().analyze(&second, &context(4))
        );
        let analyzer = analyzer(
            "salience",
            TreeBuilder::GttmTimeSpan,
            TreeFold::SalienceProfile {
                depths: vec![1, 2, 3, 4],
            },
        );
        assert_ne!(
            analyzer.analyze(&first, &context(4)),
            analyzer.analyze(&second, &context(4))
        );
    }
}
