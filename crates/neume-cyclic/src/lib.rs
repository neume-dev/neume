//! Cyclic hierarchy and complementary ensemble realization.
//!
//! This package keeps its abstract carriers independent of chord, scale,
//! tuning, and Western voice-leading concepts. A [`CyclicEnsemblePlan`]
//! combines:
//!
//! - a pointed [`CycleForm`](neume_core::CycleForm);
//! - a [`CycleHierarchy`] built from the existing free-hierarchy operad;
//! - nested role structure from
//!   [`EnsembleOp`](neume_cat::instances::ensemble_operad::EnsembleOp);
//! - complementary phase ownership delegated to
//!   [`RoleScheme`](neume_pattern_transform::RoleScheme);
//! - cycle-anchored density and punctuation delegated to the existing pattern
//!   transforms; and
//! - global selection and correspondence evidence delegated to
//!   [`RealizationEngine`](neume_realize::RealizationEngine).
//!
//! The MIDI adapter is deliberately concrete. MIDI notes are output
//! coordinates supplied by the caller, not pitch structure in the universal
//! carrier.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod javanese_package;
mod model;
mod package;
mod realize;
mod transition;

pub use javanese_package::{
    JAVANESE_PATHET_CORPUS_ID, JAVANESE_PATHET_ID, JAVANESE_PATHET_PACKAGE_ID,
    JAVANESE_PATHET_PACKAGE_VERSION, JAVANESE_PATHET_TUNING_ID, JAVANESE_TRANSITION_CORPUS_ID,
    JAVANESE_TRANSITION_ID, JavanesePathetPackageError, javanese_pathet_teaching_package_contract,
};
pub use model::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    CyclicModelError, DensityLevel, EnsemblePlanBuilder,
};
pub use package::{
    CYCLIC_PACKAGE_ID, CYCLIC_PACKAGE_VERSION, CYCLIC_PLAN_SORT, CyclicPackageError,
    CyclicPackagePlan, cyclic_package_contract, cyclic_package_definition,
    decode_cyclic_package_plan, encode_cyclic_package_plan,
};
pub use realize::{
    CyclicRealization, CyclicRealizationError, ENSEMBLE_PROFILE, cyclic_context,
    cyclic_context_with_capacity, cyclic_transition_context, realize, realize_in_context,
};
pub use transition::{
    CyclicTransitionError, CyclicTransitionEvidence, certify_cyclic_transition,
    certify_scheduled_transition,
};
