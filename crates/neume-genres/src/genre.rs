//! [`Genre`] data type and the named-genre registry.
//!
//! A `Genre` is a *point in joint axis-feature-space*: it picks (or
//! leaves unconstrained) a feature bundle for each of the nine
//! orthogonal axes plus optional parameter bindings, idiom
//! preferences, and a list of parent genres it refines.
//!
//! This crate ships only the data carrier and the registry of named
//! genre inhabitations. The colimit-based `compose_genres` operator
//! (panproto pushout over a shared sub-genre) lives on top of the
//! panproto Theory layer and is a separate piece of work.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    ControlFeatures, FormFeatures, GrooveFeatures, InteractionFeatures, MotifFeatures, Parameters,
    PitchFeatures, RhythmFeatures, SpaceFeatures, TimbreFeatures,
};
use serde::{Deserialize, Serialize};

use crate::control_recipes::control_recipe;
use crate::form_recipes::form_recipe;
use crate::groove_recipes::groove_recipe;
use crate::interaction_recipes::interaction_recipe;
use crate::motif_recipes::motif_recipe;
use crate::pitch_recipes::pitch_recipe;
use crate::rhythm_recipes::rhythm_recipe;
use crate::timbre_recipes::timbre_recipe;

/// A point in joint axis-feature-space.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Genre {
    /// Unique genre identifier.
    pub name: String,
    /// Free-form scholarly notes.
    pub description: String,

    /// Pitch-axis feature bundle (`None` leaves the axis unconstrained).
    pub pitch: Option<PitchFeatures>,
    /// Rhythm-axis feature bundle.
    pub rhythm: Option<RhythmFeatures>,
    /// Form-axis feature bundle.
    pub form: Option<FormFeatures>,
    /// Motif-axis feature bundle.
    pub motif: Option<MotifFeatures>,
    /// Interaction-axis feature bundle.
    pub interaction: Option<InteractionFeatures>,
    /// Timbre-axis feature bundle.
    pub timbre: Option<TimbreFeatures>,
    /// Space-axis feature bundle.
    pub space: Option<SpaceFeatures>,
    /// Control-axis feature bundle.
    pub control: Option<ControlFeatures>,
    /// Groove-axis feature bundle.
    pub groove: Option<GrooveFeatures>,

    /// Concrete values at sites the features leave free; keyed by
    /// `"<axis>.<param>"` (e.g. `"rhythm.sam"`,
    /// `"pitch.fundamental_hz"`).
    pub parameter_bindings: Parameters,

    /// Names of idiom patterns the genre reaches for (advisory).
    pub pattern_preferences: Vec<String>,
    /// Names of interaction recipes (kotekan, dub-skank, ...) the
    /// genre invokes (advisory).
    pub interaction_recipes: Vec<String>,
    /// `role -> (generator_name, ...)`: preferred voice-shape
    /// generators per role.
    pub generator_preferences: HashMap<String, Vec<String>>,

    /// Names of genres this one refines; the colimit operator walks
    /// the transitive closure.
    pub refines: Vec<String>,
    /// Bibliographic / scholarly references.
    pub references: Vec<String>,
}

impl Genre {
    /// Construct a minimally-populated genre with just a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// True iff every axis is unconstrained.
    pub fn is_pure_meta(&self) -> bool {
        self.pitch.is_none()
            && self.rhythm.is_none()
            && self.form.is_none()
            && self.motif.is_none()
            && self.interaction.is_none()
            && self.timbre.is_none()
            && self.space.is_none()
            && self.control.is_none()
            && self.groove.is_none()
    }
}

/// Default starting genre identifier for new projects.
pub const DEFAULT_GENRE: &str = "western_12tet";

fn axis<F, T>(name: &str, lookup: F) -> Option<T>
where
    F: Fn(&str) -> Option<&'static T>,
    T: Clone + 'static,
{
    lookup(name).cloned()
}

