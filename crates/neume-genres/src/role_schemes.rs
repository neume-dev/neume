//! Named ensemble-role schemes sourced from the interaction/rhythm recipes.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_cat::instances::ensemble_operad::EnsembleOp;
use neume_core::{CycleForm, StrokeClass};
use neume_pattern_transform::{PatternTransformArg, RoleRule, RoleScheme, RoleSpec};

/// Named complementary-role registry.
pub static ROLE_SCHEMES: LazyLock<HashMap<&'static str, RoleScheme>> = LazyLock::new(|| {
    let cycle = || {
        CycleForm::new(
            120,
            vec![4, 4],
            0,
            vec![StrokeClass::Anchor, StrokeClass::Stressed],
        )
        .expect("built-in eight-pulse role cycle is valid")
    };
    let mut registry = HashMap::new();
    registry.insert(
        "kotekan_polos_sangsih",
        RoleScheme {
            cycle: cycle(),
            roles: vec![
                complement("polos", &[0, 2, 4, 6]),
                complement("sangsih", &[1, 3, 5, 7]),
            ],
        },
    );
    registry.insert(
        "kotekan_empat",
        RoleScheme {
            cycle: cycle(),
            roles: vec![
                complement("polos_a", &[0, 4]),
                complement("sangsih_a", &[1, 5]),
                complement("polos_b", &[2, 6]),
                complement("sangsih_b", &[3, 7]),
            ],
        },
    );
    registry.insert(
        "hocket",
        RoleScheme {
            cycle: cycle(),
            roles: vec![
                complement("hocket_a", &[0, 2, 4, 6]),
                complement("hocket_b", &[1, 3, 5, 7]),
            ],
        },
    );
    registry.insert(
        "call_response",
        RoleScheme {
            cycle: cycle(),
            roles: vec![
                complement("call", &[0, 1, 2, 3]),
                RoleSpec {
                    name: "response".to_owned(),
                    phases: vec![4, 5, 6, 7],
                    // `delay_beats = 2.0` at quarter-note resolution is four
                    // of this scheme's eighth-note pulses.
                    rule: RoleRule::Answer {
                        delay_phases: 4,
                        transform: Box::new(RoleRule::NeighborPitch { degree_steps: 0 }),
                    },
                },
            ],
        },
    );
    registry
});

/// Look up a named role scheme.
#[must_use]
pub fn role_scheme(name: &str) -> Option<&'static RoleScheme> {
    ROLE_SCHEMES.get(name)
}

/// Lift a named role scheme into the certified ensemble operad.
///
/// The returned operation has one open input per role, in registry order.
#[must_use]
pub fn role_scheme_operation(name: &str) -> Option<EnsembleOp> {
    let scheme = role_scheme(name)?;
    EnsembleOp::scheme(name, scheme.roles.iter().map(|role| role.name.clone())).ok()
}

/// Expand one registered role to the mechanism-only `role` transform contract.
#[must_use]
pub fn role_transform_args(
    scheme: &RoleScheme,
    role_name: &str,
) -> Option<Vec<PatternTransformArg>> {
    let role = scheme.roles.iter().find(|role| role.name == role_name)?;
    Some(vec![
        PatternTransformArg::Symbol(role.name.clone()),
        PatternTransformArg::List(
            role.phases
                .iter()
                .copied()
                .map(PatternTransformArg::UInt)
                .collect(),
        ),
        encode_role_rule(&role.rule)?,
    ])
}

fn encode_role_rule(rule: &RoleRule) -> Option<PatternTransformArg> {
    match rule {
        RoleRule::ComplementPhases => Some(PatternTransformArg::Tuple(vec![
            PatternTransformArg::Symbol("complement".to_owned()),
        ])),
        RoleRule::OffsetCopy { phase_offset } => Some(PatternTransformArg::Tuple(vec![
            PatternTransformArg::Symbol("offset".to_owned()),
            PatternTransformArg::Int(i32::try_from(*phase_offset).ok()?),
        ])),
        RoleRule::NeighborPitch { degree_steps } => Some(PatternTransformArg::Tuple(vec![
            PatternTransformArg::Symbol("neighbor".to_owned()),
            PatternTransformArg::Int(*degree_steps),
        ])),
        RoleRule::Answer {
            delay_phases,
            transform,
        } => Some(PatternTransformArg::Tuple(vec![
            PatternTransformArg::Symbol("answer".to_owned()),
            PatternTransformArg::UInt(*delay_phases),
            encode_role_rule(transform)?,
        ])),
    }
}

