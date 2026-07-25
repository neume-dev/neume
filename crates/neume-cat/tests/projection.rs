//! Pure-Rust bounded checks for projection functors.

use neume_cat::Category;
use neume_cat::correspondence::{
    Branch, EntitySet, FiniteCorrespondence, FiniteCorrespondenceCategory, Witness, WitnessAlgebra,
    WitnessSet,
};
use neume_cat::instances::weighted_path::CostVector;
use neume_cat::projection::{
    BoundedCategoryCarrier, ProjectionFunctor, ProjectionLaw, check_projection_functor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Voice {
    Soprano,
    Alto,
    Tenor,
    Bass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ConcreteEntity {
    stage: u8,
    voice: Voice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct AbstractEntity {
    stage: u8,
    voice: Voice,
}

type Label = WitnessSet<(), CostVector<1>>;
type ConcreteCategory =
    FiniteCorrespondenceCategory<ConcreteEntity, WitnessAlgebra<(), CostVector<1>>>;
type AbstractCategory =
    FiniteCorrespondenceCategory<AbstractEntity, WitnessAlgebra<(), CostVector<1>>>;
type ConcreteMorphism = FiniteCorrespondence<ConcreteEntity, Label>;
type AbstractMorphism = FiniteCorrespondence<AbstractEntity, Label>;

fn label(cost: u64) -> Label {
    WitnessSet::singleton(Witness::new((), CostVector::new([cost])))
}

fn concrete_object(stage: u8) -> EntitySet<ConcreteEntity> {
    EntitySet::new([
        ConcreteEntity {
            stage,
            voice: Voice::Soprano,
        },
        ConcreteEntity {
            stage,
            voice: Voice::Alto,
        },
        ConcreteEntity {
            stage,
            voice: Voice::Tenor,
        },
        ConcreteEntity {
            stage,
            voice: Voice::Bass,
        },
    ])
    .unwrap()
}

fn abstract_object(stage: u8) -> EntitySet<AbstractEntity> {
    EntitySet::new([
        AbstractEntity {
            stage,
            voice: Voice::Soprano,
        },
        AbstractEntity {
            stage,
            voice: Voice::Alto,
        },
        AbstractEntity {
            stage,
            voice: Voice::Tenor,
        },
        AbstractEntity {
            stage,
            voice: Voice::Bass,
        },
    ])
    .unwrap()
}

fn concrete_transition(
    category: &ConcreteCategory,
    source_stage: u8,
    target_stage: u8,
    cost: u64,
) -> ConcreteMorphism {
    category
        .correspondence(
            concrete_object(source_stage),
            concrete_object(target_stage),
            [Voice::Soprano, Voice::Alto, Voice::Tenor, Voice::Bass].map(|voice| {
                Branch::new(
                    ConcreteEntity {
                        stage: source_stage,
                        voice,
                    },
                    ConcreteEntity {
                        stage: target_stage,
                        voice,
                    },
                    label(cost),
                )
            }),
        )
        .unwrap()
}

fn abstract_transition(
    category: &AbstractCategory,
    source_stage: u8,
    target_stage: u8,
    cost: u64,
) -> AbstractMorphism {
    category
        .correspondence(
            abstract_object(source_stage),
            abstract_object(target_stage),
            [Voice::Soprano, Voice::Alto, Voice::Tenor, Voice::Bass].map(|voice| {
                Branch::new(
                    AbstractEntity {
                        stage: source_stage,
                        voice,
                    },
                    AbstractEntity {
                        stage: target_stage,
                        voice,
                    },
                    label(cost),
                )
            }),
        )
        .unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Defect {
    None,
    WrongTransformation,
    WrongIdentity,
    WrongTarget,
}

struct VoiceProjection {
    abstract_category: AbstractCategory,
    concrete_category: ConcreteCategory,
    defect: Defect,
}

impl VoiceProjection {
    fn new(defect: Defect) -> Self {
        Self {
            abstract_category: AbstractCategory::new(WitnessAlgebra::new()),
            concrete_category: ConcreteCategory::new(WitnessAlgebra::new()),
            defect,
        }
    }

    fn stage_of_concrete(object: &EntitySet<ConcreteEntity>) -> u8 {
        object.iter().next().expect("nonempty SATB object").stage
    }

    fn empty_abstract(&self, source_stage: u8, target_stage: u8) -> AbstractMorphism {
        self.abstract_category
            .correspondence(
                abstract_object(source_stage),
                abstract_object(target_stage),
                [],
            )
            .unwrap()
    }
}

impl ProjectionFunctor for VoiceProjection {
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
        EntitySet::new(object.iter().map(|entity| AbstractEntity {
            stage: entity.stage,
            voice: entity.voice,
        }))
        .unwrap()
    }

    fn project_morphism(
        &self,
        morphism: &<Self::Concrete as Category>::Mor,
    ) -> <Self::Abstract as Category>::Mor {
        let source_stage = Self::stage_of_concrete(morphism.source());
        let target_stage = Self::stage_of_concrete(morphism.target());
        let identity = morphism.source() == morphism.target();
        if self.defect == Defect::WrongIdentity && identity {
            return self.empty_abstract(source_stage, target_stage);
        }
        if self.defect == Defect::WrongTransformation && source_stage == 0 && target_stage == 1 {
            return self.empty_abstract(source_stage, target_stage);
        }
        if self.defect == Defect::WrongTarget && source_stage == 0 && target_stage == 1 {
            return self.empty_abstract(source_stage, 2);
        }
        self.abstract_category
            .correspondence(
                self.project_object(morphism.source()),
                self.project_object(morphism.target()),
                morphism.branches().map(|(source, target, evidence)| {
                    Branch::new(
                        AbstractEntity {
                            stage: source.stage,
                            voice: source.voice,
                        },
                        AbstractEntity {
                            stage: target.stage,
                            voice: target.voice,
                        },
                        evidence.clone(),
                    )
                }),
            )
            .unwrap()
    }
}

struct Fixture {
    functor: VoiceProjection,
    abstract_objects: Vec<EntitySet<AbstractEntity>>,
    abstract_morphisms: Vec<AbstractMorphism>,
    concrete_objects: Vec<EntitySet<ConcreteEntity>>,
    concrete_morphisms: Vec<ConcreteMorphism>,
}

fn fixture(defect: Defect) -> Fixture {
    let functor = VoiceProjection::new(defect);
    let concrete_objects = (0..=2).map(concrete_object).collect::<Vec<_>>();
    let abstract_objects = (0..=2).map(abstract_object).collect::<Vec<_>>();
    let concrete_first = concrete_transition(&functor.concrete_category, 0, 1, 1);
    let concrete_second = concrete_transition(&functor.concrete_category, 1, 2, 2);
    let concrete_composite = concrete_transition(&functor.concrete_category, 0, 2, 3);
    let abstract_first = abstract_transition(&functor.abstract_category, 0, 1, 1);
    let abstract_second = abstract_transition(&functor.abstract_category, 1, 2, 2);
    let abstract_composite = abstract_transition(&functor.abstract_category, 0, 2, 3);
    let concrete_morphisms = vec![
        functor.concrete_category.id(&concrete_objects[0]),
        functor.concrete_category.id(&concrete_objects[1]),
        functor.concrete_category.id(&concrete_objects[2]),
        concrete_first,
        concrete_second,
        concrete_composite,
    ];
    let mut abstract_morphisms = vec![
        functor.abstract_category.id(&abstract_objects[0]),
        functor.abstract_category.id(&abstract_objects[1]),
        functor.abstract_category.id(&abstract_objects[2]),
        abstract_first,
        abstract_second,
        abstract_composite,
    ];
    for projected in concrete_morphisms
        .iter()
        .map(|morphism| functor.project_morphism(morphism))
    {
        if !abstract_morphisms.contains(&projected) {
            abstract_morphisms.push(projected);
        }
    }
    Fixture {
        functor,
        abstract_objects,
        abstract_morphisms,
        concrete_objects,
        concrete_morphisms,
    }
}

fn check(fixture: &Fixture) -> Vec<neume_cat::projection::ProjectionViolation> {
    check_projection_functor(
        &fixture.functor,
        &BoundedCategoryCarrier::new(
            "abstract SATB transformations",
            &fixture.abstract_objects,
            &fixture.abstract_morphisms,
        ),
        &BoundedCategoryCarrier::new(
            "concrete SATB realizations",
            &fixture.concrete_objects,
            &fixture.concrete_morphisms,
        ),
    )
}

#[test]
fn finite_realization_projection_preserves_the_complete_bounded_category() {
    let violations = check(&fixture(Defect::None));
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn wrong_abstract_transformation_fails_named_composition_preservation() {
    let violations = check(&fixture(Defect::WrongTransformation));
    assert!(
        violations.iter().any(
            |violation| violation.law == ProjectionLaw::PreserveComposition
                && violation.law.name() == "preserve_composition"
        ),
        "{violations:#?}"
    );
}

#[test]
fn wrong_identity_fails_named_identity_preservation() {
    let violations = check(&fixture(Defect::WrongIdentity));
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == ProjectionLaw::PreserveIdentity),
        "{violations:#?}"
    );
}

#[test]
fn wrong_endpoint_fails_named_target_preservation() {
    let violations = check(&fixture(Defect::WrongTarget));
    assert!(
        violations
            .iter()
            .any(|violation| violation.law == ProjectionLaw::PreserveTarget),
        "{violations:#?}"
    );
}

#[test]
fn incomplete_projection_carrier_reports_indices_and_both_scopes() {
    let mut fixture = fixture(Defect::None);
    fixture.abstract_objects.pop();
    fixture.abstract_morphisms.remove(5);
    let violations = check(&fixture);

    let object = violations
        .iter()
        .find(|violation| violation.law == ProjectionLaw::ObjectProjectionClosure)
        .expect("missing projected object must be named");
    assert_eq!(object.assignment.concrete_objects, vec![2]);
    assert_eq!(object.scope.abstract_objects, 2);
    assert_eq!(object.scope.concrete_objects, 3);

    let morphism = violations
        .iter()
        .find(|violation| {
            violation.law == ProjectionLaw::MorphismProjectionClosure
                && violation.assignment.concrete_morphisms == vec![5]
        })
        .expect("missing projected composite must retain its concrete index");
    let rendered = morphism.to_string();
    assert!(rendered.contains("abstract SATB transformations"));
    assert!(rendered.contains("concrete SATB realizations"));
    assert!(rendered.contains("concrete morphisms [5]"));
}
