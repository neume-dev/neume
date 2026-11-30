//! Complementary ensemble-role derivation over pointed cycles.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::ticks::Ticks;
use neume_core::{CycleForm, Event, MidiEvent, Pattern};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Derivation attached to one ensemble role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleRule {
    /// Restrict to the role's phases, filling an absent target phase from the
    /// nearest preceding source event in the same cycle.
    ComplementPhases,
    /// Copy the source with a cyclic phase displacement.
    OffsetCopy {
        /// Signed displacement in cycle pulses.
        phase_offset: i64,
    },
    /// Move every pitch by a directed number of modal degrees.
    NeighborPitch {
        /// Positive values ascend and negative values descend.
        degree_steps: i32,
    },
    /// Delay a recursively transformed answer.
    Answer {
        /// Delay in cycle pulses.
        delay_phases: u32,
        /// Derivation performed before the delay.
        transform: Box<RoleRule>,
    },
}

/// One named role in an ensemble scheme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleSpec {
    /// Stable role name.
    pub name: String,
    /// Phases owned by the role.
    pub phases: Vec<u32>,
    /// Rule used to derive this role from the source.
    pub rule: RoleRule,
}

/// Cycle and its named ensemble roles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleScheme {
    /// Authoritative phase arithmetic.
    pub cycle: CycleForm,
    /// Roles emitted in registry order.
    pub roles: Vec<RoleSpec>,
}

/// Seam for GEN-05's directed [`ModalFrame`](https://en.wikipedia.org/wiki/Mode_(music)).
///
/// Interlock remains fully functional before modal frames are installed by
/// using [`ChromaticNeighbor`]. A modal-frame adapter only needs to implement
/// this trait and call [`derive_roles_with_neighbor`].
pub trait ModalNeighborResolver {
    /// Move `pitch` by `degree_steps` in the active directed frame.
    fn neighbor(&self, pitch: u8, degree_steps: i32) -> u8;
}

/// Chromatic fallback used when no modal frame is in scope.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChromaticNeighbor;

impl ModalNeighborResolver for ChromaticNeighbor {
    fn neighbor(&self, pitch: u8, degree_steps: i32) -> u8 {
        i32::from(pitch).saturating_add(degree_steps).clamp(0, 127) as u8
    }
}

/// Derive every role using the documented chromatic fallback.
#[must_use]
pub fn derive_roles(
    pattern: &Pattern<MidiEvent>,
    scheme: &RoleScheme,
) -> Vec<(String, Pattern<MidiEvent>)> {
    derive_roles_with_neighbor(pattern, scheme, &ChromaticNeighbor)
}

/// Derive every role with an explicit modal-neighbor resolver.
#[must_use]
pub fn derive_roles_with_neighbor(
    pattern: &Pattern<MidiEvent>,
    scheme: &RoleScheme,
    neighbor: &dyn ModalNeighborResolver,
) -> Vec<(String, Pattern<MidiEvent>)> {
    scheme
        .roles
        .iter()
        .map(|role| {
            let pattern = apply_rule(pattern, &scheme.cycle, role, &role.rule, neighbor);
            (role.name.clone(), pattern)
        })
        .collect()
}

fn apply_rule(
    pattern: &Pattern<MidiEvent>,
    cycle: &CycleForm,
    role_spec: &RoleSpec,
    derivation: &RoleRule,
    neighbor: &dyn ModalNeighborResolver,
) -> Pattern<MidiEvent> {
    match derivation {
        RoleRule::ComplementPhases => complement(pattern, cycle, role_spec, neighbor),
        RoleRule::OffsetCopy { phase_offset } => cyclic_shift(pattern, cycle, *phase_offset),
        RoleRule::NeighborPitch { degree_steps } => {
            pattern.map(|event| event.with_pitch(neighbor.neighbor(event.pitch(), *degree_steps)))
        }
        RoleRule::Answer {
            delay_phases,
            transform,
        } => {
            let transformed = apply_rule(pattern, cycle, role_spec, transform, neighbor);
            cyclic_shift(&transformed, cycle, i64::from(*delay_phases))
        }
    }
}

