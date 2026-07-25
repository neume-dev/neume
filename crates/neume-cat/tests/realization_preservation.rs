//! Finite positive and deliberately broken realization-preservation models.

use neume_cat::Category;
use neume_cat::correspondence::{
    EntitySet, FiniteCorrespondence, FiniteCorrespondenceCategory, WitnessAlgebra, WitnessSet,
};
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad};
use neume_cat::instances::temporal_media::{TemporalMedia, Tree};
use neume_cat::instances::weighted_path::CostVector;
use neume_cat::projection::{BoundedCategoryCarrier, ProjectionFunctor};
use neume_cat::realization_lift::{AdmissibleLiftSystem, LiftWitnessFor};
use neume_cat::realization_preservation::{
    CapabilityAvailability, HierarchicalRealization, ParallelRealization, PreservationLaw,
    RealizationCapability, RealizationPreservationSystem, SequentialRealization, SignalRealization,
    TemporalRealization, check_hierarchical_preservation, check_parallel_preservation,
    check_sequential_preservation, check_signal_preservation,
};
use neume_cat::traits::Operad;

type Label = WitnessSet<(), CostVector<1>>;
type FoundationCategory = FiniteCorrespondenceCategory<u8, WitnessAlgebra<(), CostVector<1>>>;
type FoundationMorphism = FiniteCorrespondence<u8, Label>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Defect {
    None,
    RejectLift,
    SequentialOrder,
    SequentialSupport,
    ParallelCombination,
    HierarchicalSubstitution,
    SignalSum,
    SignalSampling,
    SignalSampleSum,
    UnsupportedParallel,
}

struct FinitePreservationModel {
    abstract_category: FoundationCategory,
    concrete_category: FoundationCategory,
    defect: Defect,
}

impl FinitePreservationModel {
    fn new(defect: Defect) -> Self {
        Self {
            abstract_category: FoundationCategory::new(WitnessAlgebra::new()),
            concrete_category: FoundationCategory::new(WitnessAlgebra::new()),
            defect,
        }
    }
}

impl ProjectionFunctor for FinitePreservationModel {
    type Abstract = FoundationCategory;
    type Concrete = FoundationCategory;

    fn abstract_category(&self) -> &Self::Abstract {
        &self.abstract_category
    }

    fn concrete_category(&self) -> &Self::Concrete {
        &self.concrete_category
    }

    fn project_object(
        &self,
        object: &<Self::Concrete as Category>::Obj,
    ) -> <Self::Abstract as Category>::Obj {
        object.clone()
    }

    fn project_morphism(
        &self,
        morphism: &<Self::Concrete as Category>::Mor,
    ) -> <Self::Abstract as Category>::Mor {
        morphism.clone()
    }
}

impl AdmissibleLiftSystem for FinitePreservationModel {
    fn is_admissible(&self, _witness: &LiftWitnessFor<Self>) -> bool {
        self.defect != Defect::RejectLift
    }

    fn chosen_lift(
        &self,
        abstract_morphism: &<Self::Abstract as Category>::Mor,
        _concrete_source: &<Self::Concrete as Category>::Obj,
    ) -> Option<<Self::Concrete as Category>::Mor> {
        Some(abstract_morphism.clone())
    }
}

