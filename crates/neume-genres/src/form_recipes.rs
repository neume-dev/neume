//! Named [`FormFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{FormDiscipline, FormFeatures, Order, OrderKind, Parameters};

fn order(kind: OrderKind, is_periodic: bool) -> Order {
    Order {
        kind,
        is_periodic,
        period: None,
        period_unit: None,
    }
}

fn sections(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// All named form recipes.
pub static FORM_RECIPES: LazyLock<HashMap<&'static str, FormFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();

    m.insert(
        "sectional_pop",
        FormFeatures {
            name: "sectional_pop".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["intro", "verse", "chorus", "bridge", "outro"]),
            has_repetition: true,
            has_explicit_introduction: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "sectional_ambient",
        FormFeatures {
            name: "sectional_ambient".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["emergence", "plateau", "drift", "decay"]),
            has_processual_evolution: true,
            has_explicit_climax: true,
            notes: "Ambient-techno arc shape.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "sonata",
        FormFeatures {
            name: "sonata".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sonata,
            section_kinds: sections(&[
                "introduction",
                "exposition",
                "development",
                "recapitulation",
                "coda",
            ]),
            is_hierarchical: true,
            has_explicit_introduction: true,
            has_explicit_coda: true,
            notes: "Hepokoski-Darcy sonata theory.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "strophic",
        FormFeatures {
            name: "strophic".into(),
            order: order(OrderKind::Cyclic, true),
            discipline: FormDiscipline::Strophic,
            section_kinds: sections(&["strophe"]),
            has_repetition: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "through_composed",
        FormFeatures {
            name: "through_composed".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::ThroughComposed,
            section_kinds: sections(&["phrase"]),
            ..FormFeatures::new()
        },
    );

    let process_param = |name: &str, class: &str| {
        let mut p = Parameters::new();
        p.insert(
            "process_class".into(),
            serde_json::Value::String(class.to_owned()),
        );
        (name.to_owned(), p)
    };

    m.insert(
        "process_additive",
        FormFeatures {
            name: "process_additive".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Processual,
            section_kinds: sections(&["process", "stage", "increment"]),
            is_hierarchical: true,
            has_processual_evolution: true,
            parameters: process_param("process_additive", "additive").1,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "process_phase",
        FormFeatures {
            name: "process_phase".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Processual,
            section_kinds: sections(&["phase_lock", "phase_drift", "phase_resync"]),
            has_processual_evolution: true,
            parameters: process_param("process_phase", "phase").1,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "indeterminate_mobile",
        FormFeatures {
            name: "indeterminate_mobile".into(),
            order: order(OrderKind::Graph, false),
            discipline: FormDiscipline::Indeterminate,
            section_kinds: sections(&["module", "ordering_arc"]),
            is_deterministic: false,
            is_open_form: true,
            ..FormFeatures::default()
        },
    );

    m.insert(
        "raga_hindustani",
        FormFeatures {
            name: "raga_hindustani".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::CyclicExposition,
            section_kinds: sections(&["alap", "jor", "jhala", "gat", "antara", "tihai", "tan"]),
            is_hierarchical: true,
            has_explicit_climax: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "raga_carnatic",
        FormFeatures {
            name: "raga_carnatic".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::CyclicExposition,
            section_kinds: sections(&[
                "alapana",
                "varnam",
                "kriti",
                "niraval",
                "kalpanaswaram",
                "tani_avartanam",
            ]),
            is_hierarchical: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "gendhing",
        FormFeatures {
            name: "gendhing".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Colotomic,
            section_kinds: sections(&["buka", "merong", "ngelik", "umpak", "inggah", "suwukan"]),
            is_hierarchical: true,
            has_explicit_introduction: true,
            has_explicit_coda: true,
            parameters: {
                let mut p = Parameters::new();
                p.insert("colotomic_depth".into(), serde_json::json!(4));
                p
            },
            ..FormFeatures::new()
        },
    );

    m.insert(
        "balinese_kebyar",
        FormFeatures {
            name: "balinese_kebyar".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Colotomic,
            section_kinds: sections(&["kawitan", "pengawak", "pengisep", "pengecet"]),
            is_hierarchical: true,
            has_processual_evolution: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "gttm_tree",
        FormFeatures {
            name: "gttm_tree".into(),
            order: order(OrderKind::Tree, false),
            discipline: FormDiscipline::ProlongationalTree,
            section_kinds: sections(&[
                "event",
                "prolongation",
                "branch",
                "right_branch",
                "left_branch",
            ]),
            is_hierarchical: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "spectral_arc",
        FormFeatures {
            name: "spectral_arc".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::SpectralArc,
            section_kinds: sections(&["attack", "sustain", "spectral_morph", "decay", "resonance"]),
            has_processual_evolution: true,
            has_explicit_climax: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "twelve_bar_blues",
        FormFeatures {
            name: "twelve_bar_blues".into(),
            order: order(OrderKind::Cyclic, true),
            discipline: FormDiscipline::Strophic,
            section_kinds: sections(&["chorus_12"]),
            has_repetition: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "aaba_song",
        FormFeatures {
            name: "aaba_song".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["a", "a_prime", "b", "a_return"]),
            has_repetition: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "dj_mix_arc",
        FormFeatures {
            name: "dj_mix_arc".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&[
                "intro",
                "build",
                "drop",
                "breakdown",
                "build",
                "drop",
                "outro",
            ]),
            has_repetition: true,
            has_explicit_climax: true,
            has_explicit_introduction: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "dub_version",
        FormFeatures {
            name: "dub_version".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["riddim", "drop", "dropout", "version"]),
            has_repetition: true,
            has_processual_evolution: true,
            notes: "King Tubby / Lee Perry dub mix architecture: \
                    drop-out, throw-back, mute-and-return."
                .into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "ambient_drift",
        FormFeatures {
            name: "ambient_drift".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Processual,
            section_kinds: sections(&["fade_in", "drift", "fade_out"]),
            has_processual_evolution: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "drone_long_form",
        FormFeatures {
            name: "drone_long_form".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::ThroughComposed,
            section_kinds: sections(&["sustain"]),
            has_processual_evolution: true,
            notes: "La Monte Young / Éliane Radigue extended-duration drone.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "kebyar_kawitan",
        FormFeatures {
            name: "kebyar_kawitan".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Colotomic,
            section_kinds: sections(&["kawitan", "pengawak", "pengisep", "pengecet", "pekaad"]),
            is_hierarchical: true,
            has_processual_evolution: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "gagaku_jo_ha_kyu",
        FormFeatures {
            name: "gagaku_jo_ha_kyu".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["jo", "ha", "kyu"]),
            is_hierarchical: true,
            has_explicit_climax: true,
            notes: "Japanese jo-ha-kyū: slow introduction, scattering, rapid finish.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "dastgah_form",
        FormFeatures {
            name: "dastgah_form".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::CyclicExposition,
            section_kinds: sections(&[
                "daramad",
                "gusheh",
                "owj",
                "forud",
            ]),
            is_hierarchical: true,
            has_explicit_climax: true,
            notes: "Persian dastgah radif: ordered gusheh suite climbing to owj and returning.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "maqam_form",
        FormFeatures {
            name: "maqam_form".into(),
            order: order(OrderKind::Linear, false),
            discipline: FormDiscipline::CyclicExposition,
            section_kinds: sections(&["taqsim", "ajnas_modulations", "qafla"]),
            is_hierarchical: true,
            notes: "Arabic maqam: improvisatory taqsim modulating across ajnas.".into(),
            ..FormFeatures::new()
        },
    );

    m.insert(
        "loop_with_breakdown",
        FormFeatures {
            name: "loop_with_breakdown".into(),
            order: order(OrderKind::Cyclic, true),
            discipline: FormDiscipline::Sectional,
            section_kinds: sections(&["loop_a", "breakdown", "loop_a", "out"]),
            has_repetition: true,
            ..FormFeatures::new()
        },
    );

    m.insert(
        "process_grammar",
        FormFeatures {
            name: "process_grammar".into(),
            order: order(OrderKind::Tree, false),
            discipline: FormDiscipline::GenerativeGrammar,
            section_kinds: sections(&["axiom", "production", "derivation", "terminal"]),
            is_hierarchical: true,
            is_deterministic: false,
            has_generative_grammar: true,
            ..FormFeatures::default()
        },
    );

    m
});

/// Look up a form recipe by name.
pub fn form_recipe(name: &str) -> Option<&'static FormFeatures> {
    FORM_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_recipes_registered_count() {
        // 15 original + 11 added popular / world-tradition forms.
        assert_eq!(FORM_RECIPES.len(), 26);
    }

    #[test]
    fn dub_version_carries_drop_out_section() {
        let f = form_recipe("dub_version").unwrap();
        assert!(f.section_kinds.iter().any(|s| s == "dropout"));
    }

    #[test]
    fn sonata_has_introduction_and_coda_flags() {
        let f = form_recipe("sonata").unwrap();
        assert!(f.has_explicit_introduction);
        assert!(f.has_explicit_coda);
        assert!(f.is_hierarchical);
    }

    #[test]
    fn indeterminate_mobile_is_open_form() {
        let f = form_recipe("indeterminate_mobile").unwrap();
        assert!(!f.is_deterministic);
        assert!(f.is_open_form);
    }

    #[test]
    fn gendhing_carries_colotomic_depth_parameter() {
        let f = form_recipe("gendhing").unwrap();
        assert_eq!(
            f.parameters
                .get("colotomic_depth")
                .and_then(serde_json::Value::as_i64),
            Some(4)
        );
    }
}