fn complement(
    pattern: &Pattern<MidiEvent>,
    cycle: &CycleForm,
    role: &RoleSpec,
    neighbor: &dyn ModalNeighborResolver,
) -> Pattern<MidiEvent> {
    let pulse_count = cycle.pulse_count();
    let phases = role
        .phases
        .iter()
        .map(|phase| phase % pulse_count)
        .collect::<BTreeSet<_>>();
    let cycle_ticks = cycle.cycle_ticks();
    let by_cycle = pattern.events().iter().fold(
        BTreeMap::<Ticks, Vec<&MidiEvent>>::new(),
        |mut grouped, event| {
            grouped
                .entry(event.start_tick().div_euclid(cycle_ticks))
                .or_default()
                .push(event);
            grouped
        },
    );
    let mut events = Vec::new();
    for (cycle_index, source) in by_cycle {
        for phase in &phases {
            let target = cycle_index * cycle_ticks + Ticks::from(*phase) * cycle.pulse_ticks();
            let exact = source
                .iter()
                .find(|event| cycle.phase_of(event.start_tick()) == *phase);
            if let Some(event) = exact {
                events.push(**event);
                continue;
            }
            let template = source.iter().min_by_key(|event| {
                let source_phase = cycle.phase_of(event.start_tick());
                (phase + pulse_count - source_phase) % pulse_count
            });
            if let Some(template) = template {
                let pitch = neighbor.neighbor(template.pitch(), 1);
                events.push(
                    MidiEvent::new(
                        target,
                        template.duration_ticks().min(cycle.pulse_ticks()),
                        pitch,
                        template.velocity(),
                        template.channel(),
                    )
                    .expect("a valid source event remains valid after bounded retiming"),
                );
            }
        }
    }
    Pattern::from_events(events, role.name.clone())
}

fn cyclic_shift(
    pattern: &Pattern<MidiEvent>,
    cycle: &CycleForm,
    phase_offset: i64,
) -> Pattern<MidiEvent> {
    let cycle_ticks = cycle.cycle_ticks();
    let delta = phase_offset.saturating_mul(cycle.pulse_ticks());
    pattern.map(|event| {
        let cycle_index = event.start_tick().div_euclid(cycle_ticks);
        let in_cycle = event.start_tick().rem_euclid(cycle_ticks);
        let shifted = (in_cycle + delta).rem_euclid(cycle_ticks);
        event.with_timing(cycle_index * cycle_ticks + shifted, event.duration_ticks())
    })
}

/// Single-role extraction transform.
///
/// The scheduler resolves the active named scheme and expands a call to
/// `role(:name)` into `(name, phases, rule)`. Keeping resolution
/// upstream avoids a `neume-transform -> neume-genres` dependency cycle.
pub struct Role;

impl PatternTransform for Role {
    fn name(&self) -> &'static str {
        "role"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        if args.len() != 3 {
            return Err(bad_arg(
                args.len(),
                "expected exactly role(name, phases, rule)",
            ));
        }
        let name = symbol(args.first())
            .ok_or_else(|| bad_arg(0, "expected a role name symbol"))?
            .to_owned();
        let phases = parse_phases(args.get(1), ctx.cycle.pulse_count())?;
        let rule = parse_rule(args.get(2).ok_or_else(|| bad_arg(2, "missing role rule"))?)?;
        let scheme = RoleScheme {
            cycle: ctx.cycle.clone(),
            roles: vec![RoleSpec { name, phases, rule }],
        };
        let (_, result) = derive_roles(pattern, &scheme)
            .into_iter()
            .next()
            .expect("one role was supplied");
        Ok((result, ctx.span))
    }
}

