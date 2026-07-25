//! Named [`RhythmFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    AccentDiscipline, Cardinality, CardinalityKind, GroupingDiscipline, Order, OrderKind,
    Parameters, QuotientKind, RhythmFeatures,
};

fn finite_quotient(n: i64) -> Cardinality {
    Cardinality {
        kind: CardinalityKind::Finite,
        n: Some(n),
        quotient_kind: Some(QuotientKind::Free),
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

    // Afro-Caribbean / Latin clave family. The 16-pulse cell is the
    // canonical analytic unit; accent indices mark the bell / clave
    // strikes within one bar.
    m.insert(
        "son_clave_3_2",
        RhythmFeatures {
            name: "son_clave_3_2".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 4, 2, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 10, 12],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "3-2 son clave: foundational Afro-Cuban time line.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "son_clave_2_3",
        RhythmFeatures {
            name: "son_clave_2_3".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![2, 4, 3, 3, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![2, 4, 8, 11, 14],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "2-3 son clave: half-cycle rotation of the 3-2 orientation.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "rumba_clave_3_2",
        RhythmFeatures {
            name: "rumba_clave_3_2".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 4, 3, 2, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 7, 10, 12],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Rumba clave: third stroke delayed vs. son clave.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "tresillo",
        RhythmFeatures {
            name: "tresillo".into(),
            cardinality: finite_quotient(8),
            order: cyclic(8.0, Some("eighth")),
            cycle_length: Some(8),
            grouping: vec![3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "3-3-2 tresillo: ubiquitous Afro-Latin cell.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "dembow",
        RhythmFeatures {
            name: "dembow".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 2, 3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 8, 11, 14],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Dembow riddim: Jamaican dancehall via Shabba Ranks; \
                    backbone of reggaeton."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "one_drop",
        RhythmFeatures {
            name: "one_drop".into(),
            cardinality: finite_quotient(8),
            order: cyclic(8.0, Some("eighth")),
            cycle_length: Some(8),
            grouping: vec![4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![4],
            accent_discipline: AccentDiscipline::Syncopated,
            notes: "Reggae one drop: kick + snare on beat 3 only (Carlton \
                    Barrett / The Wailers)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "steppers",
        RhythmFeatures {
            name: "steppers".into(),
            cardinality: finite_quotient(4),
            order: cyclic(4.0, Some("beat")),
            cycle_length: Some(4),
            grouping: vec![4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 1, 2, 3],
            accent_discipline: AccentDiscipline::Downbeat,
            notes: "Roots-reggae steppers: kick on every quarter.".into(),
            ..RhythmFeatures::new()
        },
    );

    // West African bell patterns (timelines).
    m.insert(
        "bell_122122",
        RhythmFeatures {
            name: "bell_122122".into(),
            cardinality: finite_quotient(12),
            order: cyclic(12.0, Some("twelfth")),
            cycle_length: Some(12),
            grouping: vec![2, 2, 1, 2, 2, 2, 1],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 2, 4, 5, 7, 9, 11],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Standard 12-pulse West African bell pattern (Ewe \
                    gankogui)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "bell_22332",
        RhythmFeatures {
            name: "bell_22332".into(),
            cardinality: finite_quotient(12),
            order: cyclic(12.0, Some("twelfth")),
            cycle_length: Some(12),
            grouping: vec![2, 2, 3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 2, 4, 7, 10],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Variant 12-pulse bell line; Yoruba / Cuban 6/8 feel.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "sabar",
        RhythmFeatures {
            name: "sabar".into(),
            cardinality: finite_quotient(12),
            order: cyclic(12.0, Some("twelfth")),
            cycle_length: Some(12),
            grouping: vec![3, 3, 3, 3],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 9],
            accent_discipline: AccentDiscipline::FirstOfGroup,
            notes: "Wolof sabar / mbalax: hand+stick polyrhythm under a \
                    12-pulse cycle (Doudou N'Diaye Rose, Youssou N'Dour)."
                .into(),
            ..RhythmFeatures::new()
        },
    );

    // Brazilian.
    m.insert(
        "samba_partido_alto",
        RhythmFeatures {
            name: "samba_partido_alto".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 2, 3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 8, 11, 14],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Samba partido-alto cell: tresillo-derived; pandeiro / \
                    tamborim line."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "bossa_nova",
        RhythmFeatures {
            name: "bossa_nova".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 4, 3, 3],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 10, 13],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Bossa nova clave (João Gilberto guitar pattern).".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "baiao",
        RhythmFeatures {
            name: "baiao".into(),
            cardinality: finite_quotient(8),
            order: cyclic(8.0, Some("eighth")),
            cycle_length: Some(8),
            grouping: vec![3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Nordeste baião zabumba pattern (Luiz Gonzaga).".into(),
            ..RhythmFeatures::new()
        },
    );

    // House / techno / dnb / dubstep grids.
    m.insert(
        "four_on_floor",
        RhythmFeatures {
            name: "four_on_floor".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 4, 8, 12],
            accent_discipline: AccentDiscipline::Downbeat,
            notes: "Kick on every quarter; canonical disco / house / techno.".into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "breakbeat_amen",
        RhythmFeatures {
            name: "breakbeat_amen".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 4, 7, 10, 12],
            accent_discipline: AccentDiscipline::Syncopated,
            notes: "Amen-break archetype: kick on 1 and a-of-2, snare on 2 \
                    and 4 (Gregory C. Coleman, The Winstons, 1969)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "halftime",
        RhythmFeatures {
            name: "halftime".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![8, 8],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 8],
            accent_discipline: AccentDiscipline::Syncopated,
            notes: "Halftime feel: snare on 3 only over an otherwise dnb-rate \
                    grid (Photek, Source Direct)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "dubstep_140",
        RhythmFeatures {
            name: "dubstep_140".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 8],
            accent_discipline: AccentDiscipline::Syncopated,
            notes: "Dubstep grid: 140 BPM with kick on 1 and snare on 3 \
                    (Croydon scene; Tempa, DMZ)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "two_step_garage",
        RhythmFeatures {
            name: "two_step_garage".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 6, 10, 14],
            accent_discipline: AccentDiscipline::Syncopated,
            is_swung: true,
            swing_ratio: Some(0.62),
            notes: "UK 2-step garage: kick on 1, syncopated snare; swung \
                    sixteenths."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "footwork_160",
        RhythmFeatures {
            name: "footwork_160".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 3, 3, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 9, 12],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Chicago footwork: 160 BPM, triplet-derived kicks and \
                    rolling claps (DJ Rashad, RP Boo)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "jersey_club",
        RhythmFeatures {
            name: "jersey_club".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 2, 3, 3, 2],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 8, 11, 14],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Jersey-club 5-kick pattern; triplet bed-squeak (DJ \
                    Tameil, Brick Bandits)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "gqom",
        RhythmFeatures {
            name: "gqom".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![3, 3, 3, 3, 4],
            grouping_discipline: GroupingDiscipline::Additive,
            accent_pattern: vec![0, 3, 6, 9],
            accent_discipline: AccentDiscipline::Irregular,
            notes: "Durban gqom: minimal, triplet-leaning, 120-130 BPM \
                    (Citizen Boy, Rudeboyz)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "trap_atl",
        RhythmFeatures {
            name: "trap_atl".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 4, 8, 12],
            accent_discipline: AccentDiscipline::Syncopated,
            notes: "Atlanta trap: 808 kick, hi-hat triplet rolls, snare on 3 \
                    (Lex Luger, Shawty Redd lineage)."
                .into(),
            ..RhythmFeatures::new()
        },
    );
    m.insert(
        "boom_bap",
        RhythmFeatures {
            name: "boom_bap".into(),
            cardinality: finite_quotient(16),
            order: cyclic(16.0, Some("sixteenth")),
            cycle_length: Some(16),
            grouping: vec![4, 4, 4, 4],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 6, 8, 14],
            accent_discipline: AccentDiscipline::Syncopated,
            is_swung: true,
            swing_ratio: Some(0.58),
            notes: "Boom bap: SP-1200 / MPC kick-snare interlock with subtle \
                    sixteenth-note swing (Premier, Pete Rock)."
                .into(),
            ..RhythmFeatures::new()
        },
    );

    // Blues / Appalachian.
    m.insert(
        "twelve_eight_blues",
        RhythmFeatures {
            name: "twelve_eight_blues".into(),
            cardinality: finite_quotient(12),
            order: cyclic(12.0, Some("twelfth")),
            cycle_length: Some(12),
            grouping: vec![3, 3, 3, 3],
            grouping_discipline: GroupingDiscipline::Even,
            accent_pattern: vec![0, 3, 6, 9],
            accent_discipline: AccentDiscipline::FirstOfGroup,
            notes: "Slow blues / doo-wop 12/8.".into(),
            ..RhythmFeatures::new()
        },
    );

    // Free improv / EAI cousin.
    m.insert(
        "pulse_free",
        RhythmFeatures {
            name: "pulse_free".into(),
            cardinality: Cardinality {
                kind: CardinalityKind::Continuous,
                ..Cardinality::default()
            },
            order: cyclic(0.0, None),
            grouping_discipline: GroupingDiscipline::Free,
            pulse_unit: "seconds".into(),
            notes: "Pulse-less but not unmetered: events placed on real \
                    time without a downbeat grid."
                .into(),
            ..RhythmFeatures::default()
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
    fn rhythm_recipes_registered_count() {
        // 18 original recipes plus 25 newly-added clave / bell / grid /
        // halftime / footwork / trap / boom-bap / 12-8 / pulse-free.
        assert_eq!(RHYTHM_RECIPES.len(), 43);
    }

    #[test]
    fn son_clave_3_2_has_five_accents() {
        let r = rhythm_recipe("son_clave_3_2").unwrap();
        assert_eq!(r.accent_pattern.len(), 5);
        assert_eq!(r.cycle_length, Some(16));
    }

    #[test]
    fn son_clave_two_three_is_the_half_cycle_rotation() {
        let three_two = rhythm_recipe("son_clave_3_2").unwrap();
        let two_three = rhythm_recipe("son_clave_2_3").unwrap();
        let mut rotated = three_two
            .accent_pattern
            .iter()
            .map(|phase| (phase + 8) % 16)
            .collect::<Vec<_>>();
        rotated.sort_unstable();
        assert_eq!(rotated, two_three.accent_pattern);
        assert_eq!(two_three.grouping, vec![2, 4, 3, 3, 4]);
    }

    #[test]
    fn dembow_is_irregular_with_three_three_two_grouping() {
        let r = rhythm_recipe("dembow").unwrap();
        assert_eq!(r.grouping, vec![3, 3, 2, 3, 3, 2]);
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
