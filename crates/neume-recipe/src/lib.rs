//! # neume-recipe
//!
//! The bundle-section merge algebra over neume Genre, expressed as a
//! [`panproto_gat::Theory`] (see [`theories::section_merge`]).
//!
//! A Genre's recipe names resolve to a bundle of mathematical instances
//! (for example `Arc<dyn DynGis>` for pitch). Bundle construction is a
//! section of metadata projection and a homomorphism for the declared merge.
//! The two checked equations are:
//! [`theories::section_merge::theory`]:
//!
//! - `section_retraction`: `project(lift(g)) = g`
//! - `merge_preservation`:
//!   `lift(merge_genre(g1, g2)) = merge_bundle(lift(g1), lift(g2))`
//!
//! `check_model` checks both equations on every assignment from the supplied
//! finite carriers. It is exhaustive globally only for complete carriers.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod bridge;
pub mod cycle;
pub mod dyn_traits;
pub mod gis_walk;
pub mod instances;
pub mod laws;
pub mod series;
pub mod theories;

pub use bridge::{
    BridgeError, BridgeLawEvidence, BridgeRegistry, RecipeBridge, RecipeComplement, RecipeGet,
    RecipePut, RecipeState, default_registry as default_bridge_registry,
    nineteen_edo_to_twelve_tet, twelve_to_nineteen_edo, twelve_to_twenty_four_edo,
    twenty_four_edo_to_twelve_tet,
};
pub use cycle::{
    RhythmCycleError, cycle_form_from_rhythm_recipe, cycle_form_from_rhythm_recipe_at_ppq,
    rhythm_recipe_beat_unit,
};
pub use instances::neume_genre_section_merge::resolve_space_group;
pub use instances::pitch_axis_section_merge::resolve_pitch_gis;

pub use dyn_traits::{
    AbelianGroupAdapter, CyclicTowerAdapter, DynAbelianGroup, DynCyclicTower, DynGis, DynGroupoid,
    DynOperad, DynSubstitutionAlgebra, DynTuning, GisAdapter, GroupoidAdapter, OperadAdapter,
    TemporalMediaSubstitutionAdapter, TuningAdapter, tuning_for_gis,
};
pub use gis_walk::{RecipeWalkGis, plr_groupoid_walk, resolve_gis_walk};
pub use series::{
    DynSeries, EdoSeriesAdapter, SERIES_OPERATIONS, SeriesOperationDescriptor, SeriesTransform,
    resolve_series, series_operation,
};
