//! Named [`PitchFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    Algebra, AlgebraKind, Cardinality, CardinalityKind, IntervalGroupKind, Parameters,
    PitchFeatures, QuotientKind,
};

fn finite_quotient(n: i64, kind: Option<QuotientKind>) -> Cardinality {
    Cardinality {
        kind: CardinalityKind::Finite,
        n: Some(n),
        quotient_kind: kind,
    }
}

fn finite(n: i64) -> Cardinality {
    Cardinality {
        kind: CardinalityKind::Finite,
        n: Some(n),
        ..Cardinality::default()
    }
}

fn group_abelian(generators: &[&str]) -> Algebra {
    Algebra {
        kind: AlgebraKind::Group,
        is_abelian: true,
        is_finitely_generated: true,
        generators: generators.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn group_free() -> Algebra {
    Algebra {
        kind: AlgebraKind::Free,
        is_finitely_generated: true,
        ..Algebra::default()
    }
}

fn n_param(n: i64) -> Parameters {
    let mut p = Parameters::new();
    p.insert("n".into(), serde_json::json!(n));
    p
}

/// All named pitch-axis recipes.
pub static PITCH_RECIPES: LazyLock<HashMap<&'static str, PitchFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();

    m.insert(
        "free",
        PitchFeatures {
            name: "free".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Free,
                ..Cardinality::default()
            },
            interval_group: group_free(),
            has_pitch_content: true,
            notes: "Pitches are opaque labels; no commitment.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "12tet",
        PitchFeatures {
            name: "12tet".into(),
            cardinality: finite_quotient(12, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            cents_per_step: Some(100.0),
            pc_modulus: Some(12),
            notes: "Standard Western 12-TET. MIDI domain.".into(),
            ..PitchFeatures::new()
        },
    );

    for (name, n) in [("19edo", 19), ("24edo", 24), ("31edo", 31), ("53edo", 53)] {
        m.insert(
            name,
            PitchFeatures {
                name: name.into(),
                cardinality: finite_quotient(n, Some(QuotientKind::Torus)),
                interval_group: group_abelian(&[]),
                octave_equivalence: true,
                cents_per_step: Some(if n == 24 { 50.0 } else { 1200.0 / n as f64 }),
                pc_modulus: Some(n as i32),
                is_microtonal: true,
                parameters: n_param(n),
                ..PitchFeatures::new()
            },
        );
    }

    m.insert(
        "just",
        PitchFeatures {
            name: "just".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Countable,
                ..Cardinality::default()
            },
            interval_group: group_abelian(&[]),
            is_just: true,
            notes: "Rational frequency ratios; Partch / Harrison / Tenney.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "pythagorean",
        PitchFeatures {
            name: "pythagorean".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Countable,
                ..Cardinality::default()
            },
            interval_group: group_abelian(&["P5"]),
            is_just: true,
            notes: "Pure-fifth chain.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "sruti_22",
        PitchFeatures {
            name: "sruti_22".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Finite,
                n: Some(22),
                quotient_kind: Some(QuotientKind::Free),
            },
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            cents_per_step: None,
            pc_modulus: Some(22),
            is_microtonal: true,
            notes: "Hindustani / Carnatic unequal 22-śruti tuning; realized by the \
                    sruti_22 TuningTable."
                .into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "slendro",
        PitchFeatures {
            name: "slendro".into(),
            cardinality: finite(5),
            interval_group: group_abelian(&[]),
            cents_per_step: Some(240.0),
            is_microtonal: true,
            notes: "Gamelan slendro; tuning instrument-by-instrument.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "pelog",
        PitchFeatures {
            name: "pelog".into(),
            cardinality: finite(7),
            interval_group: group_free(),
            is_microtonal: true,
            notes: "Gamelan pelog; three 5-tone patet cycles.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "spectral",
        PitchFeatures {
            name: "spectral".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            interval_group: group_abelian(&[]),
            is_spectral: true,
            notes: "Pitches indexed by harmonic-series partials.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "stochastic",
        PitchFeatures {
            name: "stochastic".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            interval_group: group_free(),
            notes: "Xenakis-style probability-driven pitch sets.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "graphic",
        PitchFeatures {
            name: "graphic".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            interval_group: group_free(),
            notes: "Graphical scores; tuning deferred to performer.".into(),
            ..PitchFeatures::new()
        },
    );

    m.insert(
        "found_object",
        PitchFeatures {
            name: "found_object".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Free,
                ..Cardinality::default()
            },
            interval_group: group_free(),
            has_pitch_content: false,
            notes: "Sound-objects as primary units (Schaeffer).".into(),
            ..PitchFeatures::default()
        },
    );

    // 12-TET modal subsets used widely by Western popular forms.
    m.insert(
        "diatonic_major",
        PitchFeatures {
            name: "diatonic_major".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Diatonic major-mode subset of 12-TET.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "diatonic_minor",
        PitchFeatures {
            name: "diatonic_minor".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Natural / aeolian minor diatonic.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "pentatonic_minor",
        PitchFeatures {
            name: "pentatonic_minor".into(),
            cardinality: finite_quotient(5, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "5-tone minor scale; griot kora, blues, rock.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "blues_scale",
        PitchFeatures {
            name: "blues_scale".into(),
            cardinality: finite_quotient(6, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Blues scale: minor pentatonic plus flat-fifth blue note.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "harmonic_minor",
        PitchFeatures {
            name: "harmonic_minor".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Harmonic minor: raised seventh degree.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "dorian",
        PitchFeatures {
            name: "dorian".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Dorian mode (Miles modal jazz; UK folk).".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "phrygian",
        PitchFeatures {
            name: "phrygian".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Phrygian mode (flamenco, metal).".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "phrygian_dominant",
        PitchFeatures {
            name: "phrygian_dominant".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Phrygian dominant / Ahava Rabbah: klezmer freygish.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "twelve_tone_row",
        PitchFeatures {
            name: "twelve_tone_row".into(),
            cardinality: finite_quotient(12, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&["T1"]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Schoenberg / Webern dodecaphonic row class; pc-set \
                    operations T_n / I_n act on rows."
                .into(),
            ..PitchFeatures::new()
        },
    );

    // 24-EDO maqam / makam quartertone family. Pitches share the
    // 24-EDO grid; maqam vs. makam vs. dastgah differ at the motif /
    // form layer (seyir, gusheh), not at the pitch grid.
    m.insert(
        "maqam_24edo",
        PitchFeatures {
            name: "maqam_24edo".into(),
            cardinality: finite_quotient(24, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            cents_per_step: Some(50.0),
            pc_modulus: Some(24),
            is_microtonal: true,
            notes: "Arabic maqam jins-scale subset over 24-EDO grid.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "makam_53edo",
        PitchFeatures {
            name: "makam_53edo".into(),
            cardinality: finite_quotient(53, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            cents_per_step: Some(1200.0 / 53.0),
            pc_modulus: Some(53),
            is_microtonal: true,
            notes: "Turkish makam: 53-EDO Holdrian comma grid (Arel-Ezgi-Uzdilek).".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "dastgah_microtonal",
        PitchFeatures {
            name: "dastgah_microtonal".into(),
            cardinality: finite_quotient(24, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            cents_per_step: Some(50.0),
            pc_modulus: Some(24),
            is_microtonal: true,
            notes: "Persian dastgah: koron / sori quartertones on a 24-EDO \
                    approximation of the seven-dastgah system."
                .into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "gagaku_modes",
        PitchFeatures {
            name: "gagaku_modes".into(),
            cardinality: finite_quotient(7, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Japanese gagaku ryo / ritsu modes (court music).".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "korean_jeongak",
        PitchFeatures {
            name: "korean_jeongak".into(),
            cardinality: finite_quotient(5, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Korean jeongak / gugak pentatonic with ornamental \
                    nonghyeon vibrato."
                .into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "chinese_gongdiao",
        PitchFeatures {
            name: "chinese_gongdiao".into(),
            cardinality: finite_quotient(5, Some(QuotientKind::Torus)),
            interval_group: group_abelian(&[]),
            octave_equivalence: true,
            pc_modulus: Some(12),
            notes: "Chinese gong-shang-jue-zhi-yu pentatonic scale system.".into(),
            ..PitchFeatures::new()
        },
    );
    m.insert(
        "khoomei_overtone",
        PitchFeatures {
            name: "khoomei_overtone".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            interval_group: group_abelian(&[]),
            is_spectral: true,
            notes: "Mongolian / Tuvan khoomei: overtone-singing partial-emphasis pitch domain."
                .into(),
            ..PitchFeatures::new()
        },
    );

    m
});

/// Look up a pitch recipe by name.
pub fn pitch_recipe(name: &str) -> Option<&'static PitchFeatures> {
    PITCH_RECIPES.get(name)
}

/// Marker silencing the unused-import warning when `IntervalGroupKind`
/// is reachable only through public re-exports of the underlying
/// crate.
#[allow(dead_code)]
const _IGK: Option<IntervalGroupKind> = None;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_recipes_registered_count() {
        // 15 original + 16 new modal / world / row entries.
        assert_eq!(PITCH_RECIPES.len(), 31);
    }

    #[test]
    fn blues_scale_carries_six_pitches() {
        let p = pitch_recipe("blues_scale").unwrap();
        assert_eq!(p.cardinality.n, Some(6));
    }

    #[test]
    fn makam_53edo_uses_holdrian_step() {
        let p = pitch_recipe("makam_53edo").unwrap();
        assert_eq!(p.pc_modulus, Some(53));
        assert!(p.is_microtonal);
    }

    #[test]
    fn twelve_tet_has_correct_modulus_and_cents() {
        let p = pitch_recipe("12tet").unwrap();
        assert_eq!(p.pc_modulus, Some(12));
        assert_eq!(p.cents_per_step, Some(100.0));
        assert!(p.octave_equivalence);
    }

    #[test]
    fn twenty_four_edo_uses_50_cents_per_step() {
        let p = pitch_recipe("24edo").unwrap();
        assert_eq!(p.cents_per_step, Some(50.0));
    }

    #[test]
    fn sruti_22_does_not_claim_equal_steps() {
        let p = pitch_recipe("sruti_22").unwrap();
        assert_eq!(p.cents_per_step, None);
        assert!(p.notes.contains("unequal"));
    }

    #[test]
    fn pythagorean_has_p5_generator() {
        let p = pitch_recipe("pythagorean").unwrap();
        assert_eq!(p.interval_group.generators, vec!["P5".to_string()]);
        assert!(p.is_just);
    }

    #[test]
    fn found_object_drops_pitch_content() {
        let p = pitch_recipe("found_object").unwrap();
        assert!(!p.has_pitch_content);
    }
}
