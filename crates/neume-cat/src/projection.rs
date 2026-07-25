//! Panproto-independent projection functors and bounded law checking.
//!
//! A projection functor connects a concrete [`crate::Category`] to an abstract
//! [`crate::Category`]. It maps both objects and morphisms and must preserve
//! source, target, identity, and every defined composition. This module does
//! not define another category trait and does not assume that either category
//! is a groupoid, correspondence category, or any particular musical domain.
//!
//! [`check_projection_functor`] exhaustively checks the supplied finite
//! carriers. Each [`ProjectionViolation`] records stable law names, explicit
//! abstract/concrete carrier indices, and a [`ProjectionCarrierScope`] naming
//! both sides and their sizes. Passing complete finite carriers is a complete
//! finite verification. Passing samples is sound for discovered violations but
//! is not a proof outside the declared scope.

use std::fmt;

use crate::Category;

/// A functor projecting concrete category values to abstract category values.
///
/// Implementations must satisfy:
///
/// - `P(src(f)) = src(P(f))`;
/// - `P(tgt(f)) = tgt(P(f))`;
/// - `P(id(x)) = id(P(x))`; and
/// - `P(f ; g) = P(f) ; P(g)` whenever `f ; g` is defined.
///
/// The object and morphism maps need not be injective or surjective.
pub trait ProjectionFunctor {
    /// Abstract category.
    type Abstract: Category;

    /// Concrete realization category.
    type Concrete: Category;

    /// Borrow the abstract category operations.
    fn abstract_category(&self) -> &Self::Abstract;

    /// Borrow the concrete category operations.
    fn concrete_category(&self) -> &Self::Concrete;

    /// Project one concrete object.
    #[must_use]
    fn project_object(
        &self,
        object: &<Self::Concrete as Category>::Obj,
    ) -> <Self::Abstract as Category>::Obj;

    /// Project one concrete morphism.
    #[must_use]
    fn project_morphism(
        &self,
        morphism: &<Self::Concrete as Category>::Mor,
    ) -> <Self::Abstract as Category>::Mor;
}

/// Named finite carrier passed to [`check_projection_functor`].
#[derive(Debug, Clone, Copy)]
pub struct BoundedCategoryCarrier<'a, C>
where
    C: Category,
{
    name: &'a str,
    objects: &'a [C::Obj],
    morphisms: &'a [C::Mor],
}

impl<'a, C> BoundedCategoryCarrier<'a, C>
where
    C: Category,
{
    /// Declare a bounded carrier and its diagnostic name.
    #[must_use]
    pub const fn new(name: &'a str, objects: &'a [C::Obj], morphisms: &'a [C::Mor]) -> Self {
        Self {
            name,
            objects,
            morphisms,
        }
    }

    /// Diagnostic scope name.
    #[must_use]
    pub const fn name(&self) -> &str {
        self.name
    }

    /// Declared object carrier.
    #[must_use]
    pub const fn objects(&self) -> &[C::Obj] {
        self.objects
    }

    /// Declared morphism carrier.
    #[must_use]
    pub const fn morphisms(&self) -> &[C::Mor] {
        self.morphisms
    }
}

/// Explicit abstract/concrete carrier scope attached to every violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionCarrierScope {
    /// Abstract carrier name.
    pub abstract_name: String,
    /// Number of declared abstract objects.
    pub abstract_objects: usize,
    /// Number of declared abstract morphisms.
    pub abstract_morphisms: usize,
    /// Concrete carrier name.
    pub concrete_name: String,
    /// Number of declared concrete objects.
    pub concrete_objects: usize,
    /// Number of declared concrete morphisms.
    pub concrete_morphisms: usize,
}

impl fmt::Display for ProjectionCarrierScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "abstract `{}` (objects={}, morphisms={}); concrete `{}` (objects={}, morphisms={})",
            self.abstract_name,
            self.abstract_objects,
            self.abstract_morphisms,
            self.concrete_name,
            self.concrete_objects,
            self.concrete_morphisms
        )
    }
}