impl RealizationPreservationSystem for FinitePreservationModel {
    fn capability(&self, capability: RealizationCapability) -> CapabilityAvailability {
        if self.defect == Defect::UnsupportedParallel
            && capability == RealizationCapability::Parallel
        {
            CapabilityAvailability::Unsupported {
                reason: "renderer has no independent parallel-combination capability",
            }
        } else {
            CapabilityAvailability::Supported
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegionObservation {
    start: u8,
    end: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TemporalArtifact {
    tree: Tree,
    support: RegionObservation,
    order: Vec<char>,
}

fn render_tree(tree: &Tree) -> TemporalArtifact {
    match tree {
        Tree::Hole => TemporalArtifact {
            tree: Tree::Hole,
            support: RegionObservation { start: 0, end: 0 },
            order: Vec::new(),
        },
        Tree::LeafA | Tree::LeafB | Tree::LeafC => TemporalArtifact {
            tree: tree.clone(),
            support: RegionObservation { start: 0, end: 1 },
            order: vec![match tree {
                Tree::LeafA => 'a',
                Tree::LeafB => 'b',
                Tree::LeafC => 'c',
                _ => unreachable!(),
            }],
        },
        Tree::Seq(earlier, later) => {
            let earlier = render_tree(earlier);
            let later = render_tree(later);
            sequential_artifacts(&earlier, &later)
        }
        Tree::Par(left, right) => {
            let left = render_tree(left);
            let right = render_tree(right);
            parallel_artifacts(&left, &right)
        }
    }
}

fn sequential_artifacts(earlier: &TemporalArtifact, later: &TemporalArtifact) -> TemporalArtifact {
    let mut order = earlier.order.clone();
    order.extend_from_slice(&later.order);
    TemporalArtifact {
        tree: TemporalMedia::substitute(
            &Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole)),
            &[earlier.tree.clone(), later.tree.clone()],
        )
        .unwrap(),
        support: RegionObservation {
            start: 0,
            end: earlier.support.end + later.support.end,
        },
        order,
    }
}

fn parallel_artifacts(left: &TemporalArtifact, right: &TemporalArtifact) -> TemporalArtifact {
    let mut order = left.order.clone();
    order.extend_from_slice(&right.order);
    order.sort_unstable();
    TemporalArtifact {
        tree: TemporalMedia::substitute(
            &Tree::Par(Box::new(Tree::Hole), Box::new(Tree::Hole)),
            &[left.tree.clone(), right.tree.clone()],
        )
        .unwrap(),
        support: RegionObservation {
            start: 0,
            end: left.support.end.max(right.support.end),
        },
        order,
    }
}

impl TemporalRealization for FinitePreservationModel {
    type TemporalArtifact = TemporalArtifact;
    type Support = RegionObservation;
    type Order = Vec<char>;

    fn realize_temporal(&self, operation: &Tree) -> Self::TemporalArtifact {
        render_tree(operation)
    }

    fn support(&self, artifact: &Self::TemporalArtifact) -> Self::Support {
        artifact.support.clone()
    }

    fn order(&self, artifact: &Self::TemporalArtifact) -> Self::Order {
        artifact.order.clone()
    }
}

impl SequentialRealization for FinitePreservationModel {
    fn sequential(
        &self,
        earlier: &Self::TemporalArtifact,
        later: &Self::TemporalArtifact,
    ) -> Self::TemporalArtifact {
        sequential_artifacts(earlier, later)
    }

    fn sequential_support(&self, earlier: &Self::Support, later: &Self::Support) -> Self::Support {
        RegionObservation {
            start: 0,
            end: if self.defect == Defect::SequentialSupport {
                earlier.end.max(later.end)
            } else {
                earlier.end + later.end
            },
        }
    }

    fn sequential_order(&self, earlier: &Self::Order, later: &Self::Order) -> Self::Order {
        let mut order = if self.defect == Defect::SequentialOrder {
            later.clone()
        } else {
            earlier.clone()
        };
        if self.defect == Defect::SequentialOrder {
            order.extend_from_slice(earlier);
        } else {
            order.extend_from_slice(later);
        }
        order
    }
}

impl ParallelRealization for FinitePreservationModel {
    fn parallel(
        &self,
        left: &Self::TemporalArtifact,
        right: &Self::TemporalArtifact,
    ) -> Self::TemporalArtifact {
        assert_ne!(
            self.defect,
            Defect::UnsupportedParallel,
            "unsupported capability method must never be called"
        );
        if self.defect == Defect::ParallelCombination {
            sequential_artifacts(left, right)
        } else {
            parallel_artifacts(left, right)
        }
    }

    fn parallel_support(&self, left: &Self::Support, right: &Self::Support) -> Self::Support {
        RegionObservation {
            start: 0,
            end: left.end.max(right.end),
        }
    }
}

impl HierarchicalRealization for FinitePreservationModel {
    type HierarchicalArtifact = Vec<String>;

    fn realize_ensemble(&self, operation: &EnsembleOp) -> Self::HierarchicalArtifact {
        operation.role_paths()
    }

    fn substitute_hierarchy(
        &self,
        outer: &Self::HierarchicalArtifact,
        inners: &[Self::HierarchicalArtifact],
    ) -> Self::HierarchicalArtifact {
        let mut result = Vec::new();
        for (outer_path, inner_paths) in outer.iter().zip(inners) {
            for inner_path in inner_paths {
                let path = if outer_path.is_empty() {
                    inner_path.clone()
                } else if inner_path.is_empty() {
                    outer_path.clone()
                } else {
                    format!("{outer_path}.{inner_path}")
                };
                result.push(path);
            }
        }
        if self.defect == Defect::HierarchicalSubstitution {
            result.reverse();
        }
        result
    }
}

impl SignalRealization for FinitePreservationModel {
    type AbstractSignal = [u8; 2];
    type ConcreteSignal = [u8; 2];
    type Tick = usize;
    type AbstractValue = u8;
    type ConcreteValue = u8;

    fn abstract_zero(&self) -> Self::AbstractSignal {
        [0, 0]
    }

    fn abstract_one(&self) -> Self::AbstractSignal {
        [1, 1]
    }

    fn abstract_sum(
        &self,
        left: &Self::AbstractSignal,
        right: &Self::AbstractSignal,
    ) -> Self::AbstractSignal {
        [(left[0] + right[0]) % 3, (left[1] + right[1]) % 3]
    }

    fn abstract_product(
        &self,
        left: &Self::AbstractSignal,
        right: &Self::AbstractSignal,
    ) -> Self::AbstractSignal {
        [(left[0] * right[0]) % 3, (left[1] * right[1]) % 3]
    }

    fn abstract_sample(
        &self,
        signal: &Self::AbstractSignal,
        tick: &Self::Tick,
    ) -> Self::AbstractValue {
        signal[*tick]
    }

    fn concrete_zero(&self) -> Self::ConcreteSignal {
        [0, 0]
    }

    fn concrete_one(&self) -> Self::ConcreteSignal {
        [1, 1]
    }

    fn concrete_sum(
        &self,
        left: &Self::ConcreteSignal,
        right: &Self::ConcreteSignal,
    ) -> Self::ConcreteSignal {
        let mut sum = self.abstract_sum(left, right);
        if self.defect == Defect::SignalSum {
            sum[0] = (sum[0] + 1) % 3;
        }
        sum
    }

    fn concrete_product(
        &self,
        left: &Self::ConcreteSignal,
        right: &Self::ConcreteSignal,
    ) -> Self::ConcreteSignal {
        self.abstract_product(left, right)
    }

    fn concrete_sample(
        &self,
        signal: &Self::ConcreteSignal,
        tick: &Self::Tick,
    ) -> Self::ConcreteValue {
        let sample = signal[*tick];
        if self.defect == Defect::SignalSampling {
            (sample + 1) % 3
        } else {
            sample
        }
    }

    fn concrete_value_sum(
        &self,
        left: &Self::ConcreteValue,
        right: &Self::ConcreteValue,
    ) -> Self::ConcreteValue {
        let correct = (*left + *right) % 3;
        if self.defect == Defect::SignalSampleSum {
            (correct + 1) % 3
        } else {
            correct
        }
    }

    fn concrete_value_product(
        &self,
        left: &Self::ConcreteValue,
        right: &Self::ConcreteValue,
    ) -> Self::ConcreteValue {
        (*left * *right) % 3
    }

    fn realize_signal(&self, signal: &Self::AbstractSignal) -> Self::ConcreteSignal {
        *signal
    }

    fn realize_value(&self, value: &Self::AbstractValue) -> Self::ConcreteValue {
        *value
    }
}

fn foundation_carriers(
    category: &FoundationCategory,
) -> (Vec<EntitySet<u8>>, Vec<FoundationMorphism>) {
    let object = EntitySet::new([0]).unwrap();
    let empty = category
        .correspondence(object.clone(), object.clone(), [])
        .unwrap();
    let identity = category.id(&object);
    (vec![object], vec![empty, identity])
}

fn temporal_carrier() -> Vec<Tree> {
    vec![Tree::LeafA, Tree::LeafB, Tree::LeafC]
}

fn ensemble_carrier() -> Vec<EnsembleOp> {
    vec![
        EnsembleOperad::id(),
        EnsembleOp::scheme("duo", ["high", "low"]).unwrap(),
        EnsembleOp::scheme("pair", ["left", "right"]).unwrap(),
    ]
}

fn with_foundation<R>(
    system: &FinitePreservationModel,
    check: impl FnOnce(
        &BoundedCategoryCarrier<'_, FoundationCategory>,
        &BoundedCategoryCarrier<'_, FoundationCategory>,
    ) -> R,
) -> R {
    let (abstract_objects, abstract_morphisms) = foundation_carriers(system.abstract_category());
    let (concrete_objects, concrete_morphisms) = foundation_carriers(system.concrete_category());
    let abstract_carrier = BoundedCategoryCarrier::new(
        "abstract-correspondences",
        &abstract_objects,
        &abstract_morphisms,
    );
    let concrete_carrier = BoundedCategoryCarrier::new(
        "concrete-correspondences",
        &concrete_objects,
        &concrete_morphisms,
    );
    check(&abstract_carrier, &concrete_carrier)
}

#[test]
fn independent_parallel_and_ordered_sequential_rendering_are_preserved() {
    let system = FinitePreservationModel::new(Defect::None);
    let operations = temporal_carrier();
    with_foundation(&system, |abstract_carrier, concrete_carrier| {
        assert!(
            check_sequential_preservation(
                &system,
                abstract_carrier,
                concrete_carrier,
                "three temporal generators",
                &operations,
            )
            .is_empty()
        );
        assert!(
            check_parallel_preservation(
                &system,
                abstract_carrier,
                concrete_carrier,
                "three temporal generators",
                &operations,
            )
            .is_empty()
        );
    });
}

#[test]
fn invalid_chosen_lift_foundation_stops_semantic_checks() {
    let system = FinitePreservationModel::new(Defect::RejectLift);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_sequential_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "three temporal generators",
            &temporal_carrier(),
        )
    });
    assert!(!violations.is_empty());
    assert!(
        violations
            .iter()
            .all(|violation| violation.law == PreservationLaw::LiftFoundation)
    );
}

