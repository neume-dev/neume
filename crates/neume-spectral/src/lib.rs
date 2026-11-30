//! Exact-ratio lattice and spectral models.
//!
//! This is a package, not a universal pitch layer. Its structural carriers
//! are exact positive ratios and prime-exponent lattice points; they contain
//! no pitch class, octave quotient, MIDI note, or modulo-12 assumption.
//! Equal-tempered MIDI appears only in the explicitly lossy
//! [`ApproximationCriterion::NearestTwelveEdoSemitone`] realization bridge.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod dsl;
mod package;
mod ratio;
mod realize;
mod spectrum;
mod views;

pub use dsl::{decode_spectral_realization_plan, encode_spectral_realization_plan};
pub use package::{
    SPECTRAL_PACKAGE_ID, SPECTRAL_PACKAGE_VERSION, SPECTRAL_REALIZATION_PLAN_SORT,
    SpectralPackageError, spectral_package_contract, spectral_package_definition,
};
pub use ratio::{LatticeSonority, PrimeBasis, RatioSonority, SpectralModelError};
pub use realize::{
    ApproximationCriterion, ApproximationReport, EXACT_PROFILE_NAME, MIDI_PROFILE_NAME,
    MidiApproximationMaterializer, RatioEvent, RatioMaterializer, RetuningPoint,
    RetuningTrajectory, SpectralCandidateGenerator, SpectralRealizationPlan,
    exact_instrument_profile, midi_instrument_profile, spectral_candidate_approximations,
    spectral_candidate_ratios, spectral_candidate_target,
};
pub use spectrum::{PartialSpectrum, SpectralPartial};
pub use views::{
    ApproximateCentsProjection, ExactRatioOptic, ExactRatioProjection, LatticePointOptic,
    LatticePointProjection, SpectralProjectionFidelity, SpectralSourceIdentities,
    SpectralViewComplement, SpectralViewDocument, SpectralViewError,
};
