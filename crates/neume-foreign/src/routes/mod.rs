//! Capability-indexed semantic translation routes.
//!
//! These routes sit above Panproto's concrete-syntax optics. They do not
//! define one universal music AST. Each route names the existing semantic
//! owner that the selected languages genuinely share. Separate routes own
//! finite scores, cyclic patterns, structural transforms, tuning, typed bus
//! routing, parameter automation, and spelling-aware tonal harmony. The score
//! registry uses
//! [`neume_core::Composition<neume_core::AnnotatedMidiEvent>`] for bounded
//! Neume scores, LilyPond, ABC, MusicXML, Standard MIDI File, canonical Csound
//! scores, and the finite sequential SuperCollider score subset. Languages
//! participate only in routes their native syntax can project and construct.

mod abc_score;
mod automation;
mod document;
mod engine_score;
mod harmony;
mod lilypond_score;
mod neume_score;
mod pattern;
mod performance_score;
mod registry_score;
mod routing;
mod schema;
mod score;
mod transform;
mod tuning;

pub use abc_score::AbcScoreCodec;
pub use automation::{
    AutomationAddress, AutomationCodec, AutomationComplement, AutomationDocument, AutomationFocus,
    AutomationOwner, AutomationSemanticLens, AutomationTarget, NeumeAutomationCodec,
    TidalAutomationCodec, automation_codec, translate_automation,
};
pub use document::{
    ForeignDocument, RouteCapability, RouteDescriptor, RoutedDocument, available_document_routes,
    available_document_targets, translate_document, translate_routed_document,
    translate_with_capability,
};
pub use engine_score::{
    CsoundScoreCodec, SuperColliderScoreCodec, csound_score_profile, supercollider_score_profile,
    translate_csound_to_supercollider, translate_supercollider_to_csound,
};
pub use harmony::{
    HarmonyCodec, HarmonyComplement, HarmonyDocument, HarmonyFocus, HarmonySemanticLens,
    HarmonyTarget, MusicXmlHarmonyCodec, MusicXmlHarmonySkeleton, MusicXmlHarmonySlot,
    NeumeHarmonyCodec, NeumeHarmonyItem, harmony_codec, translate_harmony,
};
pub use lilypond_score::LilypondScoreCodec;
pub use neume_score::{NeumeScoreCodec, neume_score_profile};
pub use pattern::{
    NeumePatternCodec, PatternCodec, PatternComplement, PatternDocument, PatternFocus,
    PatternSemanticLens, PatternTarget, SuperColliderPatternCodec, TidalMiniPatternCodec,
    TidalPatternCodec, pattern_codec, translate_pattern,
};
pub use performance_score::{
    MusicXmlScoreCodec, ScoreCarrier, ScoreTargetProfile, SmfScoreCodec, musicxml_score_profile,
    smf_score_profile, translate_musicxml_to_smf, translate_smf_to_musicxml,
};
pub use registry_score::{ScoreCodec, score_codec, translate_score};
pub use routing::{
    NeumeRoutingCodec, NeumeRoutingItem, RoutingCodec, RoutingComplement, RoutingDocument,
    RoutingFocus, RoutingSemanticLens, RoutingTarget, TidalRoutingCodec, routing_codec,
    translate_routing,
};
pub use score::{
    Fidelity, FieldDisposition, FieldReport, Projection, ScoreComplement, ScoreDocument,
    ScoreRouteError, ScoreSemanticLens, ScoreSource, ScoreTarget, TranslationPlan,
    TranslationPolicy, TranslationResult, translate_abc_to_lilypond, translate_lilypond_to_abc,
    translate_projection_to_abc,
};
pub use transform::{
    NeumeTransformCodec, SuperColliderTransformCodec, TidalTransformCodec, TransformCodec,
    TransformComplement, TransformDocument, TransformFocus, TransformSemanticLens, TransformTarget,
    transform_codec, translate_transform,
};
pub use tuning::{
    SclTuningCodec, TuningComplement, TuningDocument, TuningSemanticLens, TuningTarget,
    tuning_codec,
};