#[test]
fn wrong_temporal_order_is_reported_separately_from_composition_and_support() {
    let system = FinitePreservationModel::new(Defect::SequentialOrder);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_sequential_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "three temporal generators",
            &temporal_carrier(),
        )
    });
    assert!(violations.iter().any(|violation| {
        violation.law == PreservationLaw::SequentialOrder
            && violation.assignment.semantic_values == vec![0, 1]
    }));
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SequentialComposition)
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SequentialSupport)
    );
}

#[test]
fn wrong_temporal_support_is_reported_separately_from_composition_and_order() {
    let system = FinitePreservationModel::new(Defect::SequentialSupport);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_sequential_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "three temporal generators",
            &temporal_carrier(),
        )
    });
    assert!(violations.iter().any(|violation| {
        violation.law == PreservationLaw::SequentialSupport
            && violation.assignment.semantic_values == vec![0, 0]
    }));
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SequentialComposition)
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SequentialOrder)
    );
}

#[test]
fn order_sensitive_parallel_renderer_fails_combination_and_independence() {
    let system = FinitePreservationModel::new(Defect::ParallelCombination);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_parallel_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "three temporal generators",
            &temporal_carrier(),
        )
    });
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::ParallelCombination)
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::ParallelIndependence)
    );
}

#[test]
fn hierarchical_substitution_uses_the_existing_ensemble_operad() {
    let system = FinitePreservationModel::new(Defect::None);
    let operations = ensemble_carrier();
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_hierarchical_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "slot and two binary schemes",
            &operations,
        )
    });
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn broken_hierarchical_substitution_has_a_named_witness() {
    let system = FinitePreservationModel::new(Defect::HierarchicalSubstitution);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_hierarchical_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "slot and two binary schemes",
            &ensemble_carrier(),
        )
    });
    assert!(violations.iter().any(|violation| {
        violation.law == PreservationLaw::HierarchicalSubstitution
            && !violation.assignment.semantic_values.is_empty()
    }));
}

