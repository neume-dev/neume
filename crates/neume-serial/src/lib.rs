//! Pitch-class set and ordered serial structures.
//!
//! This package keeps unordered pitch-class sets and ordered series as
//! distinct Rust types and distinct transform sorts. Its affine operations
//! delegate to the checked [`neume_cat::instances::series::SerialOp`] group
//! action; set transposition additionally delegates to the existing
//! [`neume_cat::instances::onset_set::OnsetSet`] action.
//!
//! ```
//! use neume_serial::{OrderedSeries, PitchClassSet};
//!
//! let set = PitchClassSet::try_new([0, 4, 7, 0])?;
//! assert_eq!(set.pitch_classes(), vec![0, 4, 7]);
//! assert_eq!(set.prime_form(), vec![0, 3, 7]);
//!
//! let row = OrderedSeries::try_new([0, 1, 4, 2, 7, 6, 9, 8, 3, 5, 11, 10])?;
//! assert_eq!(row.retrograde().pitch_classes()[0], 10);
//! assert_eq!(row.multiply(5)?.pitch_classes()[1], 5);
//! # Ok::<(), neume_serial::SerialError>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod analysis;
mod model;
mod package;
mod realization;
mod registry;
mod views;

pub use analysis::{
    CombinatorialPartner, CombinatorialRelation, SetClassRelation, SetClassRelations,
};
pub use model::{IntervalClassVector, OrderedSeries, PitchClassSet, SerialError, SerialOperation};
pub use package::{
    SERIAL_PACKAGE_ID, SERIAL_PACKAGE_VERSION, SERIAL_REALIZATION_PLAN_SORT, SerialPackageError,
    decode_ordered_series_value, decode_pitch_class_set_value, decode_serial_realization_plan,
    encode_ordered_series_value, encode_pitch_class_set_value, encode_serial_realization_plan,
    serial_package_contract, serial_package_definition,
};
pub use realization::{
    SerialPitchTarget, SerialRealizationError, SerialRealizationPlan, SerialRhythmTarget,
    SerialRowForm,
};
pub use registry::{
    SerialRegistryError, SerialValue, SeriesTransform, SetTransform,
    register_serial_transform_primitives, series_transform_term, set_transform_term,
};
pub use views::{
    IntervalVectorSummary, SerialProjectionFidelity, SerialSourceIdentities, SerialViewError,
    SeriesAggregateSummary, SeriesOptic, SeriesProjection, SeriesViewComplement,
    SeriesViewDocument, SetClassEmbedding, SetClassOptic, SetClassProjection,
    SetClassViewComplement, SetClassViewDocument,
};
