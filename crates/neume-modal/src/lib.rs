//! Directional modal and melodic frameworks.
//!
//! This crate represents melodic hierarchy before realization: poles,
//! direction-dependent carriers, register bands, characteristic gestures,
//! phrase routes, and cadences remain distinct structural data. The
//! [`DirectionalFramework`] adapter also implements Neume's existing modal
//! transform seams, but a [`MelodicRoute`] is never reduced to a generated
//! scale walk.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod javanese;
mod model;
mod package;
mod realize;
mod structure;
mod yaman;

pub use javanese::{
    CentralJavaneseTeachingContext, JAVANESE_PATHET_LIMITS, JAVANESE_PATHET_SOURCES,
    JAVANESE_TEACHING_CORPUS_ID, JAVANESE_TEACHING_PATHET_ID, JAVANESE_TEACHING_ROUTE_ID,
    JAVANESE_TEACHING_TUNING_ID, PathetClaim, PathetClaimEvidence, PathetClaimRequest,
    PathetModelingLimit, PathetScopeError, PathetSource, TeachingPathetProfile,
    TeachingRegisterFunction, TeachingTuningIdentity, central_javanese_slendro_sanga_route,
    central_javanese_slendro_sanga_teaching,
};
pub use model::{
    Cadence, CharacteristicGesture, DirectionalFramework, FrameworkError, MelodicDirection,
    MelodicPole, MelodicPosition, MelodicRoute, MovementKind, PoleFunction, RegisterBand,
    RouteDiagnostic, RouteMovement,
};
pub use package::{
    MODAL_PACKAGE_ID, MODAL_PACKAGE_VERSION, MODAL_REALIZATION_PLAN_SORT, ModalPackageError,
    decode_modal_realization_plan, encode_modal_realization_plan, modal_package_contract,
    modal_package_definition,
};
pub use realize::{
    ModalGesturePolicy, ModalMidiEvent, ModalRealizationError, ModalRealizationPlan,
};
pub use structure::{
    RouteProjection, RouteProjectionError, RouteStructuralAnalysis, analyze_route, decode_route,
    project_route,
};
pub use yaman::{YAMAN_SOURCES, pedagogical_yaman, pedagogical_yaman_opening};
