//! Directed modal quantization and degree-constrained melodic walks.
//!
//! This module deliberately depends on a view trait instead of the genre
//! registry. The scheduler resolves a named frame and appends its degree data
//! to the transform arguments, preserving the existing `neume-transform -> neume-genres`
//! dependency boundary.

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Local melodic direction used to select a frame carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalDirection {
    /// Use the frame's ascending degrees.
    Ascending,
    /// Use the frame's descending degrees.
    Descending,
}

/// Read-only seam implemented by a directed modal frame.
///
/// Degree indices live in one period of the associated tuning. A MIDI-shaped
/// key is interpreted as a repeating tuning-degree index, matching
/// `TuningTable::key_to_hz`.
pub trait ModalFrameView {
    /// Stable registry name.
    fn frame_name(&self) -> &str;

    /// Number of tuning degrees in one period.
    fn degree_count(&self) -> u32;

    /// Admissible ascending degrees in `[0, degree_count)`.
    fn ascent_degrees(&self) -> &[u32];

    /// Admissible descending degrees in `[0, degree_count)`.
    fn descent_degrees(&self) -> &[u32];

    /// Select the carrier for one direction.
    fn degrees(&self, direction: ModalDirection) -> &[u32] {
        match direction {
            ModalDirection::Ascending => self.ascent_degrees(),
            ModalDirection::Descending => self.descent_degrees(),
        }
    }
}

/// Quantize every pitch to the nearest degree in the direction-appropriate
/// carrier.
///
/// Direction is inferred from the source line before any pitch is changed. The
/// first event looks ahead to the first unequal pitch; subsequent events
/// compare with their predecessor. Ties snap downward, making the result fully
/// deterministic.
#[must_use]
pub fn quantize(pattern: &Pattern<MidiEvent>, frame: &impl ModalFrameView) -> Pattern<MidiEvent> {
    if pattern.is_empty() || frame.degree_count() == 0 {
        return pattern.clone();
    }
    let source = pattern.events();
    let events = source
        .iter()
        .enumerate()
        .map(|(index, event)| {
            let direction = local_direction(source, index);
            let pitch = nearest_pitch(
                event.pitch(),
                frame.degree_count(),
                frame.degrees(direction),
            );
            event.with_pitch(pitch)
        })
        .collect::<Vec<_>>();
    Pattern::from_events(events, pattern.name.clone())
}

/// Walk through the frame by directed degree steps while preserving rhythm and
/// expression.
///
/// The first pitch is quantized into the ascending carrier. Each later event
/// chooses ascent or descent from the seeded stream, then advances by `step`
/// members of that direction's carrier. At MIDI boundaries the walk rests at
/// the nearest available endpoint.
#[must_use]
pub fn mode_walk(
    pattern: &Pattern<MidiEvent>,
    frame: &impl ModalFrameView,
    step: u32,
    seed: u64,
) -> Pattern<MidiEvent> {
    if pattern.is_empty() || frame.degree_count() == 0 {
        return pattern.clone();
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut current = nearest_pitch(
        pattern.events()[0].pitch(),
        frame.degree_count(),
        frame.ascent_degrees(),
    );
    let events = pattern
        .events()
        .iter()
        .enumerate()
        .map(|(index, event)| {
            if index > 0 && step > 0 {
                let direction = if rng.random_bool(0.5) {
                    ModalDirection::Ascending
                } else {
                    ModalDirection::Descending
                };
                current = traverse_pitch(current, step, direction, frame);
            }
            event.with_pitch(current)
        })
        .collect::<Vec<_>>();
    Pattern::from_events(events, pattern.name.clone())
}

/// Move a concrete key by a number of frame degrees.
#[must_use]
pub fn traverse_pitch(
    pitch: u8,
    steps: u32,
    direction: ModalDirection,
    frame: &impl ModalFrameView,
) -> u8 {
    let admissible = admissible_midi_pitches(frame.degree_count(), frame.degrees(direction));
    if admissible.is_empty() {
        return pitch;
    }
    let current = nearest_from_candidates(pitch, &admissible);
    let position = admissible
        .binary_search(&current)
        .expect("nearest candidate belongs to the candidate carrier");
    let target = match direction {
        ModalDirection::Ascending => position.saturating_add(steps as usize),
        ModalDirection::Descending => position.saturating_sub(steps as usize),
    }
    .min(admissible.len() - 1);
    admissible[target]
}

/// Registry transform for `quantize(:frame)`.
///
/// The scheduler resolves the symbol and appends
/// `(degree_count, ascent_degrees, descent_degrees)` at argument positions
/// 1 through 3.
pub struct Quantize;

impl PatternTransform for Quantize {
    fn name(&self) -> &'static str {
        "quantize"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let frame = PackedFrame::from_args(self.name(), args)?;
        Ok((quantize(pattern, &frame), ctx.span))
    }
}

