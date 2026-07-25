//! # neume-recipe
//!
//! The Grothendieck fibration over neume Genre, expressed as a
//! [`panproto_gat::Theory`] (see [`theories::fibration`]).
//!
//! A Genre's recipes bind to mathematical instances via the registry
//! fibration: Genres are the *base* of the fibration; the *fibre* over a
//! Genre is the bundle of categorical-trait instances its recipes resolve
//! to (e.g. `Arc<dyn DynGis>` for the pitch recipe, `Arc<dyn DynOperad>` for
//! the form recipe, ...). A Genre therefore *is* the data; its behaviour is
//! the bundle. The two are kept in sync by the two axioms of
//! [`theories::fibration::theory`]:
//!
//! - `round_trip`: `project(lift(g)) = g`
//! - `colimit_preservation`: `lift(pushout(g1, g2)) = pushout_bundle(lift(g1), lift(g2))`
//!
//! `check_model` certifies that any concrete fibration impl satisfies both.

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
    BridgeFn, BridgeRegistry, RecipeBridge, default_registry as default_bridge_registry,
    nineteen_edo_to_twelve_tet, twelve_to_nineteen_edo, twelve_to_twenty_four_edo,
    twenty_four_edo_to_twelve_tet,
};
pub use cycle::{
    RhythmCycleError, cycle_form_from_rhythm_recipe, cycle_form_from_rhythm_recipe_at_ppq,
    rhythm_recipe_beat_unit,
};
pub use instances::neume_genre_fibration::resolve_space_group;
pub use instances::pitch_axis_fibration::resolve_pitch_gis;

pub use dyn_traits::{
    AbelianGroupAdapter, CyclicTowerAdapter, DynAbelianGroup, DynCyclicTower, DynGis, DynGroupoid,
    DynOperad, DynTuning, GisAdapter, GroupoidAdapter, OperadAdapter, TuningAdapter,
    tuning_for_gis,
};
pub use gis_walk::{RecipeWalkGis, plr_groupoid_walk, resolve_gis_walk};
pub use series::{
    DynSeries, EdoSeriesAdapter, SERIES_OPERATIONS, SeriesOperationDescriptor, SeriesTransform,
    resolve_series, series_operation,
};
