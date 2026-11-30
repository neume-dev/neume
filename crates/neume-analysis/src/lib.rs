//! Certified musical feature analysis.
//!
//! An analyzer projects a concrete [`neume_core::Pattern`] into a declared
//! feature space. Each feature space records its neume feature axis, metric,
//! dimensionality, and symmetry laws. The law harness checks those claims on
//! finite pattern carriers using the existing pattern actions.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod analyzer;
pub mod builtins;
pub mod correspondence_motion;
pub mod laws;
pub mod objective;
pub mod search;
pub mod structural;

pub use analyzer::{
    AnalysisCtx, AnalysisError, Analyzer, AnalyzerRegistry, Axis, FeatureSpace, FeatureVec,
    MeterSpec, Symmetry,
};
pub use builtins::{
    Contour, Density, IcVector, PcHistogram, Syncopation, contour, density, ic_vector,
    pc_histogram, syncopation,
};
pub use correspondence_motion::{
    CorrespondenceMotion, CorrespondenceMotionError, CorrespondenceSide, correspondence_motion,
};
pub use laws::{DEFAULT_TOLERANCE, EquivarianceViolation, check_equivariance};
pub use objective::{
    CURRENT_OBJECTIVE_VERSION, DistKind, Objective, ObjectiveError, Target, Term, distance,
    mahalanobis_distance, project_genre_target, score,
};
pub use search::{
    AnalysisSearchObjective, ContourRuns, Interaction, IntervalHistogram, OnsetDensity,
    RegisterCentroid, SearchAnalysisError, VelocityProfile, interaction_recipe_target,
    search_analyzer_registry,
};
pub use structural::{ReductionAnalyzer, TreeBuilder, TreeFold, skeleton_distance};