#[test]
fn signal_combination_and_sampling_are_preserved() {
    let system = FinitePreservationModel::new(Defect::None);
    let signals = [
        [0, 0],
        [0, 1],
        [0, 2],
        [1, 0],
        [1, 1],
        [1, 2],
        [2, 0],
        [2, 1],
        [2, 2],
    ];
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_signal_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "all Z3 two-sample signals",
            &signals,
            "two sample ticks",
            &[0, 1],
        )
    });
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn broken_signal_sum_is_reported_as_realization_not_sampling() {
    let system = FinitePreservationModel::new(Defect::SignalSum);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_signal_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "two signals",
            &[[1, 2], [2, 1]],
            "two sample ticks",
            &[0, 1],
        )
    });
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSum)
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSampling)
    );
}

#[test]
fn broken_signal_sampling_is_reported_without_changing_signal_combination() {
    let system = FinitePreservationModel::new(Defect::SignalSampling);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_signal_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "two signals",
            &[[1, 2], [2, 1]],
            "two sample ticks",
            &[0, 1],
        )
    });
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSampling)
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSum)
    );
}

#[test]
fn broken_sample_sum_is_distinct_from_signal_combination() {
    let system = FinitePreservationModel::new(Defect::SignalSampleSum);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_signal_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "two signals",
            &[[1, 2], [2, 1]],
            "two sample ticks",
            &[0, 1],
        )
    });
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSampleSum)
    );
    assert!(
        !violations
            .iter()
            .any(|violation| violation.law == PreservationLaw::SignalSum)
    );
}

#[test]
fn unsupported_parallel_capability_is_rejected_before_any_renderer_runs() {
    let system = FinitePreservationModel::new(Defect::UnsupportedParallel);
    let violations = with_foundation(&system, |abstract_carrier, concrete_carrier| {
        check_parallel_preservation(
            &system,
            abstract_carrier,
            concrete_carrier,
            "three temporal generators",
            &temporal_carrier(),
        )
    });
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].law, PreservationLaw::UnsupportedCapability);
    assert_eq!(violations[0].capability, RealizationCapability::Parallel);
    assert_eq!(violations[0].law.name(), "unsupported_capability");
}
