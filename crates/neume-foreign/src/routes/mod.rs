//! Capability-indexed semantic translation routes.
//!
//! These routes sit above Panproto's concrete-syntax optics. They do not
//! define one universal music AST. Each route names the existing semantic
//! owner that the selected languages genuinely share. The score registry uses
//! [`neume_core::Composition<neume_core::AnnotatedMidiEvent>`] for bounded
//! Neume scores, LilyPond, ABC, MusicXML, Standard MIDI File, canonical Csound
//! scores, and the finite sequential SuperCollider score subset. Tidal Mini,
//! Tidal, and SCL remain absent because their owners are patterns or tuning,
//! not annotated scores.

mod abc_score;
mod engine_score;
mod lilypond_score;
mod neume_score;
mod performance_score;
mod registry_score;
mod schema;
mod score;

pub use abc_score::AbcScoreCodec;
pub use engine_score::{
    CsoundScoreCodec, SuperColliderScoreCodec, csound_score_profile, supercollider_score_profile,
    translate_csound_to_supercollider, translate_supercollider_to_csound,
};
pub use lilypond_score::LilypondScoreCodec;
pub use neume_score::{NeumeScoreCodec, neume_score_profile};
pub use performance_score::{
    MusicXmlScoreCodec, ScoreCarrier, ScoreTargetProfile, SmfScoreCodec, musicxml_score_profile,
    smf_score_profile, translate_musicxml_to_smf, translate_smf_to_musicxml,
};
pub use registry_score::{ScoreCodec, score_codec, translate_score};
pub use score::{
    Fidelity, FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument,
    ScoreRouteError, ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPlan,
    TranslationPolicy, TranslationResult, translate_abc_to_lilypond, translate_lilypond_to_abc,
    translate_projection_to_abc,
};