/// Stable carrier indices involved in one projection-law assignment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectionAssignment {
    /// Indices in the declared abstract object carrier.
    pub abstract_objects: Vec<usize>,
    /// Indices in the declared abstract morphism carrier.
    pub abstract_morphisms: Vec<usize>,
    /// Indices in the declared concrete object carrier.
    pub concrete_objects: Vec<usize>,
    /// Indices in the declared concrete morphism carrier.
    pub concrete_morphisms: Vec<usize>,
}

impl fmt::Display for ProjectionAssignment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "abstract objects {:?}, abstract morphisms {:?}, concrete objects {:?}, concrete morphisms {:?}",
            self.abstract_objects,
            self.abstract_morphisms,
            self.concrete_objects,
            self.concrete_morphisms
        )
    }
}

/// Stable laws checked by [`check_projection_functor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProjectionLaw {
    /// Abstract morphism source is outside the declared abstract object scope.
    AbstractSourceClosure,
    /// Abstract morphism target is outside the declared abstract object scope.
    AbstractTargetClosure,
    /// Concrete morphism source is outside the declared concrete object scope.
    ConcreteSourceClosure,
    /// Concrete morphism target is outside the declared concrete object scope.
    ConcreteTargetClosure,
    /// An abstract identity is absent from the abstract morphism scope.
    AbstractIdentityClosure,
    /// A concrete identity is absent from the concrete morphism scope.
    ConcreteIdentityClosure,
    /// An abstract composite is absent from the abstract morphism scope.
    AbstractCompositionClosure,
    /// A concrete composite is absent from the concrete morphism scope.
    ConcreteCompositionClosure,
    /// A projected object is absent from the abstract object scope.
    ObjectProjectionClosure,
    /// A projected morphism is absent from the abstract morphism scope.
    MorphismProjectionClosure,
    /// Object/morphism projection does not preserve source.
    PreserveSource,
    /// Object/morphism projection does not preserve target.
    PreserveTarget,
    /// Projection does not preserve an identity.
    PreserveIdentity,
    /// Projection does not preserve a defined composition.
    PreserveComposition,
}

impl ProjectionLaw {
    /// Stable adapter-facing equation/check name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AbstractSourceClosure => "abstract_source_closure",
            Self::AbstractTargetClosure => "abstract_target_closure",
            Self::ConcreteSourceClosure => "concrete_source_closure",
            Self::ConcreteTargetClosure => "concrete_target_closure",
            Self::AbstractIdentityClosure => "abstract_identity_closure",
            Self::ConcreteIdentityClosure => "concrete_identity_closure",
            Self::AbstractCompositionClosure => "abstract_composition_closure",
            Self::ConcreteCompositionClosure => "concrete_composition_closure",
            Self::ObjectProjectionClosure => "object_projection_closure",
            Self::MorphismProjectionClosure => "morphism_projection_closure",
            Self::PreserveSource => "preserve_source",
            Self::PreserveTarget => "preserve_target",
            Self::PreserveIdentity => "preserve_identity",
            Self::PreserveComposition => "preserve_composition",
        }
    }
}

/// One named bounded projection-functor violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionViolation {
    /// Violated law.
    pub law: ProjectionLaw,
    /// Complete declared carrier scope.
    pub scope: ProjectionCarrierScope,
    /// Concrete and abstract carrier indices participating in the check.
    pub assignment: ProjectionAssignment,
    /// Human-readable comparison.
    pub detail: String,
}

impl fmt::Display for ProjectionViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} in {} at {}: {}",
            self.law.name(),
            self.scope,
            self.assignment,
            self.detail
        )
    }
}

