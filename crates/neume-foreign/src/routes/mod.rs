//! Capability-indexed semantic translation routes.
//!
//! These routes sit above Panproto's concrete-syntax optics. They do not
//! define one universal music AST. Each route names the existing semantic
//! owner that two languages genuinely share. Phase one provides the score
//! route between LilyPond and ABC over
//! [`neume_core::Composition<neume_core::AnnotatedMidiEvent>`].

mod abc_score;
mod lilypond_score;
mod schema;
mod score;

pub use abc_score::AbcScoreCodec;
pub use lilypond_score::LilypondScoreCodec;
pub use score::{
    Fidelity, FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument,
    ScoreRouteError, ScoreSemanticLens, ScoreTarget, TranslationPlan, TranslationPolicy,
    TranslationResult, translate_abc_to_lilypond, translate_lilypond_to_abc,
    translate_projection_to_abc,
};
