//! Interaction-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;

/// How tightly voices' onsets coincide in time.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coincidence {
    /// All voices fire on the same onsets.
    Full,
    /// Some voices share onsets, others don't.
    Partial,
    /// Loose alignment within a metric window.
    Loose,
    /// Minimal overlap; voices mostly fire alone.
    Minimal,
    /// Voices never coincide (interlocking).
    None,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// How voices align pitchwise.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchAlignment {
    /// Same pitch (unison).
    Unison,
    /// Parallel motion at a fixed interval.
    Parallel,
    /// Contrary motion.
    Contrary,
    /// Oblique (one voice holds, the other moves).
    Oblique,
    /// Similar (same direction, different intervals).
    Similar,
    /// Exact imitation at an offset.
    ExactImitation,
    /// Ornamented variant of the lead voice.
    OrnamentedVariant,
    /// Complementary (filling gaps in the lead).
    Complementary,
    /// Voice-leading minimal-displacement preference.
    MinimalDisplacement,
    /// Interlocking (kotekan polos / sangsih).
    Interlocking,
    /// Drone under a melody.
    DroneUnderMelody,
    /// Low-register separation.
    LowRegisterSeparation,
    /// Voices share register.
    RegisterOverlap,
    /// Complementary accents (one voice on, the other off).
    ComplementaryAccents,
    /// Speech-prosody-driven alignment.
    SpeechProsody,
    /// Fully improvised alignment.
    Improvised,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// How voices' periods relate.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodRelation {
    /// Voices in phase.
    InPhase,
    /// Same period, fixed phase shift.
    PhaseShifted,
    /// Same period, with delay.
    Delayed,
    /// Interlocking voices.
    Interlocking,
    /// Same period but syncopated.
    Syncopated,
    /// Different periods entirely.
    DifferentPeriods,
    /// Variable / time-varying.
    Varied,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Asymmetry between voices' roles.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleAsymmetry {
    /// Equal weight.
    Symmetric,
    /// Lead and follower.
    LeadFollow,
    /// Alternating leadership.
    Alternating,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of an interaction theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InteractionFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// How tightly voices' onsets coincide.
    pub coincidence: Coincidence,
    /// How voices align pitchwise.
    pub pitch_alignment: PitchAlignment,
    /// How voices' periods relate.
    pub period_relation: PeriodRelation,
    /// Asymmetry between voices' roles.
    pub role_asymmetry: RoleAsymmetry,
    /// Antiphonal / call-and-response.
    pub is_call_response: bool,
    /// Onsets never coincide; voices share a composite line.
    pub is_interlocked: bool,
    /// Same content, offset.
    pub is_imitative: bool,
    /// Tymoczko-style minimal-motion preference between voices.
    pub has_voice_leading_constraints: bool,
    /// Voices live in distinct pitch registers.
    pub has_register_separation: bool,
    /// Delay in beats between lead and follower.
    pub delay_beats: Option<f64>,
    /// Interval (in semitones) between voices.
    pub interval_semitones: Option<i32>,
    /// Inversion axis (in semitones) for mirror imitation.
    pub inversion_axis: Option<i32>,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coincidence_round_trips_through_serde() {
        let c = Coincidence::Loose;
        let s = serde_json::to_string(&c).unwrap();
        assert_eq!(s, "\"loose\"");
        let back: Coincidence = serde_json::from_str(&s).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn role_asymmetry_default_is_free() {
        assert_eq!(RoleAsymmetry::default(), RoleAsymmetry::Free);
    }

    #[test]
    fn pitch_alignment_complementary_accents_serialises_correctly() {
        assert_eq!(
            serde_json::to_string(&PitchAlignment::ComplementaryAccents).unwrap(),
            "\"complementary_accents\""
        );
    }
}