fn parse_rule(argument: &PatternTransformArg) -> Result<RoleRule, PatternTransformError> {
    if let Some(tag) = symbol(Some(argument)) {
        return match tag {
            "complement" => Ok(RoleRule::ComplementPhases),
            _ => Err(bad_arg(
                2,
                format!("rule `{tag}` requires its parameters in a tuple"),
            )),
        };
    }
    let PatternTransformArg::Tuple(fields) = argument else {
        return Err(bad_arg(2, "expected a role rule symbol or tuple"));
    };
    let tag =
        symbol(fields.first()).ok_or_else(|| bad_arg(2, "role rule tuple needs a symbol tag"))?;
    match tag {
        "complement" if fields.len() == 1 => Ok(RoleRule::ComplementPhases),
        "offset" if fields.len() == 2 => {
            let amount = signed(&fields[1])
                .ok_or_else(|| bad_arg(2, "offset rule needs a signed phase count"))?;
            Ok(RoleRule::OffsetCopy {
                phase_offset: i64::from(amount),
            })
        }
        "neighbor" if fields.len() == 2 => {
            let steps = signed(&fields[1])
                .ok_or_else(|| bad_arg(2, "neighbor rule needs a signed degree count"))?;
            Ok(RoleRule::NeighborPitch {
                degree_steps: steps,
            })
        }
        "answer" if fields.len() == 3 => {
            let delay_phases = unsigned(&fields[1])
                .ok_or_else(|| bad_arg(2, "answer rule needs a non-negative delay"))?;
            Ok(RoleRule::Answer {
                delay_phases,
                transform: Box::new(parse_rule(&fields[2])?),
            })
        }
        _ => Err(bad_arg(2, format!("malformed role rule `{tag}`"))),
    }
}

fn parse_phases(
    argument: Option<&PatternTransformArg>,
    pulse_count: u32,
) -> Result<Vec<u32>, PatternTransformError> {
    let PatternTransformArg::List(values) =
        argument.ok_or_else(|| bad_arg(1, "missing phase list"))?
    else {
        return Err(bad_arg(1, "expected a list of phases"));
    };
    let mut phases = Vec::with_capacity(values.len());
    for value in values {
        let Some(phase) = unsigned(value) else {
            return Err(bad_arg(1, "every phase must be a non-negative integer"));
        };
        if phase >= pulse_count {
            return Err(bad_arg(
                1,
                format!("phase {phase} is outside {pulse_count}-pulse cycle"),
            ));
        }
        phases.push(phase);
    }
    Ok(phases)
}

fn symbol(argument: Option<&PatternTransformArg>) -> Option<&str> {
    match argument {
        Some(PatternTransformArg::Symbol(value) | PatternTransformArg::Str(value)) => Some(value),
        _ => None,
    }
}

fn signed(argument: &PatternTransformArg) -> Option<i32> {
    match argument {
        PatternTransformArg::Int(value) => Some(*value),
        PatternTransformArg::UInt(value) => i32::try_from(*value).ok(),
        _ => None,
    }
}

fn unsigned(argument: &PatternTransformArg) -> Option<u32> {
    match argument {
        PatternTransformArg::UInt(value) => Some(*value),
        PatternTransformArg::Int(value) => u32::try_from(*value).ok(),
        _ => None,
    }
}

