//! Named [`MotifFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{Algebra, AlgebraKind, ContentDomain, MotifFeatures, Parameters};

fn algebra(kind: AlgebraKind, is_abelian: bool, generators: &[&str]) -> Algebra {
    Algebra {
        kind,
        is_abelian,
        is_finitely_generated: true,
        generators: generators.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn ops(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// All named motif recipes.
pub static MOTIF_RECIPES: LazyLock<HashMap<&'static str, MotifFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();

    m.insert(
        "western_pitched",
        MotifFeatures {
            name: "western_pitched".into(),
            content_domain: ContentDomain::DiscretePitched,
            transformation_algebra: algebra(AlgebraKind::Group, false, &[]),
            transformation_group: ops(&[
                "transposition",
                "inversion",
                "tonal_inversion",
                "retrograde",
                "augmentation",
                "diminution",
                "fragmentation",
                "sequence",
                "rhythmic_displacement",
                "registral_shift",
                "contrary_motion",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            notes: "Schoenberg / Forte / Lewin transformation algebra; \
                wraps neume._rt.var_* operations 1-to-1."
                .into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "atonal_set_class",
        MotifFeatures {
            name: "atonal_set_class".into(),
            content_domain: ContentDomain::DiscretePitched,
            transformation_algebra: algebra(AlgebraKind::Group, false, &["T", "I", "M5"]),
            transformation_group: ops(&[
                "transposition",
                "inversion",
                "complementation",
                "z_partner",
                "retrograde",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: false,
            parameters: {
                let mut p = Parameters::new();
                p.insert("modulus".into(), serde_json::json!(12));
                p
            },
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "rhythm_template",
        MotifFeatures {
            name: "rhythm_template".into(),
            content_domain: ContentDomain::DiscreteRhythmOnly,
            transformation_algebra: algebra(AlgebraKind::Group, true, &[]),
            transformation_group: ops(&[
                "rotation",
                "augmentation",
                "diminution",
                "displacement",
                "concatenation",
            ]),
            has_pitch_content: false,
            has_rhythmic_content: true,
            notes: "Western drum / Carnatic solkattu / gamelan kotekan.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "carnatic_sangati",
        MotifFeatures {
            name: "carnatic_sangati".into(),
            content_domain: ContentDomain::ModalPhrase,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "raga_substitution",
                "swara_kalpana_variation",
                "tala_displacement",
                "augmentation",
                "diminution",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            is_modal_constrained: true,
            has_ornamentation_algebra: true,
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "hindustani_tan",
        MotifFeatures {
            name: "hindustani_tan".into(),
            content_domain: ContentDomain::ModalPhrase,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "alankara",
                "rotation",
                "augmentation",
                "displacement",
                "tan_substitution",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            is_modal_constrained: true,
            has_ornamentation_algebra: true,
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "spectral_figure",
        MotifFeatures {
            name: "spectral_figure".into(),
            content_domain: ContentDomain::GestureContinuous,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "spectral_glide",
                "fundamental_shift",
                "partial_emphasis",
                "morph_to",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: false,
            has_continuous_gesture: true,
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "sound_object",
        MotifFeatures {
            name: "sound_object".into(),
            content_domain: ContentDomain::SoundObject,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "typology_shift",
                "mass_transform",
                "grain_redistribution",
                "envelope_morph",
            ]),
            has_pitch_content: false,
            has_rhythmic_content: false,
            has_continuous_gesture: true,
            notes: "Schaefferian objet sonore; Smalley spectromorphology.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "graphic_gesture",
        MotifFeatures {
            name: "graphic_gesture".into(),
            content_domain: ContentDomain::GestureContinuous,
            transformation_algebra: algebra(AlgebraKind::Group, false, &[]),
            transformation_group: ops(&[
                "translate",
                "scale",
                "rotate",
                "shear",
                "graphical_substitution",
            ]),
            has_pitch_content: false,
            has_rhythmic_content: false,
            has_continuous_gesture: true,
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "formula",
        MotifFeatures {
            name: "formula".into(),
            content_domain: ContentDomain::Formula,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&["slot_fill", "concatenation", "substitution"]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            notes: "Formulaic / oral-tradition motif (Parry-Lord).".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "riff_phrase",
        MotifFeatures {
            name: "riff_phrase".into(),
            content_domain: ContentDomain::DiscretePitched,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "transposition",
                "rhythmic_displacement",
                "fragmentation",
                "ornamentation",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            notes: "Riff-based motif: rock / blues / metal repeating cell.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "breakbeat_chop",
        MotifFeatures {
            name: "breakbeat_chop".into(),
            content_domain: ContentDomain::DiscreteRhythmOnly,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "chop",
                "rearrange",
                "stutter",
                "reverse",
                "time_stretch",
            ]),
            has_pitch_content: false,
            has_rhythmic_content: true,
            notes: "Breakbeat chopping (Amen, Funky Drummer, Think); jungle / dnb / IDM idiom.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "vocal_chop",
        MotifFeatures {
            name: "vocal_chop".into(),
            content_domain: ContentDomain::SoundObject,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "chop",
                "pitch_shift",
                "time_stretch",
                "reverse",
                "loop_resequence",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            has_continuous_gesture: true,
            notes: "Vocal-sample chop motif: garage / future bass / vaporwave.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "solkattu_phrase",
        MotifFeatures {
            name: "solkattu_phrase".into(),
            content_domain: ContentDomain::Formula,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "tihai_threefold",
                "yati_shape",
                "augmentation",
                "diminution",
                "displacement",
            ]),
            has_pitch_content: false,
            has_rhythmic_content: true,
            notes: "Carnatic solkattu syllabic rhythm phrase (ta-ka-di-mi).".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "maqam_seyir",
        MotifFeatures {
            name: "maqam_seyir".into(),
            content_domain: ContentDomain::ModalPhrase,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&[
                "modulate_to_jins",
                "qafla",
                "ornament",
                "rest",
            ]),
            has_pitch_content: true,
            has_rhythmic_content: false,
            is_modal_constrained: true,
            has_ornamentation_algebra: true,
            notes: "Arabic seyir: melodic-progression contour over jins units.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "bell_timeline",
        MotifFeatures {
            name: "bell_timeline".into(),
            content_domain: ContentDomain::DiscreteRhythmOnly,
            transformation_algebra: algebra(AlgebraKind::Group, true, &[]),
            transformation_group: ops(&["rotation", "augmentation", "diminution"]),
            has_pitch_content: false,
            has_rhythmic_content: true,
            notes: "West African / Cuban bell timeline; non-isochronous orientation.".into(),
            ..MotifFeatures::default()
        },
    );

    m.insert(
        "grammar_nonterminal",
        MotifFeatures {
            name: "grammar_nonterminal".into(),
            content_domain: ContentDomain::GenerativeGrammar,
            transformation_algebra: algebra(AlgebraKind::Monoid, false, &[]),
            transformation_group: ops(&["derive", "rewrite", "expand"]),
            has_pitch_content: true,
            has_rhythmic_content: true,
            is_grammatical: true,
            notes: "Generative-grammar non-terminal (Steedman, Conklin).".into(),
            ..MotifFeatures::default()
        },
    );

    m
});

/// Look up a motif recipe by name.
pub fn motif_recipe(name: &str) -> Option<&'static MotifFeatures> {
    MOTIF_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motif_recipes_registered_count() {
        // 10 original + 6 added (riff, breakbeat chop, vocal chop,
        // solkattu phrase, maqam seyir, bell timeline).
        assert_eq!(MOTIF_RECIPES.len(), 16);
    }

    #[test]
    fn breakbeat_chop_is_rhythm_only_with_chop_op() {
        let m = motif_recipe("breakbeat_chop").unwrap();
        assert!(!m.has_pitch_content);
        assert!(m.transformation_group.iter().any(|s| s == "chop"));
    }

    #[test]
    fn atonal_set_class_has_named_generators_and_modulus_12() {
        let m = motif_recipe("atonal_set_class").unwrap();
        assert_eq!(
            m.transformation_algebra.generators,
            vec!["T".to_string(), "I".to_string(), "M5".to_string()]
        );
        assert_eq!(
            m.parameters
                .get("modulus")
                .and_then(serde_json::Value::as_i64),
            Some(12)
        );
    }

    #[test]
    fn carnatic_sangati_is_modal_with_ornamentation_algebra() {
        let m = motif_recipe("carnatic_sangati").unwrap();
        assert!(m.is_modal_constrained);
        assert!(m.has_ornamentation_algebra);
    }
}
