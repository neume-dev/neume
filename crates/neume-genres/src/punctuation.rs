//! Tradition punctuation data over pointed cycle forms.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_cat::instances::cyclic_tower2::CyclicTower2;
use neume_cat::traits::CyclicTower;
use neume_core::{CycleForm, StrokeClass};
use neume_pattern_transform::{PatternTransformArg, StrokeBinding};

use crate::positions::position_cycle;

/// A named set of strokes over a named cycle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Punctuation {
    /// Rhythm/cycle registry name.
    pub cycle: &'static str,
    /// Strokes placed on phases of that cycle.
    pub strokes: Vec<StrokeAssign>,
    /// Optional documented cultural and evidentiary scope.
    pub scope: Option<PunctuationScope>,
}

/// Cultural scope carried by a named punctuation entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunctuationScope {
    /// Tradition or repertory in which the entry is documented.
    pub tradition: &'static str,
    /// Stable source references supporting the entry.
    pub sources: &'static [&'static str],
    /// Explicit boundary on what the entry claims to model.
    pub modeling_limits: &'static str,
}

/// One stroke assignment in a punctuation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrokeAssign {
    /// Pulse phase within the cycle.
    pub phase: u32,
    /// Optional colotomic tower level.
    pub level: Option<u8>,
    /// Tradition-specific stroke name.
    pub stroke: &'static str,
    /// Unscaled MIDI velocity.
    pub velocity: u8,
}

/// Named cycle punctuation registry.
pub static PUNCTUATIONS: LazyLock<HashMap<&'static str, Punctuation>> = LazyLock::new(|| {
    let mut registry = HashMap::new();
    registry.insert(
        "theka_teental",
        Punctuation {
            cycle: "hindustani_teental",
            strokes: teental(),
            scope: None,
        },
    );
    registry.insert(
        "colotomy_gendhing",
        Punctuation {
            cycle: "gamelan_gendhing_32",
            strokes: colotomy(),
            scope: None,
        },
    );
    registry.insert(
        "bell_122122",
        Punctuation {
            cycle: "ewe_bell_12",
            strokes: [0, 2, 3, 5, 7, 8, 10]
                .into_iter()
                .map(|phase| StrokeAssign {
                    phase,
                    level: None,
                    stroke: "gankogui",
                    velocity: if phase == 0 { 112 } else { 96 },
                })
                .collect(),
            scope: None,
        },
    );
    for (punctuation_name, position_name, cycle_name, stroke) in [
        ("son_clave_3_2", "son_clave_3_2", "clave_16", "claves"),
        ("son_clave_2_3", "son_clave_2_3", "clave_16", "claves"),
        ("rumba_clave_3_2", "rumba_clave_3_2", "clave_32", "claves"),
        ("rumba_clave_2_3", "rumba_clave_2_3", "clave_32", "claves"),
    ] {
        registry.insert(
            punctuation_name,
            Punctuation {
                cycle: cycle_name,
                strokes: position_cycle(position_name, 16)
                    .expect("built-in position tables are valid")
                    .phases
                    .into_iter()
                    .map(|phase| StrokeAssign {
                        phase,
                        level: None,
                        stroke,
                        velocity: if phase == 0 { 110 } else { 100 },
                    })
                    .collect(),
                scope: None,
            },
        );
    }
    // Convenient direction-default aliases preserve the exact source table.
    registry.insert(
        "son_clave",
        registry
            .get("son_clave_3_2")
            .expect("just inserted")
            .clone(),
    );
    registry.insert(
        "rumba_clave",
        registry
            .get("rumba_clave_3_2")
            .expect("just inserted")
            .clone(),
    );
    registry.insert(
        "usul_aksak_9_8",
        Punctuation {
            cycle: "aksak_9_8",
            strokes: [0, 2, 4, 6, 8]
                .into_iter()
                .enumerate()
                .map(|(index, phase)| StrokeAssign {
                    phase,
                    level: None,
                    stroke: if index % 2 == 0 { "dum" } else { "tek" },
                    velocity: if phase == 0 { 110 } else { 92 },
                })
                .collect(),
            scope: None,
        },
    );
    registry.insert(
        "iqa_maqsum",
        Punctuation {
            cycle: "iqa_maqsum_8",
            strokes: [
                (0, "dum", 112),
                (1, "tak", 96),
                (3, "tak", 92),
                (4, "dum", 104),
                (6, "tak", 94),
            ]
            .into_iter()
            .map(|(phase, stroke, velocity)| StrokeAssign {
                phase,
                level: None,
                stroke,
                velocity,
            })
            .collect(),
            scope: Some(PunctuationScope {
                tradition: "Arabic iqa",
                sources: &[
                    "https://www.iranicaonline.org/articles/iqa/",
                    "https://www.maqamworld.com/en/iqaa/maqsum.php",
                ],
                modeling_limits: "Prototypal eight-slot Maqsum measure only. Instrument technique, ornamentation, regional phrasing, and accompaniment practice remain realization concerns.",
            }),
        },
    );
    registry
});

/// Look up a named punctuation.
#[must_use]
pub fn punctuation(name: &str) -> Option<&'static Punctuation> {
    PUNCTUATIONS.get(name)
}

