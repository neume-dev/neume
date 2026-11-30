//! Per-language structural bridges from foreign parsed Schemas to neume
//! `Pattern<MidiEvent>`.
//!
//! Each bridge walks the parsed Schema's vertex/edge graph and constructs
//! a `Pattern<MidiEvent>` (the canonical neume runtime carrier). The
//! reverse direction, neume → foreign, uses
//! `panproto_parse::emit_with_protocol` against the parsed Schema (slice
//! 4); slice 3 ships forward-only translations.

pub mod abc;
pub mod csound;
pub mod lilypond;
pub mod lilypond_emit;
mod musicxml_codec;
pub mod musicxml_structural;
mod score_import;
pub mod supercollider;
pub mod tidal;
pub mod tidal_controls;
pub mod tidal_full;
pub mod tidal_mini;
pub mod tidal_mini_full;

pub use abc::abc_to_pattern;
pub use csound::csound_to_instruments;
pub use lilypond::{
    articulation_from_lilypond_mark, lilypond_to_annotated_pattern, lilypond_to_pattern,
};
pub use lilypond_emit::{annotated_pattern_to_lilypond, pattern_to_lilypond};
pub use musicxml_codec::{emit_structural_musicxml, parse_structural_musicxml};
pub use musicxml_structural::{
    MusicXmlImplementationLoss, MusicXmlNotationLimit, MusicXmlRoundTripAudit, NotationHarmony,
    NotationVoice, StructuralMusicXmlComplement, StructuralMusicXmlDocument,
    StructuralMusicXmlError, StructuralMusicXmlImport, StructuralMusicXmlOptic,
    StructuralMusicXmlProjection,
};
pub use score_import::{ImportedScore, ImportedVoice, musicxml_to_pattern, smf_to_patterns};
pub use supercollider::supercollider_to_synthdefs;
pub use tidal::tidal_to_patterns;
pub use tidal_controls::{
    DspParameterEvent, DspTarget, TidalControl, TidalControlError, TidalControlEvent,
    apply_controls_to_pattern, apply_dsp_events_to_chain, control_dsp_target, control_midi_cc,
    control_to_param_automation, control_to_param_automation_named, dsp_event_to_chain_target,
    parse_control_pattern, value_to_cc_byte,
};
pub use tidal_full::{
    ControlMerge, PatternTransform, TidalConnection, TidalFullError, connection_to_tidal_source,
    connections_to_tidal_source, extract_connections, tidal_to_connections,
};
pub use tidal_mini::tidal_mini_to_pattern;
pub use tidal_mini_full::{
    EvalContext, MiniNode, TidalMiniFullError, bjorklund, schema_to_ast,
    tidal_mini_to_annotated_pattern,
};
