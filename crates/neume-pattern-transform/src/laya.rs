//! Cycle-anchored density and paired-tempo transformations.

use neume_core::{CycleForm, Ease, Event, MidiEvent, Pattern, TempoDirective, Ticks};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Which musical quantity remains fixed while the density level changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelMode {
    /// Keep the cycle duration fixed and elaborate events within it.
    FixedCycle,
    /// Keep the elaborating pattern fixed and scale tempo instead.
    FixedElaboration,
}

/// Apply a positive rational density level inside each cycle.
///
/// The source cycle is contracted by `den / num` and tiled until the fixed
/// output-cycle boundary. This realizes non-integer ratios such as `3 / 2`
/// without rounding the action up to an integer number of copies. The first
/// tile's anchor event remains exactly on the cycle anchor.
#[must_use]
pub fn density_level(
    pattern: &Pattern<MidiEvent>,
    cycle: &CycleForm,
    num: u32,
    den: u32,
    mode: LevelMode,
) -> Pattern<MidiEvent> {
    if num == 0 || den == 0 || mode == LevelMode::FixedElaboration {
        return pattern.clone();
    }
    let cycle_ticks = cycle.cycle_ticks();
    let anchor = Ticks::from(cycle.anchor()) * cycle.pulse_ticks();
    let tile_ticks = cycle_ticks
        .saturating_mul(Ticks::from(den))
        .checked_div(Ticks::from(num))
        .unwrap_or(0)
        .max(1);
    let mut events = Vec::with_capacity(
        pattern
            .events()
            .len()
            .saturating_mul(usize::try_from(num.div_ceil(den)).unwrap_or(1)),
    );
    for event in pattern.events() {
        let cycle_index = event.start_tick().div_euclid(cycle_ticks);
        let cycle_start = cycle_index * cycle_ticks;
        let local = (event.start_tick() - cycle_start - anchor).rem_euclid(cycle_ticks);
        let scaled_local = local.saturating_mul(Ticks::from(den)) / Ticks::from(num);
        let duration =
            (event.duration_ticks().saturating_mul(Ticks::from(den)) / Ticks::from(num)).max(1);
        let mut copy_offset = 0;
        while scaled_local.saturating_add(copy_offset) < cycle_ticks {
            let start = cycle_start + (anchor + scaled_local + copy_offset).rem_euclid(cycle_ticks);
            events.push(event.with_timing(start, duration));
            copy_offset = copy_offset.saturating_add(tile_ticks);
        }
    }
    Pattern::from_events(events, pattern.name.clone())
}

/// Tempo half of a fixed-elaboration density change.
#[must_use]
pub fn irama_directive(level: u32) -> Option<TempoDirective> {
    TempoDirective::new(f64::from(level), Ease::Hold)
}

/// Registry transform `laya(num, den?)`.
pub struct Laya;

impl PatternTransform for Laya {
    fn name(&self) -> &'static str {
        "laya"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let num = positive_u32(args, 0, self.name())?;
        let den = optional_positive_u32(args, 1, 1, self.name())?;
        Ok((
            density_level(pattern, &context.cycle, num, den, LevelMode::FixedCycle),
            context.span,
        ))
    }
}

/// Registry transform `irama(level)`.
///
/// The scheduler records the paired [`TempoDirective`]; the transform preserves
/// the elaborating event stream.
pub struct Irama;

impl PatternTransform for Irama {
    fn name(&self) -> &'static str {
        "irama"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let _ = positive_u32(args, 0, self.name())?;
        Ok((pattern.clone(), context.span))
    }
}

fn positive_u32(
    args: &[PatternTransformArg],
    index: usize,
    transform: &str,
) -> Result<u32, PatternTransformError> {
    match args.get(index) {
        Some(PatternTransformArg::UInt(value)) if *value > 0 => Ok(*value),
        Some(PatternTransformArg::Int(value)) if *value > 0 => Ok(*value as u32),
        _ => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: index,
            message: "expected a positive integer".to_owned(),
        }),
    }
}

fn optional_positive_u32(
    args: &[PatternTransformArg],
    index: usize,
    default: u32,
    transform: &str,
) -> Result<u32, PatternTransformError> {
    if args.get(index).is_none() {
        Ok(default)
    } else {
        positive_u32(args, index, transform)
    }
}

#[cfg(test)]
mod tests {
    use neume_core::{MidiEvent, StrokeClass};

    use super::*;

    fn cycle() -> CycleForm {
        CycleForm::new(120, vec![4], 0, vec![StrokeClass::Anchor]).unwrap()
    }

    fn source() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [
                MidiEvent::new(0, 120, 60, 100, 0).unwrap(),
                MidiEvent::new(240, 120, 64, 100, 0).unwrap(),
            ],
            "source",
        )
    }

    #[test]
    fn fixed_cycle_double_density_preserves_anchor() {
        let output = density_level(&source(), &cycle(), 2, 1, LevelMode::FixedCycle);
        assert_eq!(output.events().len(), 4);
        assert!(output.events().iter().any(|event| event.start_tick() == 0));
        assert_eq!(
            output
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![0, 120, 240, 360]
        );
    }

    #[test]
    fn anchor_is_preserved_across_integer_levels() {
        for level in [2, 3] {
            let output = density_level(&source(), &cycle(), level, 1, LevelMode::FixedCycle);
            assert!(output.events().iter().any(|event| event.start_tick() == 0));
        }
    }

    #[test]
    fn rational_levels_realize_exact_cycle_density_without_integer_rounding() {
        let three_over_two = density_level(&source(), &cycle(), 3, 2, LevelMode::FixedCycle);
        assert_eq!(
            three_over_two
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, 160, 320]
        );
        let one_over_two = density_level(&source(), &cycle(), 1, 2, LevelMode::FixedCycle);
        assert_eq!(one_over_two.events().len(), 1);
        assert_eq!(one_over_two.events()[0].start_tick(), 0);
    }

    #[test]
    fn nonzero_cycle_anchor_remains_pointed_under_rational_action() {
        let pointed = CycleForm::new(120, vec![4], 2, vec![StrokeClass::Anchor]).unwrap();
        let source =
            Pattern::from_events([MidiEvent::new(240, 120, 60, 100, 0).unwrap()], "pointed");
        let output = density_level(&source, &pointed, 3, 2, LevelMode::FixedCycle);
        assert!(
            output
                .events()
                .iter()
                .any(|event| event.start_tick() == 240)
        );
        assert!(
            output
                .events()
                .iter()
                .all(|event| event.start_tick() < pointed.cycle_ticks())
        );
    }

    #[test]
    fn fixed_elaboration_is_unchanged_and_emits_tempo_factor() {
        assert_eq!(
            density_level(&source(), &cycle(), 2, 1, LevelMode::FixedElaboration),
            source()
        );
        assert!((irama_directive(2).unwrap().factor - 2.0).abs() <= f64::EPSILON);
    }
}