/// Resolve the authoritative pointed cycle for a punctuation.
#[must_use]
pub fn punctuation_cycle(punctuation: &Punctuation, pulse_ticks: i64) -> Option<CycleForm> {
    let (groups, labels) = match punctuation.cycle {
        "hindustani_teental" => (
            vec![4, 4, 4, 4],
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Khali,
                StrokeClass::Stressed,
            ],
        ),
        "gamelan_gendhing_32" => (
            vec![8, 8, 8, 8],
            vec![
                StrokeClass::Anchor,
                StrokeClass::Open("kenong".to_owned()),
                StrokeClass::Open("kenong".to_owned()),
                StrokeClass::Open("kenong".to_owned()),
            ],
        ),
        "ewe_bell_12" => (
            vec![2, 1, 2, 2, 1, 2, 2],
            vec![
                StrokeClass::Anchor,
                StrokeClass::Unstressed,
                StrokeClass::Stressed,
                StrokeClass::Unstressed,
                StrokeClass::Stressed,
                StrokeClass::Unstressed,
                StrokeClass::Stressed,
            ],
        ),
        "clave_16" => (vec![8, 8], vec![StrokeClass::Anchor, StrokeClass::Stressed]),
        "clave_32" => (
            vec![16, 16],
            vec![StrokeClass::Anchor, StrokeClass::Stressed],
        ),
        "aksak_9_8" => (
            vec![2, 2, 2, 3],
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Stressed,
                StrokeClass::Stressed,
            ],
        ),
        "iqa_maqsum_8" => (vec![4, 4], vec![StrokeClass::Anchor, StrokeClass::Stressed]),
        _ => return None,
    };
    CycleForm::new(pulse_ticks, groups, 0, labels).ok()
}

/// Expand a named punctuation and caller-supplied drum bindings into the
/// generic `punctuate` transform argument contract.
///
/// The scheduler calls this after resolving mini-notation/GM aliases; the
/// transform crate therefore has no dependency on this registry.
#[must_use]
pub fn punctuation_transform_args(
    punctuation: &Punctuation,
    bindings: &[StrokeBinding],
    strength: f64,
) -> Vec<PatternTransformArg> {
    let strokes = punctuation
        .strokes
        .iter()
        .map(|assign| {
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::UInt(assign.phase),
                assign.level.map_or(PatternTransformArg::Int(-1), |level| {
                    PatternTransformArg::UInt(u32::from(level))
                }),
                PatternTransformArg::Symbol(assign.stroke.to_owned()),
                PatternTransformArg::UInt(u32::from(assign.velocity)),
            ])
        })
        .collect();
    let bindings = bindings
        .iter()
        .map(|binding| {
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::Symbol(binding.stroke.clone()),
                PatternTransformArg::UInt(u32::from(binding.pitch)),
                PatternTransformArg::UInt(u32::from(binding.channel)),
            ])
        })
        .collect();
    vec![
        PatternTransformArg::List(strokes),
        PatternTransformArg::List(bindings),
        PatternTransformArg::Float(strength),
    ]
}

fn teental() -> Vec<StrokeAssign> {
    // Khali starts at phase 8 in RHYTHM_RECIPES. Preserve the common
    // na tin tin ta realization rather than flattening the whole
    // four-matra division to one stroke name.
    let names = [
        "dha", "dhin", "dhin", "dha", "dha", "dhin", "dhin", "dha", "na", "tin", "tin", "ta", "ta",
        "dhin", "dhin", "dha",
    ];
    names
        .into_iter()
        .enumerate()
        .map(|(phase, stroke)| StrokeAssign {
            phase: u32::try_from(phase).expect("teental phase fits u32"),
            level: None,
            stroke,
            velocity: if phase == 0 { 116 } else { 96 },
        })
        .collect()
}

