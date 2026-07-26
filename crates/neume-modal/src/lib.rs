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

mod model;
mod structure;
mod yaman;

pub use model::{
    Cadence, CharacteristicGesture, DirectionalFramework, FrameworkError, MelodicDirection,
    MelodicPole, MelodicPosition, MelodicRoute, MovementKind, PoleFunction, RegisterBand,
    RouteDiagnostic, RouteMovement,
};
pub use structure::{
    RouteProjection, RouteProjectionError, RouteStructuralAnalysis, analyze_route, decode_route,
    project_route,
};
pub use yaman::{YAMAN_SOURCES, pedagogical_yaman, pedagogical_yaman_opening};