/// Registry transform for `mode_walk(:frame, step?, seed?)`.
///
/// The scheduler expands the frame exactly as for [`Quantize`], then appends
/// the optional step and seed at positions 4 and 5.
pub struct ModeWalk;

impl PatternTransform for ModeWalk {
    fn name(&self) -> &'static str {
        "mode_walk"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let frame = PackedFrame::from_args(self.name(), args)?;
        let step = args.get(4).and_then(as_u32).unwrap_or(1);
        let positional_seed = args.get(5).and_then(as_u64);
        let seed = ctx.stochastic_seed(self.name(), positional_seed);
        Ok((mode_walk(pattern, &frame, step, seed), ctx.span))
    }
}

#[derive(Clone, Debug)]
struct PackedFrame {
    name: String,
    degree_count: u32,
    ascent: Vec<u32>,
    descent: Vec<u32>,
}

impl PackedFrame {
    fn from_args(
        transform: &str,
        args: &[PatternTransformArg],
    ) -> Result<Self, PatternTransformError> {
        let name = match args.first() {
            Some(PatternTransformArg::Symbol(name) | PatternTransformArg::Str(name)) => {
                name.clone()
            }
            _ => return Err(bad_arg(transform, 0, "expected a modal-frame symbol")),
        };
        let degree_count = args
            .get(1)
            .and_then(as_u32)
            .filter(|count| *count > 0)
            .ok_or_else(|| bad_arg(transform, 1, "expected a positive tuning degree count"))?;
        let ascent = degree_list(transform, args.get(2), 2, degree_count)?;
        let descent = degree_list(transform, args.get(3), 3, degree_count)?;
        Ok(Self {
            name,
            degree_count,
            ascent,
            descent,
        })
    }
}

impl ModalFrameView for PackedFrame {
    fn frame_name(&self) -> &str {
        &self.name
    }

    fn degree_count(&self) -> u32 {
        self.degree_count
    }

    fn ascent_degrees(&self) -> &[u32] {
        &self.ascent
    }

    fn descent_degrees(&self) -> &[u32] {
        &self.descent
    }
}