fn colotomy() -> Vec<StrokeAssign> {
    let mut strokes = Vec::new();
    for (level, period, stroke, velocity) in [
        (0, 2, "ketuk", 76),
        (1, 4, "kempul", 86),
        (3, 32, "gong", 120),
    ] {
        for phase in (0..32).step_by(period) {
            strokes.push(StrokeAssign {
                phase,
                level: Some(level),
                stroke,
                velocity,
            });
        }
    }
    // The existing certified 32 -> 8 cyclic tower supplies the kenong
    // projection: a top-level phase is a kenong phase exactly when it
    // projects to level one's identity.
    let tower = CyclicTower2::<32, 8>;
    strokes.extend(
        (0..32)
            .filter(|phase| tower.project(u64::from(*phase), 1) == 0)
            .map(|phase| StrokeAssign {
                phase,
                level: Some(2),
                stroke: "kenong",
                velocity: 100,
            }),
    );
    strokes
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use neume_pattern_transform::{StrokeHit, realize_punctuation, rotate_strokes};

    use super::*;

    fn bindings(punctuation: &Punctuation) -> Vec<StrokeBinding> {
        punctuation
            .strokes
            .iter()
            .map(|assign| assign.stroke)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .enumerate()
            .map(|(index, stroke)| StrokeBinding {
                stroke: stroke.to_owned(),
                pitch: 36 + u8::try_from(index).unwrap(),
                channel: 9,
            })
            .collect()
    }

    fn hits(punctuation: &Punctuation) -> Vec<StrokeHit> {
        punctuation
            .strokes
            .iter()
            .map(|assign| StrokeHit {
                phase: assign.phase,
                level: assign.level,
                stroke: assign.stroke.to_owned(),
                velocity: assign.velocity,
            })
            .collect()
    }

    #[test]
    fn every_registry_entry_is_valid_and_realizable() {
        assert!(PUNCTUATIONS.len() >= 6);
        for (name, punctuation) in PUNCTUATIONS.iter() {
            let cycle = punctuation_cycle(punctuation, 120)
                .unwrap_or_else(|| panic!("{name} has no cycle"));
            assert!(
                punctuation
                    .strokes
                    .iter()
                    .all(|stroke| stroke.phase < cycle.pulse_count())
            );
            let realized = realize_punctuation(
                &hits(punctuation),
                &bindings(punctuation),
                &cycle,
                cycle.cycle_ticks(),
                1.0,
            )
            .unwrap_or_else(|error| panic!("{name} failed: {error}"));
            assert_eq!(realized.len(), punctuation.strokes.len());
        }
    }

    #[test]
    fn teental_preserves_the_named_khali_bol_path() {
        let punctuation = punctuation("theka_teental").unwrap();
        let bols = punctuation
            .strokes
            .iter()
            .map(|assign| assign.stroke)
            .collect::<Vec<_>>();
        assert_eq!(
            bols,
            vec![
                "dha", "dhin", "dhin", "dha", "dha", "dhin", "dhin", "dha", "na", "tin", "tin",
                "ta", "ta", "dhin", "dhin", "dha",
            ]
        );
    }

    #[test]
    fn maqsum_preserves_roles_and_declares_scope() {
        let punctuation = punctuation("iqa_maqsum").unwrap();
        assert_eq!(punctuation.cycle, "iqa_maqsum_8");
        assert_eq!(
            punctuation
                .strokes
                .iter()
                .map(|stroke| (stroke.phase, stroke.stroke))
                .collect::<Vec<_>>(),
            vec![(0, "dum"), (1, "tak"), (3, "tak"), (4, "dum"), (6, "tak")]
        );
        let scope = punctuation.scope.as_ref().unwrap();
        assert_eq!(scope.tradition, "Arabic iqa");
        assert_eq!(scope.sources.len(), 2);
        assert!(scope.modeling_limits.contains("Prototypal"));
    }

    #[test]
    fn colotomy_places_kenong_at_level_period_and_one_gong() {
        let punctuation = punctuation("colotomy_gendhing").unwrap();
        let by_level = punctuation.strokes.iter().fold(
            BTreeMap::<u8, Vec<u32>>::new(),
            |mut levels, assign| {
                levels
                    .entry(assign.level.expect("colotomy levels are named"))
                    .or_default()
                    .push(assign.phase);
                levels
            },
        );
        assert_eq!(by_level[&2], vec![0, 8, 16, 24]);
        assert_eq!(by_level[&3], vec![0]);
    }

    #[test]
    fn son_clave_preserves_source_table_onsets() {
        let punctuation = punctuation("son_clave_3_2").unwrap();
        let cycle = punctuation_cycle(punctuation, 120).unwrap();
        let realized = realize_punctuation(
            &hits(punctuation),
            &bindings(punctuation),
            &cycle,
            cycle.cycle_ticks(),
            1.0,
        )
        .unwrap();
        assert_eq!(
            realized
                .events()
                .iter()
                .map(|event| cycle.phase_of(event.start_tick()))
                .collect::<Vec<_>>(),
            vec![0, 3, 6, 10, 12]
        );
    }

    #[test]
    fn realization_commutes_with_cycle_rotation() {
        let punctuation = punctuation("son_clave_3_2").unwrap();
        let cycle = punctuation_cycle(punctuation, 120).unwrap();
        let offset = 5;
        let rotated = realize_punctuation(
            &rotate_strokes(&hits(punctuation), offset, cycle.pulse_count()),
            &bindings(punctuation),
            &cycle,
            cycle.cycle_ticks(),
            1.0,
        )
        .unwrap();
        let mut expected = punctuation
            .strokes
            .iter()
            .map(|assign| (assign.phase + offset) % cycle.pulse_count())
            .collect::<Vec<_>>();
        expected.sort_unstable();
        assert_eq!(
            rotated
                .events()
                .iter()
                .map(|event| cycle.phase_of(event.start_tick()))
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn transform_argument_assembler_keeps_stroke_names_and_bindings() {
        let punctuation = punctuation("bell_122122").unwrap();
        let args = punctuation_transform_args(punctuation, &bindings(punctuation), 0.75);
        assert!(matches!(&args[0], PatternTransformArg::List(values) if values.len() == 7));
        assert!(
            matches!(&args[2], PatternTransformArg::Float(value) if (*value - 0.75).abs() < f64::EPSILON)
        );
    }
}