/// Exhaustively check a projection functor on named bounded carriers.
///
/// The checker validates both carrier scopes before checking projection
/// closure and the four functor preservation laws. Identity and composition
/// results are also required to occur in the corresponding declared morphism
/// carriers, so an accidentally incomplete "complete" carrier produces named
/// closure failures rather than a misleading pass.
#[must_use]
pub fn check_projection_functor<F>(
    functor: &F,
    abstract_carrier: &BoundedCategoryCarrier<'_, F::Abstract>,
    concrete_carrier: &BoundedCategoryCarrier<'_, F::Concrete>,
) -> Vec<ProjectionViolation>
where
    F: ProjectionFunctor,
{
    let abstract_category = functor.abstract_category();
    let concrete_category = functor.concrete_category();
    let scope = ProjectionCarrierScope {
        abstract_name: abstract_carrier.name.to_owned(),
        abstract_objects: abstract_carrier.objects.len(),
        abstract_morphisms: abstract_carrier.morphisms.len(),
        concrete_name: concrete_carrier.name.to_owned(),
        concrete_objects: concrete_carrier.objects.len(),
        concrete_morphisms: concrete_carrier.morphisms.len(),
    };
    let mut violations = Vec::new();
    let mut record = |law, assignment, detail| {
        violations.push(ProjectionViolation {
            law,
            scope: scope.clone(),
            assignment,
            detail,
        });
    };

    for (abstract_morphism_index, morphism) in abstract_carrier.morphisms.iter().enumerate() {
        let source = abstract_category.src(morphism);
        let target = abstract_category.tgt(morphism);
        if index_of(abstract_carrier.objects, &source).is_none() {
            record(
                ProjectionLaw::AbstractSourceClosure,
                ProjectionAssignment {
                    abstract_morphisms: vec![abstract_morphism_index],
                    ..ProjectionAssignment::default()
                },
                format!("abstract source {source:?} is outside object scope"),
            );
        }
        if index_of(abstract_carrier.objects, &target).is_none() {
            record(
                ProjectionLaw::AbstractTargetClosure,
                ProjectionAssignment {
                    abstract_morphisms: vec![abstract_morphism_index],
                    ..ProjectionAssignment::default()
                },
                format!("abstract target {target:?} is outside object scope"),
            );
        }
    }

    for (concrete_morphism_index, morphism) in concrete_carrier.morphisms.iter().enumerate() {
        let source = concrete_category.src(morphism);
        let target = concrete_category.tgt(morphism);
        if index_of(concrete_carrier.objects, &source).is_none() {
            record(
                ProjectionLaw::ConcreteSourceClosure,
                ProjectionAssignment {
                    concrete_morphisms: vec![concrete_morphism_index],
                    ..ProjectionAssignment::default()
                },
                format!("concrete source {source:?} is outside object scope"),
            );
        }
        if index_of(concrete_carrier.objects, &target).is_none() {
            record(
                ProjectionLaw::ConcreteTargetClosure,
                ProjectionAssignment {
                    concrete_morphisms: vec![concrete_morphism_index],
                    ..ProjectionAssignment::default()
                },
                format!("concrete target {target:?} is outside object scope"),
            );
        }
    }

    for (abstract_object_index, object) in abstract_carrier.objects.iter().enumerate() {
        let identity = abstract_category.id(object);
        if index_of(abstract_carrier.morphisms, &identity).is_none() {
            record(
                ProjectionLaw::AbstractIdentityClosure,
                ProjectionAssignment {
                    abstract_objects: vec![abstract_object_index],
                    ..ProjectionAssignment::default()
                },
                format!("abstract identity {identity:?} is outside morphism scope"),
            );
        }
    }

    for (first_index, first) in abstract_carrier.morphisms.iter().enumerate() {
        for (second_index, second) in abstract_carrier.morphisms.iter().enumerate() {
            if abstract_category.tgt(first) != abstract_category.src(second) {
                continue;
            }
            let Some(composite) = abstract_category.compose(first, second) else {
                continue;
            };
            if index_of(abstract_carrier.morphisms, &composite).is_none() {
                record(
                    ProjectionLaw::AbstractCompositionClosure,
                    ProjectionAssignment {
                        abstract_morphisms: vec![first_index, second_index],
                        ..ProjectionAssignment::default()
                    },
                    format!("abstract composite {composite:?} is outside morphism scope"),
                );
            }
        }
    }

    for (concrete_object_index, object) in concrete_carrier.objects.iter().enumerate() {
        let projected_object = functor.project_object(object);
        let abstract_object_index = index_of(abstract_carrier.objects, &projected_object);
        if abstract_object_index.is_none() {
            record(
                ProjectionLaw::ObjectProjectionClosure,
                ProjectionAssignment {
                    concrete_objects: vec![concrete_object_index],
                    ..ProjectionAssignment::default()
                },
                format!("projected object {projected_object:?} is outside abstract object scope"),
            );
        }

        let concrete_identity = concrete_category.id(object);
        if index_of(concrete_carrier.morphisms, &concrete_identity).is_none() {
            record(
                ProjectionLaw::ConcreteIdentityClosure,
                ProjectionAssignment {
                    concrete_objects: vec![concrete_object_index],
                    ..ProjectionAssignment::default()
                },
                format!("concrete identity {concrete_identity:?} is outside morphism scope"),
            );
        }
        let projected_identity = functor.project_morphism(&concrete_identity);
        let expected_identity = abstract_category.id(&projected_object);
        if projected_identity != expected_identity {
            let mut abstract_morphisms = index_of(abstract_carrier.morphisms, &expected_identity)
                .into_iter()
                .collect::<Vec<_>>();
            push_index(
                &mut abstract_morphisms,
                index_of(abstract_carrier.morphisms, &projected_identity),
            );
            record(
                ProjectionLaw::PreserveIdentity,
                ProjectionAssignment {
                    abstract_objects: abstract_object_index.into_iter().collect(),
                    abstract_morphisms,
                    concrete_objects: vec![concrete_object_index],
                    ..ProjectionAssignment::default()
                },
                format!("{projected_identity:?} != {expected_identity:?}"),
            );
        }
        if index_of(abstract_carrier.morphisms, &projected_identity).is_none() {
            record(
                ProjectionLaw::MorphismProjectionClosure,
                ProjectionAssignment {
                    abstract_objects: abstract_object_index.into_iter().collect(),
                    concrete_objects: vec![concrete_object_index],
                    ..ProjectionAssignment::default()
                },
                format!("projected identity {projected_identity:?} is outside abstract scope"),
            );
        }
    }

    for (concrete_morphism_index, morphism) in concrete_carrier.morphisms.iter().enumerate() {
        let projected = functor.project_morphism(morphism);
        let abstract_morphism_index = index_of(abstract_carrier.morphisms, &projected);
        if abstract_morphism_index.is_none() {
            record(
                ProjectionLaw::MorphismProjectionClosure,
                ProjectionAssignment {
                    concrete_morphisms: vec![concrete_morphism_index],
                    ..ProjectionAssignment::default()
                },
                format!("projected morphism {projected:?} is outside abstract morphism scope"),
            );
        }

        let concrete_source = concrete_category.src(morphism);
        let projected_source = functor.project_object(&concrete_source);
        let morphism_source = abstract_category.src(&projected);
        if projected_source != morphism_source {
            let mut abstract_objects = index_of(abstract_carrier.objects, &projected_source)
                .into_iter()
                .collect::<Vec<_>>();
            push_index(
                &mut abstract_objects,
                index_of(abstract_carrier.objects, &morphism_source),
            );
            record(
                ProjectionLaw::PreserveSource,
                ProjectionAssignment {
                    abstract_objects,
                    abstract_morphisms: abstract_morphism_index.into_iter().collect(),
                    concrete_objects: index_of(concrete_carrier.objects, &concrete_source)
                        .into_iter()
                        .collect(),
                    concrete_morphisms: vec![concrete_morphism_index],
                },
                format!("{projected_source:?} != {morphism_source:?}"),
            );
        }

        let concrete_target = concrete_category.tgt(morphism);
        let projected_target = functor.project_object(&concrete_target);
        let morphism_target = abstract_category.tgt(&projected);
        if projected_target != morphism_target {
            let mut abstract_objects = index_of(abstract_carrier.objects, &projected_target)
                .into_iter()
                .collect::<Vec<_>>();
            push_index(
                &mut abstract_objects,
                index_of(abstract_carrier.objects, &morphism_target),
            );
            record(
                ProjectionLaw::PreserveTarget,
                ProjectionAssignment {
                    abstract_objects,
                    abstract_morphisms: abstract_morphism_index.into_iter().collect(),
                    concrete_objects: index_of(concrete_carrier.objects, &concrete_target)
                        .into_iter()
                        .collect(),
                    concrete_morphisms: vec![concrete_morphism_index],
                },
                format!("{projected_target:?} != {morphism_target:?}"),
            );
        }
    }

    for (first_index, first) in concrete_carrier.morphisms.iter().enumerate() {
        for (second_index, second) in concrete_carrier.morphisms.iter().enumerate() {
            if concrete_category.tgt(first) != concrete_category.src(second) {
                continue;
            }
            let Some(concrete_composite) = concrete_category.compose(first, second) else {
                record(
                    ProjectionLaw::PreserveComposition,
                    ProjectionAssignment {
                        concrete_morphisms: vec![first_index, second_index],
                        ..ProjectionAssignment::default()
                    },
                    "concrete category rejected a composable pair".to_owned(),
                );
                continue;
            };
            let concrete_composite_index =
                index_of(concrete_carrier.morphisms, &concrete_composite);
            if concrete_composite_index.is_none() {
                record(
                    ProjectionLaw::ConcreteCompositionClosure,
                    ProjectionAssignment {
                        concrete_morphisms: vec![first_index, second_index],
                        ..ProjectionAssignment::default()
                    },
                    format!("concrete composite {concrete_composite:?} is outside scope"),
                );
            }

            let projected_first = functor.project_morphism(first);
            let projected_second = functor.project_morphism(second);
            let projected_composite = functor.project_morphism(&concrete_composite);
            let abstract_composite = abstract_category.compose(&projected_first, &projected_second);
            if abstract_composite.as_ref() != Some(&projected_composite) {
                let mut abstract_morphisms = Vec::new();
                for index in [
                    index_of(abstract_carrier.morphisms, &projected_first),
                    index_of(abstract_carrier.morphisms, &projected_second),
                    index_of(abstract_carrier.morphisms, &projected_composite),
                ] {
                    push_index(&mut abstract_morphisms, index);
                }
                let mut concrete_morphisms = vec![first_index, second_index];
                push_index(&mut concrete_morphisms, concrete_composite_index);
                record(
                    ProjectionLaw::PreserveComposition,
                    ProjectionAssignment {
                        abstract_morphisms,
                        concrete_morphisms,
                        ..ProjectionAssignment::default()
                    },
                    format!("{abstract_composite:?} != Some({projected_composite:?})"),
                );
            }
            if index_of(abstract_carrier.morphisms, &projected_composite).is_none() {
                let mut concrete_morphisms = vec![first_index, second_index];
                push_index(&mut concrete_morphisms, concrete_composite_index);
                record(
                    ProjectionLaw::AbstractCompositionClosure,
                    ProjectionAssignment {
                        concrete_morphisms,
                        ..ProjectionAssignment::default()
                    },
                    format!("projected composite {projected_composite:?} is outside scope"),
                );
            }
        }
    }
    violations
}

fn index_of<T: PartialEq>(carrier: &[T], value: &T) -> Option<usize> {
    carrier.iter().position(|candidate| candidate == value)
}

fn push_index(indices: &mut Vec<usize>, index: Option<usize>) {
    if let Some(index) = index.filter(|index| !indices.contains(index)) {
        indices.push(index);
    }
}
