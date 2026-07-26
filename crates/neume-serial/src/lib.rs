//! Pitch-class set and ordered serial structures.
//!
//! This package keeps unordered pitch-class sets and ordered series as
//! distinct Rust types and distinct transform sorts. Its affine operations
//! delegate to the checked [`neume_cat::instances::series::SerialOp`] group
//! action; set transposition additionally delegates to the existing
//! [`neume_cat::instances::onset_set::OnsetSet`] action.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod analysis;
mod model;
mod registry;

pub use analysis::{
    CombinatorialPartner, CombinatorialRelation, SetClassRelation, SetClassRelations,
};
pub use model::{IntervalClassVector, OrderedSeries, PitchClassSet, SerialError, SerialOperation};
pub use registry::{
    SerialRegistryError, SerialValue, SeriesTransform, SetTransform,
    register_serial_transform_primitives, series_transform_term, set_transform_term,
};
