//! Package-owned Western tonal sonorities.
//!
//! This crate is deliberately not a universal music layer. Letter spelling,
//! twelve-tone equal-temperament realization, tertian qualities, chord
//! extensions, Roman-numeral context, and lead-sheet notation all belong to
//! the Western tonal package implemented here.
//!
//! The structural model keeps notation and realization apart:
//!
//! ```
//! use neume_tonal::{SpelledPitchClass, TonalChord, TriadQuality};
//!
//! let sharp = TonalChord::new(
//!     "C#".parse::<SpelledPitchClass>()?,
//!     TriadQuality::Major,
//! );
//! let flat = TonalChord::new(
//!     "Db".parse::<SpelledPitchClass>()?,
//!     TriadQuality::Major,
//! );
//! assert_ne!(sharp, flat);
//! assert_eq!(sharp.realize(), flat.realize());
//! # Ok::<(), neume_tonal::TonalError>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod analysis;
mod chord;
mod notation;
mod package;
mod pitch;
mod progression;
mod registry;
mod transform;
mod views;
mod voicing;

pub use analysis::{
    AnalysisSubject, AnalyzedSonority, ContextualAnalysis, HarmonicFunction, TonalContext,
    TonalMode,
};
pub use chord::{
    ChordExtension, ExtensionLevel, PitchClassLayer, PitchClassRealization, Polychord,
    SeventhQuality, Suspension, TonalChord, TonalChordBuilder, TonalError, TonalSonority,
    TriadQuality,
};
pub use notation::{ChordSymbol, NotationError};
pub use package::{
    TONAL_FIGURATION_PLAN_SORT, TONAL_KEYBOARD_PLAN_COMPONENT, TONAL_KEYBOARD_PLAN_SORT,
    TONAL_KEYBOARD_VOICING_CAPABILITY, TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION,
    TONAL_PLR_CAPABILITY, TONAL_PLR_COMPONENT, TONAL_WALKING_BASS_CAPABILITY,
    TONAL_WALKING_BASS_PLAN_COMPONENT, TonalFigurationPlan, TonalPackageError,
    decode_keyboard_voicing_plan, decode_sonority_value, decode_tonal_figuration_plan,
    encode_keyboard_voicing_plan, encode_realization_value, encode_sonority_value,
    encode_tonal_figuration_plan, tonal_package_contract, tonal_package_definition,
};
pub use pitch::{
    Accidental, AlteredDegree, DegreeAlteration, DegreeNumber, DiatonicLetter, SpelledPitchClass,
};
pub use progression::{
    TONAL_PROGRESSION_RECIPES, TonalProgressionEdge, TonalProgressionError, TonalProgressionNode,
    TonalProgressionRecipe, TonalProgressionRelation, TonalProgressionWalk,
    tonal_progression_recipe,
};
pub use registry::{
    TonalRegistryError, register_tonal_transform_primitives, tonal_discovery_term,
    tonal_transform_term,
};
pub use transform::{
    ChromaticInterval, Direction, DiscoveryCandidate, DiscoveryPolicy, EnharmonicPreference,
    ModulationPath, ModulationStep, PlrGenerator, RankingPolicy, TonalMorphism,
    TonalTransformDescriptor, TonalTransformError, TonalTransformKind, TonalTransformPath,
    TonalTransformStep, apply_tonal_transform, discover_transformations,
    tonal_transform_descriptors,
};
pub use views::{
    ChordSymbolOptic, ChordSymbolProjection, NashvilleNumberOptic, NashvilleNumberProjection,
    ProjectionFidelity, ReadOnlyTonalProjection, RomanNumeralOptic, RomanNumeralProjection,
    TonalChordShape, TonalViewComplement, TonalViewDocument, TonalViewError, TonnetzOptic,
    TonnetzPitchClassSummary, TonnetzProjection, TonnetzViewComplement, TonnetzViewDocument,
};
pub use voicing::{
    ArpeggioMotion, BassMotion, Doubling, KeyboardMaterializationSpec, KeyboardMaterializer,
    KeyboardRuntimeRegistration, KeyboardVoicingCandidate, KeyboardVoicingGenerator,
    KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion, TonalVoicingError, TopLine,
    VoicingInversion, VoicingTexture, keyboard_candidate_notes,
    register_keyboard_policy_evaluators, register_keyboard_runtime,
};
