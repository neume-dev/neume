//! Complete finite and deliberately broken admissible-lift models.

use neume_cat::Category;
use neume_cat::correspondence::{
    EntitySet, FiniteCorrespondence, FiniteCorrespondenceCategory, WitnessAlgebra, WitnessSet,
};
use neume_cat::instances::indiscrete_groupoid::{
    IndiscreteGroupoid, Mor as IndiscreteMor, Obj as IndiscreteObj,
};
use neume_cat::instances::weighted_path::CostVector;
use neume_cat::projection::{BoundedCategoryCarrier, ProjectionFunctor};
use neume_cat::realization_lift::{
    AdmissibleLiftSystem, FactorizationWitness, LiftCheckLevel, LiftLaw, LiftWitnessFor,
    check_admissible_lifts,
};
use neume_cat::traits::UnderlyingCategory;

type AbstractCategory = UnderlyingCategory<IndiscreteGroupoid<2>>;
type ConcreteCategory = UnderlyingCategory<IndiscreteGroupoid<4>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Defect {
    None,
    RejectOnePair,
    WrongChosenSource,
    WrongFactorWitness,
}

#[derive(Debug, Clone)]
struct FiniteLiftSystem {
    abstract_category: AbstractCategory,
    concrete_category: ConcreteCategory,
    defect: Defect,
}

impl FiniteLiftSystem {
    fn new(defect: Defect) -> Self {
        Self {
            abstract_category: UnderlyingCategory(IndiscreteGroupoid),
            concrete_category: UnderlyingCategory(IndiscreteGroupoid),
            defect,
        }
    }
}

impl ProjectionFunctor for FiniteLiftSystem {
    type Abstract = AbstractCategory;
    type Concrete = ConcreteCategory;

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
        IndiscreteObj::new(object.0 % 2)
    }

    fn project_morphism(
        &self,
        morphism: &<Self::Concrete as Category>::Mor,
    ) -> <Self::Abstract as Category>::Mor {
        IndiscreteMor::new(morphism.src % 2, morphism.tgt % 2)
    }
}

impl AdmissibleLiftSystem for FiniteLiftSystem {
    fn is_admissible(&self, witness: &LiftWitnessFor<Self>) -> bool {
        !(self.defect == Defect::RejectOnePair
            && witness.abstract_morphism == IndiscreteMor::new(0, 1)
            && witness.concrete_source == IndiscreteObj::new(0))
    }

    fn chosen_lift(
        &self,
        abstract_morphism: &<Self::Abstract as Category>::Mor,
        concrete_source: &<Self::Concrete as Category>::Obj,
    ) -> Option<<Self::Concrete as Category>::Mor> {
        let fiber = concrete_source.0 / 2;
        let target = abstract_morphism.tgt + 2 * fiber;
        let source = if self.defect == Defect::WrongChosenSource {
            (concrete_source.0 + 1) % 4
        } else {
            concrete_source.0
        };
        Some(IndiscreteMor::new(source, target))
    }

    fn factorization_witness(
        &self,
        lift: &LiftWitnessFor<Self>,
        competing: &<Self::Concrete as Category>::Mor,
        _residual_abstract: &<Self::Abstract as Category>::Mor,
    ) -> Option<FactorizationWitness<<Self::Concrete as Category>::Mor>> {
        let target = if self.defect == Defect::WrongFactorWitness {
            (competing.tgt + 1) % 4
        } else {
            competing.tgt
        };
        Some(FactorizationWitness::new(IndiscreteMor::new(
            lift.concrete_morphism.tgt,
            target,
        )))
    }
}

fn complete_carriers() -> (
    Vec<IndiscreteObj<2>>,
    Vec<IndiscreteMor<2>>,
    Vec<IndiscreteObj<4>>,
    Vec<IndiscreteMor<4>>,
) {
    (
        IndiscreteObj::carrier(),
        IndiscreteMor::carrier(),
        IndiscreteObj::carrier(),
        IndiscreteMor::carrier(),
    )
}

fn check_finite(
    system: &FiniteLiftSystem,
    level: LiftCheckLevel,
) -> Vec<neume_cat::realization_lift::LiftViolation> {
    let (abstract_objects, abstract_morphisms, concrete_objects, concrete_morphisms) =
        complete_carriers();
    check_admissible_lifts(
        system,
        level,
        &BoundedCategoryCarrier::new(
            "indiscrete abstract category on 2 objects",
            &abstract_objects,
            &abstract_morphisms,
        ),
        &BoundedCategoryCarrier::new(
            "indiscrete concrete category on 4 objects",
            &concrete_objects,
            &concrete_morphisms,
        ),
    )
}

