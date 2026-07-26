//! Single-voice finite-domain solving transform.

use neume_core::{MidiEvent, Pattern, RhythmicContext, Ticks};
use neume_solve::{
    ConstraintInstance, FieldKind, PatternTemplate, ScoreCsp, Slot, SlotValue, VarId, VarSpec,
    VoiceTemplate,
};

use crate::registry::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

struct PatternRhythm {
    beat_ticks: Ticks,
}

impl RhythmicContext for PatternRhythm {
    fn name(&self) -> &str {
        "solve-transform-grid"
    }

    fn strong_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        if start_tick < end_tick {
            vec![start_tick]
        } else {
            Vec::new()
        }
    }

    fn weak_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
        let step = self.beat_ticks.max(1);
        let mut tick = start_tick.saturating_add(step);
        let mut positions = Vec::new();
        while tick < end_tick {
            positions.push(tick);
            tick = tick.saturating_add(step);
        }
        positions
    }

    fn metric_weight(&self, tick: Ticks) -> f64 {
        if tick.rem_euclid(self.beat_ticks.max(1)) == 0 {
            1.0
        } else {
            0.5
        }
    }
}

/// Reassign one voice's pitches through the finite-domain score solver.
///
/// `solve()` preserves every event's onset, duration, velocity, and channel.
/// `solve(:all_different)` additionally requires distinct pitch classes.
pub struct Solve;

impl PatternTransform for Solve {
    fn name(&self) -> &str {
        "solve"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        if pattern.is_empty() {
            return Ok((pattern.clone(), context.span));
        }
        if pattern.len() > 8 {
            return Err(PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: format!(
                    "single-voice solve supports at most 8 events, got {}",
                    pattern.len()
                ),
            });
        }
        let all_different = match args {
            [] => false,
            [PatternTransformArg::Symbol(name)] if name == "all_different" => true,
            _ => {
                return Err(PatternTransformError::BadArg {
                    transform: self.name().to_owned(),
                    position: 0,
                    message: "expected optional `:all_different`".to_owned(),
                });
            }
        };
        let harmonic = context.harmonic_context.as_deref().ok_or_else(|| {
            PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: "a harmonic context is required".to_owned(),
            }
        })?;

        let mut duration_table = Vec::new();
        let slots = pattern
            .events()
            .iter()
            .enumerate()
            .map(|(index, event)| {
                let duration_index = duration_table
                    .iter()
                    .position(|duration| *duration == event.duration_ticks())
                    .unwrap_or_else(|| {
                        duration_table.push(event.duration_ticks().max(1));
                        duration_table.len() - 1
                    });
                Slot::new(
                    event.start_tick(),
                    SlotValue::Var(VarId(index)),
                    SlotValue::Fixed(duration_index as u16),
                    SlotValue::Fixed(u16::from(event.velocity())),
                )
            })
            .collect();
        let vars = pattern
            .events()
            .iter()
            .enumerate()
            .map(|(index, event)| {
                let low = event.pitch().saturating_sub(6);
                let high = event.pitch().saturating_add(6).min(127);
                VarSpec::new(
                    VarId(index),
                    FieldKind::Pitch,
                    u16::from(low)..=u16::from(high),
                )
            })
            .collect();
        let mut voice = VoiceTemplate::new(context.voice_name.clone(), slots);
        voice.channel = pattern.events()[0].channel();
        let template = PatternTemplate::new(
            context.voice_name.clone(),
            vec![voice],
            vars,
            duration_table,
        );
        let rhythm = PatternRhythm {
            beat_ticks: Ticks::from(context.ppq),
        };
        let mut csp = ScoreCsp::from_template(&template, harmonic, &rhythm).map_err(|error| {
            PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: error.to_string(),
            }
        })?;
        if all_different {
            csp.post(ConstraintInstance::AllDifferent {
                vars: (0..pattern.len()).map(VarId).collect(),
                pitch_classes_12: true,
            })
            .map_err(|error| PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: error.to_string(),
            })?;
        }
        let solutions = csp.solve().collect::<Vec<_>>();
        let assignment = solutions
            .get((context.stochastic_seed(self.name(), None) as usize) % solutions.len().max(1))
            .ok_or_else(|| PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: "constraints are inconsistent".to_owned(),
            })?;
        if !csp.certify(assignment).is_empty() {
            return Err(PatternTransformError::Inapplicable {
                transform: self.name().to_owned(),
                message: "solver returned an uncertified assignment".to_owned(),
            });
        }
        Ok((csp.realize(assignment), context.span))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_core::ticks::{BAR, Meter, PPQ, QUARTER};
    use neume_core::{HarmonicContext, MidiEvent, Pattern, TickRange};
    use neume_stoch::SeedPath;

    use super::*;

    struct CMajor;

    impl HarmonicContext for CMajor {
        fn name(&self) -> &str {
            "C major"
        }

        fn pitch_classes_at(&self, _: Ticks) -> Vec<u8> {
            vec![0, 2, 4, 5, 7, 9, 11]
        }

        fn root_at(&self, _: Ticks) -> u8 {
            0
        }
    }

    #[test]
    fn solve_transform_preserves_shape_and_certifies_distinct_field_pitches() {
        let pattern = Pattern::from_events(
            (0..4).map(|index| MidiEvent::new(index * QUARTER, QUARTER, 60, 100, 2).unwrap()),
            "line",
        );
        let context = PatternTransformContext {
            span: BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 2,
            voice_name: "line".to_owned(),
            seed_path: SeedPath::root(7),
            seed_occurrence: 0,
            seed_override: Some(3),
            harmonic_context: Some(Arc::new(CMajor)),
        };
        let (solved, span) = Solve
            .apply(
                &pattern,
                &[PatternTransformArg::Symbol("all_different".to_owned())],
                &context,
            )
            .unwrap();
        assert_eq!(span, BAR);
        assert_eq!(
            solved
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, QUARTER, 2 * QUARTER, 3 * QUARTER]
        );
        let pitches = solved
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>();
        assert!(pitches.iter().all(|pitch| CMajor.is_chord_tone(*pitch, 0)));
        let pitch_classes = pitches
            .iter()
            .map(|pitch| pitch % 12)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(pitch_classes.len(), 4);
        assert_eq!(solved.events()[0].channel(), 2);
        assert_eq!(TickRange::new(0, BAR).length(), span);
    }
}