fn build_named_genres() -> HashMap<&'static str, Genre> {
    let mut m: HashMap<&'static str, Genre> = HashMap::new();

    m.insert(
        "western_12tet",
        Genre {
            name: "western_12tet".into(),
            description: "Standard Western 12-TET, sectional pop form, \
                          western pitched motif, 4/4 metric rhythm."
                .into(),
            pitch: axis("12tet", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "western_24edo",
        Genre {
            name: "western_24edo".into(),
            description: "Quarter-tone microtonal Western (Maqam-friendly).".into(),
            pitch: axis("24edo", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "western_just",
        Genre {
            name: "western_just".into(),
            description: "Just intonation Western (Partch / Tenney lineage).".into(),
            pitch: axis("just", pitch_recipe),
            rhythm: axis("western_44", rhythm_recipe),
            form: axis("sectional_pop", form_recipe),
            motif: axis("western_pitched", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "carnatic",
        Genre {
            name: "carnatic".into(),
            description: "Carnatic: 22-śruti pitch, adi tāla rhythm, \
                          Carnatic raga form, sangati motif."
                .into(),
            pitch: axis("sruti_22", pitch_recipe),
            rhythm: axis("carnatic_adi", rhythm_recipe),
            form: axis("raga_carnatic", form_recipe),
            motif: axis("carnatic_sangati", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "hindustani",
        Genre {
            name: "hindustani".into(),
            description: "Hindustani: 22-śruti pitch, teental rhythm, \
                          Hindustani raga form, tan motif."
                .into(),
            pitch: axis("sruti_22", pitch_recipe),
            rhythm: axis("hindustani_teental", rhythm_recipe),
            form: axis("raga_hindustani", form_recipe),
            motif: axis("hindustani_tan", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "balinese_kebyar",
        Genre {
            name: "balinese_kebyar".into(),
            description: "Balinese kebyar: pelog pitch, kotekan rhythm, \
                          kebyar form, rhythm-template motif."
                .into(),
            pitch: axis("pelog", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("balinese_kebyar", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("kotekan_polos_sangsih", interaction_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "javanese_gendhing",
        Genre {
            name: "javanese_gendhing".into(),
            description: "Javanese gendhing: slendro pitch, kotekan rhythm, \
                          gendhing form, rhythm-template motif."
                .into(),
            pitch: axis("slendro", pitch_recipe),
            rhythm: axis("kotekan_polos_sangsih", rhythm_recipe),
            form: axis("gendhing", form_recipe),
            motif: axis("rhythm_template", motif_recipe),
            interaction: axis("kotekan_polos_sangsih", interaction_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "spectral",
        Genre {
            name: "spectral".into(),
            description: "Spectral: harmonic-series pitch, free rhythm, \
                          spectral-arc form, spectral-figure motif."
                .into(),
            pitch: axis("spectral", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("spectral_arc", form_recipe),
            motif: axis("spectral_figure", motif_recipe),
            timbre: axis("spectral_template", timbre_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "stochastic_xenakis",
        Genre {
            name: "stochastic_xenakis".into(),
            description: "Xenakis: stochastic pitch, polymetric rhythm, \
                          process-grammar form, grammar-nonterminal motif."
                .into(),
            pitch: axis("stochastic", pitch_recipe),
            rhythm: axis("polymetric_4v3", rhythm_recipe),
            form: axis("process_grammar", form_recipe),
            motif: axis("grammar_nonterminal", motif_recipe),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "concrete_schaeffer",
        Genre {
            name: "concrete_schaeffer".into(),
            description: "Musique concrète: found-object pitch, free rhythm, \
                          indeterminate form, sound-object motif."
                .into(),
            pitch: axis("found_object", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("indeterminate_mobile", form_recipe),
            motif: axis("sound_object", motif_recipe),
            timbre: axis("granular_cloud", timbre_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "graphic_indeterminate",
        Genre {
            name: "graphic_indeterminate".into(),
            description: "Graphic notation indeterminate (Cardew, Brown, Wolff): \
                          graphic pitch, free rhythm, indeterminate form, \
                          graphic-gesture motif."
                .into(),
            pitch: axis("graphic", pitch_recipe),
            rhythm: axis("free", rhythm_recipe),
            form: axis("indeterminate_mobile", form_recipe),
            motif: axis("graphic_gesture", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "free_atonal",
        Genre {
            name: "free_atonal".into(),
            description: "Free atonal pc-set work (Forte / Lewin): free pitch, \
                          polymetric rhythm, through-composed form, atonal \
                          set-class motif."
                .into(),
            pitch: axis("free", pitch_recipe),
            rhythm: axis("polymetric_3v2", rhythm_recipe),
            form: axis("through_composed", form_recipe),
            motif: axis("atonal_set_class", motif_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "ambient",
        Genre {
            name: "ambient".into(),
            description: "Ambient: drone-supported sustained textures with \
                          gradual sectional development. Tradition-agnostic."
                .into(),
            form: axis("sectional_ambient", form_recipe),
            interaction: axis("sustained_under_pulse", interaction_recipe),
            groove: axis("free_rubato", groove_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "drone",
        Genre {
            name: "drone".into(),
            description: "Drone: extended sustained pitches as structural ground \
                          (Young, Radigue, Palestine)."
                .into(),
            interaction: axis("sustained_under_pulse", interaction_recipe),
            timbre: axis("granular_cloud", timbre_recipe),
            control: axis("lfo_sine", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "techno",
        Genre {
            name: "techno".into(),
            description: "Techno: 4-on-the-floor metric privilege, kick-bass \
                          interlock, rhythmic minimalism."
                .into(),
            rhythm: axis("western_44", rhythm_recipe),
            interaction: axis("pocket_layer", interaction_recipe),
            groove: axis("strict_grid", groove_recipe),
            interaction_recipes: vec!["kick_bass_pocket".into()],
            ..Genre::default()
        },
    );

    m.insert(
        "ambient_techno",
        Genre {
            name: "ambient_techno".into(),
            description: "Ambient + techno: sustained textures over a pulse with \
                          kick-bass interlock."
                .into(),
            refines: vec!["ambient".into(), "techno".into()],
            ..Genre::default()
        },
    );

    m.insert(
        "minimalism_processual",
        Genre {
            name: "minimalism_processual".into(),
            description: "Process-music minimalism (Reich, Glass): audible \
                          gradual processes drive form."
                .into(),
            interaction: axis("hocket", interaction_recipe),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "generative",
        Genre {
            name: "generative".into(),
            description: "Generative composition: rules / chance / modular \
                          processes drive content."
                .into(),
            control: axis("brownian", control_recipe),
            ..Genre::default()
        },
    );

    m.insert(
        "voice_leading_focus",
        Genre {
            name: "voice_leading_focus".into(),
            description: "Tymoczko-style voice-leading: minimal-distance \
                          chord-to-chord motion in the orbifold S^n/S_n."
                .into(),
            interaction: axis("voice_leading", interaction_recipe),
            ..Genre::default()
        },
    );

    let mut coleman_axis_bindings = Parameters::new();
    coleman_axis_bindings.insert(
        "project.coleman_axis_enabled".into(),
        serde_json::Value::Bool(true),
    );
    m.insert(
        "coleman_axis",
        Genre {
            name: "coleman_axis".into(),
            description: "Coleman tonal-axis traversal across tracks: spiral of \
                          tonal centers as a project-wide arc."
                .into(),
            parameter_bindings: coleman_axis_bindings,
            ..Genre::default()
        },
    );

    m
}

/// Registry of every named genre.
pub static GENRES: LazyLock<HashMap<&'static str, Genre>> = LazyLock::new(build_named_genres);

/// Look up a genre by name.
pub fn genre(name: &str) -> Option<&'static Genre> {
    GENRES.get(name)
}

/// List every registered genre name in lexical order.
pub fn list_genres() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = GENRES.keys().copied().collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_named_genres_are_registered() {
        assert_eq!(GENRES.len(), 20);
    }

    #[test]
    fn western_12tet_resolves_to_concrete_axis_features() {
        let g = genre("western_12tet").unwrap();
        assert_eq!(g.pitch.as_ref().unwrap().name, "12tet");
        assert_eq!(g.rhythm.as_ref().unwrap().name, "western_44");
        assert_eq!(g.form.as_ref().unwrap().name, "sectional_pop");
        assert_eq!(g.motif.as_ref().unwrap().name, "western_pitched");
    }

    #[test]
    fn ambient_techno_only_carries_refines() {
        let g = genre("ambient_techno").unwrap();
        assert!(g.is_pure_meta());
        assert_eq!(g.refines, vec!["ambient".to_string(), "techno".to_string()]);
    }

    #[test]
    fn coleman_axis_carries_a_parameter_binding() {
        let g = genre("coleman_axis").unwrap();
        assert_eq!(
            g.parameter_bindings
                .get("project.coleman_axis_enabled")
                .and_then(serde_json::Value::as_bool),
            Some(true)
        );
    }

    #[test]
    fn list_genres_contains_default_and_is_sorted() {
        let names = list_genres();
        assert!(names.contains(&DEFAULT_GENRE));
        assert!(names.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn techno_carries_kick_bass_interaction_recipe_pointer() {
        let g = genre("techno").unwrap();
        assert!(
            g.interaction_recipes
                .iter()
                .any(|s| s == "kick_bass_pocket")
        );
    }
}