#[test]
fn complete_finite_model_verifies_existence_chosen_and_cocartesian_properties() {
    let system = FiniteLiftSystem::new(Defect::None);
    for level in [
        LiftCheckLevel::Existence,
        LiftCheckLevel::Chosen,
        LiftCheckLevel::Cocartesian,
    ] {
        let violations = check_finite(&system, level);
        assert!(violations.is_empty(), "{level:?}: {violations:#?}");
    }
}

#[test]
fn deliberately_missing_admissible_pair_reports_existence_with_scope_indices() {
    let violations = check_finite(
        &FiniteLiftSystem::new(Defect::RejectOnePair),
        LiftCheckLevel::Existence,
    );
    let violation = violations
        .iter()
        .find(|violation| violation.law == LiftLaw::Existence)
        .expect("rejected pair must fail existence");
    assert_eq!(violation.law.name(), "lift_existence");
    assert!(!violation.assignment.abstract_morphisms.is_empty());
    assert_eq!(violation.assignment.concrete_objects, vec![0]);
    assert!(violation.scope.abstract_name.contains("2 objects"));
    assert!(violation.scope.concrete_name.contains("4 objects"));
}

#[test]
fn deliberately_wrong_chosen_arrow_reports_its_source_failure() {
    let violations = check_finite(
        &FiniteLiftSystem::new(Defect::WrongChosenSource),
        LiftCheckLevel::Chosen,
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == LiftLaw::ChosenSource),
        "{violations:#?}"
    );
}

