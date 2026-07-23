//! Form-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;
use crate::core::Order;

/// Discipline of large-scale form.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormDiscipline {
    /// Generic sectional form.
    Sectional,
    /// Sonata form.
    Sonata,
    /// Strophic (verse repetition).
    Strophic,
    /// Through-composed.
    ThroughComposed,
    /// Processual / minimalist gradual evolution.
    Processual,
    /// Indeterminate / open form.
    Indeterminate,
    /// Cyclic exposition (Hindustani, jazz heads).
    CyclicExposition,
    /// Colotomic (gamelan, gong cycles).
    Colotomic,
    /// Schenkerian prolongational tree.
    ProlongationalTree,
    /// Spectral arc (single trajectory).
    SpectralArc,
    /// Generative grammar derivation.
    GenerativeGrammar,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a form theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FormFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Ordering of sections.
    pub order: Order,
    /// Discipline.
    pub discipline: FormDiscipline,
    /// Catalog of section / stage / node kinds.
    pub section_kinds: Vec<String>,
    /// Whether sections nest into sub-sections.
    pub is_hierarchical: bool,
    /// Section ordering is fixed at the schema level.
    pub is_deterministic: bool,
    /// Whether sections recur (verse / chorus / refrain / sam).
    pub has_repetition: bool,
    /// Material evolves continuously rather than alternating.
    pub has_processual_evolution: bool,
    /// Whether the form has an explicit climax.
    pub has_explicit_climax: bool,
    /// Whether the form has an explicit introduction.
    pub has_explicit_introduction: bool,
    /// Whether the form has an explicit coda.
    pub has_explicit_coda: bool,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

impl FormFeatures {
    /// Construct form features with the default
    /// `is_deterministic = true`.
    pub fn new() -> Self {
        Self {
            is_deterministic: true,
            ..Self::default()
        }
    }

    /// Whether the section sequence is a generative-grammar derivation.
    #[must_use]
    pub const fn has_generative_grammar(&self) -> bool {
        matches!(self.discipline, FormDiscipline::GenerativeGrammar)
    }

    /// Whether section ordering is determined at performance time.
    #[must_use]
    pub const fn is_open_form(&self) -> bool {
        matches!(self.discipline, FormDiscipline::Indeterminate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_deterministic_true() {
        assert!(FormFeatures::new().is_deterministic);
    }
}
