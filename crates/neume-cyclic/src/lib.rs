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

mod model;
mod package;
mod realize;

pub use model::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    CyclicModelError, DensityLevel, EnsemblePlanBuilder,
};
pub use package::{
    CYCLIC_PACKAGE_ID, CYCLIC_PACKAGE_VERSION, CyclicPackageError, cyclic_package_contract,
};
pub use realize::{
    CyclicRealization, CyclicRealizationError, ENSEMBLE_PROFILE, cyclic_context,
    cyclic_context_with_capacity, realize, realize_in_context,
};
