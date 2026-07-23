//! Motif-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;
use crate::core::Algebra;

/// What a motif is made of.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentDomain {
    /// Discrete pitches.
    DiscretePitched,
    /// Discrete rhythm only (no pitch content).
    DiscreteRhythmOnly,
    /// Continuous gestural curves.
    GestureContinuous,
    /// Schaefferian sound objects.
    SoundObject,
    /// Modal / raga / scale-bound phrase.
    ModalPhrase,
    /// Fixed formula (cell, lick, alankara token).
    Formula,
    /// Derivation in a generative grammar.
    GenerativeGrammar,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a motif theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MotifFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// What the motif is made of.
    pub content_domain: ContentDomain,
    /// Algebraic structure of the admitted transformations.
    pub transformation_algebra: Algebra,
    /// Named operations the theory admits.
    pub transformation_group: Vec<String>,
    /// Whether the motif carries pitch content.
    pub has_pitch_content: bool,
    /// Whether the motif carries rhythmic content.
    pub has_rhythmic_content: bool,
    /// Whether the motif carries continuous gesture.
    pub has_continuous_gesture: bool,
    /// Whether variations stay within a mode / raga / scale.
    pub is_modal_constrained: bool,
    /// Whether the motif theory carries an explicit ornamentation
    /// vocabulary (alankara, cengkok, mordent, ...).
    pub has_ornamentation_algebra: bool,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl MotifFeatures {
    /// Construct features with the default
    /// `has_rhythmic_content = true`.
    pub fn new() -> Self {
        Self {
            has_rhythmic_content: true,
            ..Self::default()
        }
    }

    /// Whether motifs are derivations of a generative grammar.
    #[must_use]
    pub const fn is_grammatical(&self) -> bool {
        matches!(self.content_domain, ContentDomain::GenerativeGrammar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_rhythmic_content_true() {
        let m = MotifFeatures::new();
        assert!(m.has_rhythmic_content);
        assert!(!m.has_pitch_content);
    }
}