#[test]
fn deliberately_wrong_factor_witness_is_checked_against_the_unique_mediator() {
    let violations = check_finite(
        &FiniteLiftSystem::new(Defect::WrongFactorWitness),
        LiftCheckLevel::Cocartesian,
    );
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == LiftLaw::FactorizationWitnessWrong),
        "{violations:#?}"
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AbsArrow {
    Identity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConcreteArrow {
    Identity,
    Absorbing,
}

#[derive(Debug, Clone, Copy)]
struct OneObjectCategory;

impl Category for OneObjectCategory {
    type Obj = ();
    type Mor = AbsArrow;

    fn src(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn tgt(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn id(&self, _object: &Self::Obj) -> Self::Mor {
        AbsArrow::Identity
    }

    fn compose(&self, _first: &Self::Mor, _second: &Self::Mor) -> Option<Self::Mor> {
        Some(AbsArrow::Identity)
    }
}

#[derive(Debug, Clone, Copy)]
struct AbsorbingMonoidCategory;

impl Category for AbsorbingMonoidCategory {
    type Obj = ();
    type Mor = ConcreteArrow;

    fn src(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn tgt(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn id(&self, _object: &Self::Obj) -> Self::Mor {
        ConcreteArrow::Identity
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        Some(
            if *first == ConcreteArrow::Identity && *second == ConcreteArrow::Identity {
                ConcreteArrow::Identity
            } else {
                ConcreteArrow::Absorbing
            },
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct NonUniversalChosenLift {
    abstract_category: OneObjectCategory,
    concrete_category: AbsorbingMonoidCategory,
}

impl ProjectionFunctor for NonUniversalChosenLift {
    type Abstract = OneObjectCategory;
    type Concrete = AbsorbingMonoidCategory;

    fn abstract_category(&self) -> &Self::Abstract {
        &self.abstract_category
    }

    fn concrete_category(&self) -> &Self::Concrete {
        &self.concrete_category
    }

    fn project_object(&self, _object: &()) {}

    fn project_morphism(&self, _morphism: &ConcreteArrow) -> AbsArrow {
        AbsArrow::Identity
    }
}

impl AdmissibleLiftSystem for NonUniversalChosenLift {
    fn is_admissible(&self, _witness: &LiftWitnessFor<Self>) -> bool {
        true
    }

    fn chosen_lift(
        &self,
        _abstract_morphism: &AbsArrow,
        _concrete_source: &(),
    ) -> Option<ConcreteArrow> {
        Some(ConcreteArrow::Absorbing)
    }

    fn factorization_witness(
        &self,
        _lift: &LiftWitnessFor<Self>,
        _competing: &ConcreteArrow,
        _residual_abstract: &AbsArrow,
    ) -> Option<FactorizationWitness<ConcreteArrow>> {
        Some(FactorizationWitness::new(ConcreteArrow::Identity))
    }
}

fn check_nonuniversal(level: LiftCheckLevel) -> Vec<neume_cat::realization_lift::LiftViolation> {
    check_admissible_lifts(
        &NonUniversalChosenLift {
            abstract_category: OneObjectCategory,
            concrete_category: AbsorbingMonoidCategory,
        },
        level,
        &BoundedCategoryCarrier::new("terminal abstract", &[()], &[AbsArrow::Identity]),
        &BoundedCategoryCarrier::new(
            "absorbing concrete monoid",
            &[()],
            &[ConcreteArrow::Identity, ConcreteArrow::Absorbing],
        ),
    )
}

#[test]
fn chosen_lift_is_not_called_cocartesian_without_the_universal_property() {
    let chosen = check_nonuniversal(LiftCheckLevel::Chosen);
    assert!(chosen.is_empty(), "{chosen:#?}");

    let universal = check_nonuniversal(LiftCheckLevel::Cocartesian);
    assert!(
        universal
            .iter()
            .any(|violation| violation.law == LiftLaw::FactorizationExistence),
        "{universal:#?}"
    );
    assert!(
        universal
            .iter()
            .any(|violation| violation.law == LiftLaw::FactorizationUniqueness),
        "{universal:#?}"
    );
}

type CorrespondenceCategory = FiniteCorrespondenceCategory<u8, WitnessAlgebra<(), CostVector<1>>>;
type CorrespondenceMorphism = FiniteCorrespondence<u8, WitnessSet<(), CostVector<1>>>;

#[derive(Debug, Clone)]
struct IdentityCorrespondenceLifts {
    abstract_category: CorrespondenceCategory,
    concrete_category: CorrespondenceCategory,
}

impl ProjectionFunctor for IdentityCorrespondenceLifts {
    type Abstract = CorrespondenceCategory;
    type Concrete = CorrespondenceCategory;

    fn abstract_category(&self) -> &Self::Abstract {
        &self.abstract_category
    }

    fn concrete_category(&self) -> &Self::Concrete {
        &self.concrete_category
    }

    fn project_object(&self, object: &EntitySet<u8>) -> EntitySet<u8> {
        object.clone()
    }

    fn project_morphism(&self, morphism: &CorrespondenceMorphism) -> CorrespondenceMorphism {
        morphism.clone()
    }
}

impl AdmissibleLiftSystem for IdentityCorrespondenceLifts {
    fn is_admissible(&self, _witness: &LiftWitnessFor<Self>) -> bool {
        true
    }

    fn chosen_lift(
        &self,
        abstract_morphism: &CorrespondenceMorphism,
        _concrete_source: &EntitySet<u8>,
    ) -> Option<CorrespondenceMorphism> {
        Some(abstract_morphism.clone())
    }

    fn factorization_witness(
        &self,
        _lift: &LiftWitnessFor<Self>,
        _competing: &CorrespondenceMorphism,
        residual_abstract: &CorrespondenceMorphism,
    ) -> Option<FactorizationWitness<CorrespondenceMorphism>> {
        Some(FactorizationWitness::new(residual_abstract.clone()))
    }
}

#[test]
fn complete_finite_correspondence_category_uses_the_same_lift_interface() {
    let system = IdentityCorrespondenceLifts {
        abstract_category: CorrespondenceCategory::new(WitnessAlgebra::new()),
        concrete_category: CorrespondenceCategory::new(WitnessAlgebra::new()),
    };
    let object = EntitySet::new([0]).unwrap();
    let empty = system
        .abstract_category
        .correspondence(object.clone(), object.clone(), [])
        .unwrap();
    let identity = system.abstract_category.id(&object);
    let objects = [object];
    let morphisms = [empty, identity];
    let violations = check_admissible_lifts(
        &system,
        LiftCheckLevel::Cocartesian,
        &BoundedCategoryCarrier::new("singleton abstract correspondences", &objects, &morphisms),
        &BoundedCategoryCarrier::new("singleton concrete correspondences", &objects, &morphisms),
    );
    assert!(violations.is_empty(), "{violations:#?}");
}