fn bad_arg(position: usize, message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::BadArg {
        transform: "role".to_owned(),
        position,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use neume_core::StrokeClass;
    use neume_core::ticks::PPQ;
    use neume_stoch::SeedPath;

    use super::*;

    fn cycle() -> CycleForm {
        CycleForm::new(
            120,
            vec![4, 4],
            0,
            vec![StrokeClass::Anchor, StrokeClass::Stressed],
        )
        .unwrap()
    }

    fn sparse_figure() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [0, 2, 4, 6].map(|phase| MidiEvent::new(phase * 120, 60, 60, 90, 0).unwrap()),
            "figure",
        )
    }

    #[test]
    fn complement_roles_are_disjoint_and_cover_cycle() {
        let scheme = RoleScheme {
            cycle: cycle(),
            roles: vec![
                RoleSpec {
                    name: "polos".to_owned(),
                    phases: vec![0, 2, 4, 6],
                    rule: RoleRule::ComplementPhases,
                },
                RoleSpec {
                    name: "sangsih".to_owned(),
                    phases: vec![1, 3, 5, 7],
                    rule: RoleRule::ComplementPhases,
                },
            ],
        };
        let roles = derive_roles(&sparse_figure(), &scheme);
        let phase_sets = roles
            .iter()
            .map(|(_, pattern)| {
                pattern
                    .events()
                    .iter()
                    .map(|event| scheme.cycle.phase_of(event.start_tick()))
                    .collect::<BTreeSet<_>>()
            })
            .collect::<Vec<_>>();
        assert!(phase_sets[0].is_disjoint(&phase_sets[1]));
        assert_eq!(
            phase_sets[0]
                .union(&phase_sets[1])
                .copied()
                .collect::<Vec<_>>(),
            (0..8).collect::<Vec<_>>()
        );
        assert!(roles[1].1.events().iter().all(|event| event.pitch() == 61));
    }

    #[test]
    fn nested_answers_apply_inner_transform_before_delay() {
        let scheme = RoleScheme {
            cycle: cycle(),
            roles: vec![RoleSpec {
                name: "answer".to_owned(),
                phases: vec![],
                rule: RoleRule::Answer {
                    delay_phases: 2,
                    transform: Box::new(RoleRule::NeighborPitch { degree_steps: 7 }),
                },
            }],
        };
        let result = &derive_roles(&sparse_figure(), &scheme)[0].1;
        assert!(
            result
                .events()
                .iter()
                .any(|event| { event.start_tick() == 240 && event.pitch() == 67 })
        );
        assert!(result.events().iter().all(|event| event.pitch() == 67));
    }

    #[test]
    fn default_registry_executes_expanded_role_call() {
        let cycle = cycle();
        let ctx = PatternTransformContext {
            span: cycle.cycle_ticks(),
            cycle,
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "sangsih".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
        };
        let args = [
            PatternTransformArg::Symbol("sangsih".to_owned()),
            PatternTransformArg::List(vec![
                PatternTransformArg::UInt(1),
                PatternTransformArg::UInt(3),
                PatternTransformArg::UInt(5),
                PatternTransformArg::UInt(7),
            ]),
            PatternTransformArg::Symbol("complement".to_owned()),
        ];
        let (result, _) = crate::default_registry()
            .apply("role", &sparse_figure(), &args, &ctx)
            .unwrap();
        assert_eq!(
            result
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![120, 360, 600, 840]
        );
    }

    #[test]
    fn registered_role_decodes_nested_answer_rule() {
        let cycle = cycle();
        let ctx = PatternTransformContext {
            span: cycle.cycle_ticks(),
            cycle,
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "answer".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
        };
        let args = [
            PatternTransformArg::Symbol("answer".to_owned()),
            PatternTransformArg::List(vec![]),
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::Symbol("answer".to_owned()),
                PatternTransformArg::UInt(2),
                PatternTransformArg::Tuple(vec![
                    PatternTransformArg::Symbol("neighbor".to_owned()),
                    PatternTransformArg::Int(7),
                ]),
            ]),
        ];
        let (result, _) = crate::default_registry()
            .apply("role", &sparse_figure(), &args, &ctx)
            .unwrap();
        assert!(
            result
                .events()
                .iter()
                .any(|event| event.start_tick() == 240 && event.pitch() == 67)
        );
    }

    #[test]
    fn registered_role_rejects_detached_rule_parameter() {
        let cycle = cycle();
        let ctx = PatternTransformContext {
            span: cycle.cycle_ticks(),
            cycle,
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "answer".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
        };
        let args = [
            PatternTransformArg::Symbol("answer".to_owned()),
            PatternTransformArg::List(vec![]),
            PatternTransformArg::Symbol("answer".to_owned()),
            PatternTransformArg::UInt(2),
        ];
        let error = crate::default_registry()
            .apply("role", &sparse_figure(), &args, &ctx)
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("exactly role(name, phases, rule)")
        );
    }
}