fn complement(name: &str, phases: &[u32]) -> RoleSpec {
    RoleSpec {
        name: name.to_owned(),
        phases: phases.to_vec(),
        rule: RoleRule::ComplementPhases,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use neume_core::{MidiEvent, Pattern};
    use neume_pattern_transform::derive_roles;

    use super::*;

    fn full_figure() -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..8).map(|phase| MidiEvent::new(phase * 120, 60, 60 + phase as u8, 90, 0).unwrap()),
            "figure",
        )
    }

    #[test]
    fn all_seeded_schemes_have_valid_phase_partitions() {
        assert_eq!(ROLE_SCHEMES.len(), 4);
        for scheme in ROLE_SCHEMES.values() {
            for role in &scheme.roles {
                assert!(
                    role.phases
                        .iter()
                        .all(|phase| *phase < scheme.cycle.pulse_count())
                );
            }
        }
    }

    #[test]
    fn polos_and_sangsih_are_named_complements() {
        let scheme = role_scheme("kotekan_polos_sangsih").unwrap();
        let roles = derive_roles(&full_figure(), scheme);
        assert_eq!(
            roles
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            vec!["polos", "sangsih"]
        );
        let phases = roles
            .iter()
            .map(|(_, pattern)| {
                pattern
                    .events()
                    .iter()
                    .map(|event| scheme.cycle.phase_of(event.start_tick()))
                    .collect::<BTreeSet<_>>()
            })
            .collect::<Vec<_>>();
        assert!(phases[0].is_disjoint(&phases[1]));
        assert_eq!(
            phases[0].union(&phases[1]).copied().collect::<Vec<_>>(),
            (0..8).collect::<Vec<_>>()
        );
    }

    #[test]
    fn empat_direct_partition_equals_nested_two_by_two_partition() {
        let direct = derive_roles(&full_figure(), role_scheme("kotekan_empat").unwrap());
        let parent = derive_roles(
            &full_figure(),
            role_scheme("kotekan_polos_sangsih").unwrap(),
        );
        let cycle = role_scheme("kotekan_empat").unwrap().cycle.clone();
        let even_split = RoleScheme {
            cycle: cycle.clone(),
            roles: vec![
                complement("polos_a", &[0, 4]),
                complement("polos_b", &[2, 6]),
            ],
        };
        let odd_split = RoleScheme {
            cycle,
            roles: vec![
                complement("sangsih_a", &[1, 5]),
                complement("sangsih_b", &[3, 7]),
            ],
        };
        let nested = derive_roles(&parent[0].1, &even_split)
            .into_iter()
            .chain(derive_roles(&parent[1].1, &odd_split))
            .collect::<HashMap<_, _>>();
        for (name, pattern) in direct {
            assert_eq!(nested[&name], pattern);
        }
    }

    #[test]
    fn role_transform_arguments_preserve_sangsih_offset_partition() {
        let scheme = role_scheme("kotekan_polos_sangsih").unwrap();
        let args = role_transform_args(scheme, "sangsih").unwrap();
        assert!(matches!(&args[0], PatternTransformArg::Symbol(name) if name == "sangsih"));
        assert!(
            matches!(&args[1], PatternTransformArg::List(phases) if phases == &vec![
                PatternTransformArg::UInt(1),
                PatternTransformArg::UInt(3),
                PatternTransformArg::UInt(5),
                PatternTransformArg::UInt(7)
            ])
        );
    }

    #[test]
    fn role_transform_arguments_preserve_nested_answer_transform() {
        let args = role_transform_args(role_scheme("call_response").unwrap(), "response").unwrap();
        assert!(matches!(
            &args[2],
            PatternTransformArg::Tuple(fields)
                if matches!(&fields[..], [
                    PatternTransformArg::Symbol(answer),
                    PatternTransformArg::UInt(4),
                    PatternTransformArg::Tuple(inner)
                ] if answer == "answer"
                    && matches!(&inner[..], [
                        PatternTransformArg::Symbol(neighbor),
                        PatternTransformArg::Int(0)
                    ] if neighbor == "neighbor"))
        ));
    }

    #[test]
    fn every_role_scheme_lifts_to_an_operad_operation() {
        for (name, scheme) in ROLE_SCHEMES.iter() {
            let operation = role_scheme_operation(name).expect("registry roles are unique");
            assert_eq!(operation.arity(), scheme.roles.len());
            assert_eq!(
                operation.role_paths(),
                scheme
                    .roles
                    .iter()
                    .map(|role| role.name.clone())
                    .collect::<Vec<_>>()
            );
        }
    }
}