fn degree_list(
    transform: &str,
    argument: Option<&PatternTransformArg>,
    position: usize,
    degree_count: u32,
) -> Result<Vec<u32>, PatternTransformError> {
    let Some(PatternTransformArg::List(items)) = argument else {
        return Err(bad_arg(transform, position, "expected a degree list"));
    };
    let mut degrees = items
        .iter()
        .map(|item| {
            as_u32(item).ok_or_else(|| bad_arg(transform, position, "degrees must be non-negative"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if degrees.is_empty() {
        return Err(bad_arg(
            transform,
            position,
            "degree list must not be empty",
        ));
    }
    if let Some(degree) = degrees
        .iter()
        .copied()
        .find(|degree| *degree >= degree_count)
    {
        return Err(bad_arg(
            transform,
            position,
            format!("degree {degree} lies outside 0..{degree_count}"),
        ));
    }
    degrees.sort_unstable();
    degrees.dedup();
    Ok(degrees)
}

fn local_direction(events: &[MidiEvent], index: usize) -> ModalDirection {
    if index == 0 {
        events
            .iter()
            .skip(1)
            .find_map(|event| compare_pitch(events[0].pitch(), event.pitch()))
            .unwrap_or(ModalDirection::Ascending)
    } else {
        compare_pitch(events[index - 1].pitch(), events[index].pitch())
            .unwrap_or(ModalDirection::Ascending)
    }
}

fn compare_pitch(previous: u8, current: u8) -> Option<ModalDirection> {
    match current.cmp(&previous) {
        core::cmp::Ordering::Greater => Some(ModalDirection::Ascending),
        core::cmp::Ordering::Less => Some(ModalDirection::Descending),
        core::cmp::Ordering::Equal => None,
    }
}

fn nearest_pitch(pitch: u8, degree_count: u32, degrees: &[u32]) -> u8 {
    nearest_from_candidates(pitch, &admissible_midi_pitches(degree_count, degrees))
}

fn nearest_from_candidates(pitch: u8, candidates: &[u8]) -> u8 {
    candidates
        .iter()
        .copied()
        .min_by_key(|candidate| {
            (
                (i16::from(*candidate) - i16::from(pitch)).unsigned_abs(),
                *candidate,
            )
        })
        .unwrap_or(pitch)
}

fn admissible_midi_pitches(degree_count: u32, degrees: &[u32]) -> Vec<u8> {
    if degree_count == 0 {
        return Vec::new();
    }
    let mut pitches = (0_u32..=127)
        .filter(|pitch| degrees.contains(&(pitch % degree_count)))
        .map(|pitch| pitch as u8)
        .collect::<Vec<_>>();
    pitches.sort_unstable();
    pitches.dedup();
    pitches
}

fn as_u32(argument: &PatternTransformArg) -> Option<u32> {
    match argument {
        PatternTransformArg::UInt(value) => Some(*value),
        PatternTransformArg::Int(value) => u32::try_from(*value).ok(),
        _ => None,
    }
}

fn as_u64(argument: &PatternTransformArg) -> Option<u64> {
    match argument {
        PatternTransformArg::UInt(value) => Some(u64::from(*value)),
        PatternTransformArg::Int(value) => u64::try_from(*value).ok(),
        _ => None,
    }
}

fn bad_arg(transform: &str, position: usize, message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::BadArg {
        transform: transform.to_owned(),
        position,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_stoch::SeedPath;

    #[derive(Clone)]
    struct TestFrame {
        ascent: Vec<u32>,
        descent: Vec<u32>,
    }

    impl ModalFrameView for TestFrame {
        fn frame_name(&self) -> &str {
            "directed"
        }

        fn degree_count(&self) -> u32 {
            12
        }

        fn ascent_degrees(&self) -> &[u32] {
            &self.ascent
        }

        fn descent_degrees(&self) -> &[u32] {
            &self.descent
        }
    }

    fn event(tick: i64, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 120, pitch, 100, 0).unwrap()
    }

    fn directed_frame() -> TestFrame {
        TestFrame {
            ascent: vec![0, 2, 4, 6, 7, 9, 11],
            descent: vec![0, 2, 4, 5, 7, 9, 11],
        }
    }

    #[test]
    fn quantize_uses_only_admissible_degrees() {
        let frame = directed_frame();
        let source = Pattern::from_events(
            (0..12).map(|index| event(i64::from(index) * 120, 60 + index)),
            "chromatic",
        );
        let result = quantize(&source, &frame);
        assert!(result.events().iter().all(|event| {
            let degree = u32::from(event.pitch()) % 12;
            frame.ascent.contains(&degree) || frame.descent.contains(&degree)
        }));
    }

    #[test]
    fn direction_changes_quantization() {
        let frame = directed_frame();
        let ascending = quantize(
            &Pattern::from_events([event(0, 64), event(120, 66)], "up"),
            &frame,
        );
        let descending = quantize(
            &Pattern::from_events([event(0, 68), event(120, 66)], "down"),
            &frame,
        );
        assert_eq!(ascending.events()[1].pitch(), 66);
        assert_eq!(descending.events()[1].pitch(), 65);
    }

    #[test]
    fn seeded_mode_walk_is_reproducible_and_modal() {
        let frame = directed_frame();
        let source = Pattern::from_events(
            (0..32).map(|index| event(i64::from(index) * 120, 60)),
            "walk",
        );
        let first = mode_walk(&source, &frame, 1, 42);
        let second = mode_walk(&source, &frame, 1, 42);
        assert_eq!(first, second);
        assert!(first.events().iter().all(|event| {
            let degree = u32::from(event.pitch()) % 12;
            frame.ascent.contains(&degree) || frame.descent.contains(&degree)
        }));
    }

    #[test]
    fn registry_adapter_accepts_scheduler_expansion() {
        let ctx = PatternTransformContext {
            span: BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 0,
            voice_name: "lead".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        };
        let args = [
            PatternTransformArg::Symbol("directed".to_owned()),
            PatternTransformArg::UInt(12),
            PatternTransformArg::List(
                [0, 2, 4, 6, 7, 9, 11]
                    .into_iter()
                    .map(PatternTransformArg::UInt)
                    .collect(),
            ),
            PatternTransformArg::List(
                [0, 2, 4, 5, 7, 9, 11]
                    .into_iter()
                    .map(PatternTransformArg::UInt)
                    .collect(),
            ),
        ];
        let source = Pattern::from_events([event(0, 61), event(120, 66)], "line");
        let (result, span) = Quantize.apply(&source, &args, &ctx).unwrap();
        assert_eq!(span, BAR);
        assert_eq!(
            result
                .events()
                .iter()
                .map(MidiEvent::pitch)
                .collect::<Vec<_>>(),
            vec![60, 66]
        );
    }
}
