//! Named [`RhythmFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    AccentDiscipline, Cardinality, CardinalityKind, GroupingDiscipline, Order, OrderKind,
    Parameters, RhythmFeatures,
};

fn finite_quotient(n: i64) -> Cardinality {
    Cardinality {
        kind: CardinalityKind::Finite,
        n: Some(n),
        is_quotient: true,
        quotient_kind: None,
    }
}

fn cyclic(period: f64, period_unit: Option<&str>) -> Order {
    Order {
        kind: OrderKind::Cyclic,
        is_periodic: true,
        period: Some(period),
        period_unit: period_unit.map(str::to_owned),
    }
}

fn parameters(pairs: &[(&str, serde_json::Value)]) -> Parameters {
    let mut p = Parameters::new();
    for (k, v) in pairs {
        p.insert((*k).to_owned(), v.clone());
    }
    p
}

/// All named rhythm-axis recipes.
pub static RHYTHM_RECIPES: LazyLock<HashMap<&'static str, RhythmFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();

    m.insert(
        "free",
        RhythmFeatures {
            name: "free".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            order: Order {
                kind: OrderKind::Free,
                ..Order::default()
            },
            pulse_unit: "seconds".into(),
            notes: "Cage / Feldman indeterminate, unmetered.".into(),
            ..RhythmFeatures::default()
        },
    );

    m.insert(
        "western_44",
        RhythmFeatures {
            name: "western_44".into(),
            cardinality: finite_quotient(4),
            order: cyclic(4.0, Some("beat")),
            cycle_length: Some(4),
            grouping: vec![4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0],
            accent_discipline: AccentDiscipline::Downbeat,
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "western_34",
        RhythmFeatures {
            name: "western_34".into(),
            cardinality: finite_quotient(3),
            order: cyclic(3.0, Some("beat")),
            cycle_length: Some(3),
            grouping: vec![3],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0],
            accent_discipline: AccentDiscipline::Downbeat,
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "western_68",
        RhythmFeatures {
            name: "western_68".into(),
            cardinality: finite_quotient(6),
            order: cyclic(6.0, Some("beat")),
            cycle_length: Some(6),
            grouping: vec![2, 2, 2],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 3],
            accent_discipline: AccentDiscipline::FirstOfGroup,
            notes: "Compound duple.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "carnatic_adi",
        RhythmFeatures {
            name: "carnatic_adi".into(),
            cardinality: finite_quotient(8),
            order: cyclic(8.0, Some("matra")),
            cycle_length: Some(8),
            grouping: vec![4, 2, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            pulse_unit: "matra".into(),
            accent_pattern: vec![0, 4, 6],
            accent_discipline: AccentDiscipline::FirstOfGroup,
            notes: "Adi tāla: 1 laghu (4) + 2 dhrutam (2 each).".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "carnatic_rupaka",
        RhythmFeatures {
            name: "carnatic_rupaka".into(),
            cardinality: finite_quotient(6),
            order: cyclic(6.0, Some("matra")),
            cycle_length: Some(6),
            grouping: vec![2, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            pulse_unit: "matra".into(),
            accent_pattern: vec![0, 2],
            accent_discipline: AccentDiscipline::FirstOfGroup,
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "carnatic_misra_chapu",
        RhythmFeatures {
            name: "carnatic_misra_chapu".into(),
            cardinality: finite_quotient(7),
            order: cyclic(7.0, Some("matra")),
            cycle_length: Some(7),
            grouping: vec![3, 2, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            pulse_unit: "matra".into(),
            accent_discipline: AccentDiscipline::FirstOfGroup,
            notes: "Misra chapu: 7-mātrā asymmetric tāla.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "hindustani_teental",
        RhythmFeatures {
            name: "hindustani_teental".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("matra")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            pulse_unit: "matra".into(),
            accent_pattern: vec![0, 4, 12],
            accent_discipline: AccentDiscipline::KhaliPattern,
            parameters: parameters(&[
                ("sam", serde_json::json!(0)),
                ("khali_at", serde_json::json!(8)),
            ]),
            notes: "Teental: 16-mātrā with khali on mātrā 9 (0-indexed 8).".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "hindustani_jhaptal",
        RhythmFeatures {
            name: "hindustani_jhaptal".into(),
            cardinality: finite_quotient(10),
            order: cyclic(10.0, Some("matra")),
            cycle_length: Some(10),
            grouping: vec![2, 3, 2, 3],
            grouping_discipline: GroupingDiscipline::Additive,
            pulse_unit: "matra".into(),
            accent_pattern: vec![0, 2, 7],
            accent_discipline: AccentDiscipline::KhaliPattern,
            parameters: parameters(&[
                ("sam", serde_json::json!(0)),
                ("khali_at", serde_json::json!(5)),
            ]),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "aksak_5_8",
        RhythmFeatures {
            name: "aksak_5_8".into(),
            cardinality: finite_quotient(5),
            order: cyclic(5.0, None),
            cycle_length: Some(5),
            grouping: vec![3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "5/8 Bulgarian ruchenitsa-shape.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "aksak_7_8",
        RhythmFeatures {
            name: "aksak_7_8".into(),
            cardinality: finite_quotient(7),
            order: cyclic(7.0, None),
            cycle_length: Some(7),
            grouping: vec![2, 2, 3],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 2, 4],
            accent_discipline: AccentDiscipline::Irregular,
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "aksak_9_8",
        RhythmFeatures {
            name: "aksak_9_8".into(),
            cardinality: finite_quotient(9),
            order: cyclic(9.0, None),
            cycle_length: Some(9),
            grouping: vec![2, 2, 2, 3],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 2, 4, 6],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Bulgarian daichovo-shape.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "aksak_11_8",
        RhythmFeatures {
            name: "aksak_11_8".into(),
            cardinality: finite_quotient(11),
            order: cyclic(11.0, None),
            cycle_length: Some(11),
            grouping: vec![2, 2, 3, 2, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 2, 4, 7, 9],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Kopanitsa.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "polymetric_3v2",
        RhythmFeatures {
            name: "polymetric_3v2".into(),
            cardinality: finite_quotient(6),
            order: cyclic(6.0, None),
            cycle_length: Some(6),
            grouping_discipline: GroupingDiscipline::Polymetric,
            is_polymetric: true,
            polymetric_layers: vec![3, 2],
            notes: "3-against-2; common in Reich / Ligeti.".into(),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "polymetric_4v3",
        RhythmFeatures {
            name: "polymetric_4v3".into(),
            cardinality: finite_quotient(12),
            order: cyclic(12.0, None),
            cycle_length: Some(12),
            grouping_discipline: GroupingDiscipline::Polymetric,
            is_polymetric: true,
            polymetric_layers: vec![4, 3],
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "kotekan_polos_sangsih",
        RhythmFeatures {
            name: "kotekan_polos_sangsih".into(),
            cardinality: finite_quotient(8),
            order: cyclic(8.0, Some("kotekan_pulse")),
            cycle_length: Some(8),
            grouping: vec![4],
            grouping_discipline: GroupingDiscipline::Interlocking,
            pulse_unit: "kotekan_pulse".into(),
            interlock_offset: Some(1),
            parameters: parameters(&[
                ("polos_offset", serde_json::json!(0)),
                ("sangsih_offset", serde_json::json!(1)),
            ]),
            ..RhythmFeatures::new()
        },
    );

    m.insert(
        "metric_projection",
        RhythmFeatures {
            name: "metric_projection".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            order: Order {
                kind: OrderKind::Linear,
                ..Order::default()
            },
            pulse_unit: "seconds".into(),
            grouping_discipline: GroupingDiscipline::Projected,
            has_metric_projection: true,
            notes: "Hasty: meter emerges from projected event groupings.".into(),
            ..RhythmFeatures::default()
        },
    );

    m.insert(
        "swing_classic",
        RhythmFeatures {
            name: "swing_classic".into(),
            cardinality: finite_quotient(4),
            order: cyclic(4.0, Some("beat")),
            cycle_length: Some(4),
            grouping: vec![4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![1, 3],
            accent_discipline: AccentDiscipline::Syncopated,
            is_swung: true,
            swing_ratio: Some(0.67),
            notes: "4/4 with classic jazz swing on offbeats.".into(),
            ..RhythmFeatures::new()
        },
    );

    m
});

/// Look up a rhythm recipe by name.
pub fn rhythm_recipe(name: &str) -> Option<&'static RhythmFeatures> {
    RHYTHM_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighteen_recipes_registered() {
        assert_eq!(RHYTHM_RECIPES.len(), 18);
    }

    #[test]
    fn teental_has_sixteen_matra_with_khali_at_eight() {
        let r = rhythm_recipe("hindustani_teental").unwrap();
        assert_eq!(r.cycle_length, Some(16));
        assert_eq!(r.grouping, vec![4, 4, 4, 4]);
        assert_eq!(
            r.parameters
                .get("khali_at")
                .and_then(serde_json::Value::as_i64),
            Some(8)
        );
    }

    #[test]
    fn aksak_11_8_has_2_2_3_2_2_grouping() {
        let r = rhythm_recipe("aksak_11_8").unwrap();
        assert_eq!(r.grouping, vec![2, 2, 3, 2, 2]);
    }

    #[test]
    fn kotekan_polos_sangsih_carries_interlock_offset_one() {
        let r = rhythm_recipe("kotekan_polos_sangsih").unwrap();
        assert_eq!(r.interlock_offset, Some(1));
        assert_eq!(r.grouping_discipline, GroupingDiscipline::Interlocking);
    }
}
