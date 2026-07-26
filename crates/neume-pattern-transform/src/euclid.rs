//! Euclidean rhythm generation and cyclic onset realization.
//!
//! The generation functions are independent of the transform registry so genre
//! tables and direct library callers share the same timing semantics.

use neume_cat::traits::CyclicTower;
use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};

use crate::registry::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
    expect_u32,
};

const POSITION_STEPS_PER_BAR: u32 = 16;
const DEFAULT_NOTE: u8 = 36;
const DEFAULT_VELOCITY: u8 = 100;

/// Compute the maximally even distribution of `k` onsets over `n` steps.
///
/// When `k > n`, every step is an onset. The canonical rotation always starts
/// with an onset when at least one is present.
#[must_use]
pub fn bjorklund(k: u32, n: u32) -> Vec<bool> {
    fn build(level: isize, counts: &[usize], remainders: &[usize], pattern: &mut Vec<bool>) {
        match level {
            -1 => pattern.push(false),
            -2 => pattern.push(true),
            _ => {
                let level_index = level as usize;
                for _ in 0..counts[level_index] {
                    build(level - 1, counts, remainders, pattern);
                }
                if remainders[level_index] != 0 {
                    build(level - 2, counts, remainders, pattern);
                }
            }
        }
    }

    let pulses = k.min(n) as usize;
    let steps = n as usize;
    if pulses == 0 {
        return vec![false; steps];
    }
    if pulses == steps {
        return vec![true; steps];
    }

    let mut counts = Vec::new();
    let mut remainders = vec![pulses];
    let mut divisor = steps - pulses;
    let mut level = 0_usize;
    loop {
        counts.push(divisor / remainders[level]);
        remainders.push(divisor % remainders[level]);
        divisor = remainders[level];
        level += 1;
        if remainders[level] <= 1 {
            break;
        }
    }
    counts.push(divisor);

    let mut pattern = Vec::with_capacity(steps);
    build(level as isize, &counts, &remainders, &mut pattern);
    if let Some(first_onset) = pattern.iter().position(|onset| *onset) {
        pattern.rotate_left(first_onset);
    }
    pattern
}

/// Realize a Boolean onset cycle on an integer tick grid.
///
/// A positive rotation moves every onset later in the cycle. The note duration
/// is one grid step. Invalid MIDI-shaped values are clamped to their legal
/// ranges.
#[must_use]
pub fn realize_onsets(
    bits: &[bool],
    rotation: u32,
    note: u8,
    velocity: u8,
    grid: u32,
    context: &PatternTransformContext,
) -> Pattern<MidiEvent> {
    if bits.is_empty() || grid == 0 {
        return Pattern::empty(context.voice_name.clone());
    }
    let len = bits.len();
    let rotation = rotation as usize % len;
    let duration = Ticks::from(grid);
    let note = note.min(127);
    let velocity = velocity.clamp(1, 127);
    let channel = context.channel.min(15);
    let events = (0..len).filter_map(|phase| {
        let source = (phase + len - rotation) % len;
        bits[source].then(|| {
            MidiEvent::new(
                Ticks::try_from(phase).expect("phase fits in ticks") * duration,
                duration,
                note,
                velocity,
                channel,
            )
            .expect("realize_onsets clamps MIDI fields")
        })
    });
    Pattern::from_events(events, context.voice_name.clone())
}

/// Realize a bar-oriented position table on its native sixteenth-note grid.
///
/// The slice shape is the same as `neume_genres::PositionPattern`, whose type
/// alias is transparent. Keeping the structural slice here avoids a dependency
/// cycle between the genre registry and the transform crate.
#[must_use]
pub fn from_position_pattern(
    positions: &[&[i32]],
    note: u8,
    velocity: u8,
    context: &PatternTransformContext,
) -> Pattern<MidiEvent> {
    let bar_ticks = context.bar_ticks();
    let grid = (bar_ticks / Ticks::from(POSITION_STEPS_PER_BAR)).max(1);
    let note = note.min(127);
    let velocity = velocity.clamp(1, 127);
    let channel = context.channel.min(15);
    let events = positions.iter().enumerate().flat_map(|(bar, phases)| {
        phases.iter().filter_map(move |phase| {
            let phase = u32::try_from(*phase).ok()?;
            if phase >= POSITION_STEPS_PER_BAR {
                return None;
            }
            let start =
                Ticks::try_from(bar).ok()?.checked_mul(bar_ticks)? + Ticks::from(phase) * grid;
            MidiEvent::new(start, grid, note, velocity, channel).ok()
        })
    });
    Pattern::from_events(events, context.voice_name.clone())
}

/// Test whether a phase projects to the zero phase of a tower's coarser level.
///
/// A two-level [`neume_cat::instances::cyclic_tower2::CyclicTower2`] therefore
/// marks each coarse-period boundary as metrically strong.
#[must_use]
pub fn is_strong_phase<T: CyclicTower>(tower: &T, phase: u64) -> bool {
    tower.depth() >= 2 && tower.project(phase, 1) == 0
}

/// Accent events whose grid phase is strong in a cyclic tower.
#[must_use]
pub fn accent_strong_onsets<T: CyclicTower>(
    pattern: &Pattern<MidiEvent>,
    grid: u32,
    tower: &T,
    strong_velocity: u8,
) -> Pattern<MidiEvent> {
    if grid == 0 {
        return pattern.clone();
    }
    let grid = Ticks::from(grid);
    let strong_velocity = strong_velocity.clamp(1, 127);
    pattern.map(|event| {
        let phase = event.start_tick().div_euclid(grid) as u64;
        if is_strong_phase(tower, phase) {
            event.with_velocity(strong_velocity)
        } else {
            event
        }
    })
}

/// Pattern-generating `euclid(k, n, rot?, note?, vel?)` transform.
pub struct Euclid;

impl PatternTransform for Euclid {
    fn name(&self) -> &'static str {
        "euclid"
    }

    fn apply(
        &self,
        _pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let k = expect_u32(args, 0, self.name())?;
        let n = expect_u32(args, 1, self.name())?;
        if !(1..=64).contains(&n) {
            return Err(PatternTransformError::BadArg {
                transform: self.name().to_owned(),
                position: 1,
                message: format!("expected a step count in 1..=64, got {n}"),
            });
        }
        let rotation = optional_u32(args, 2, 0, self.name())?;
        let note = midi_arg(args, 3, DEFAULT_NOTE, false, self.name())?;
        let velocity = midi_arg(args, 4, DEFAULT_VELOCITY, true, self.name())?;
        let grid = grid_for_steps(context.span, n, self.name())?;
        let output = realize_onsets(&bjorklund(k, n), rotation, note, velocity, grid, context);
        Ok((output, context.span))
    }
}

/// Pattern-generating `onsets(mask, note?, vel?)` transform.
///
/// The mask accepts a non-negative integer, a binary string, or a list of
/// numeric zero/nonzero values. Integer masks use at least the active cycle's
/// pulse count so leading silent phases remain representable.
pub struct Onsets;

impl PatternTransform for Onsets {
    fn name(&self) -> &'static str {
        "onsets"
    }

    fn apply(
        &self,
        _pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let bits = parse_mask(
            args.first(),
            context.cycle.pulse_count().clamp(1, 64) as usize,
        )?;
        let note = midi_arg(args, 1, DEFAULT_NOTE, false, self.name())?;
        let velocity = midi_arg(args, 2, DEFAULT_VELOCITY, true, self.name())?;
        let steps = u32::try_from(bits.len()).expect("onset masks are bounded to 64");
        let grid = grid_for_steps(context.span, steps, self.name())?;
        Ok((
            realize_onsets(&bits, 0, note, velocity, grid, context),
            context.span,
        ))
    }
}

fn optional_u32(
    args: &[PatternTransformArg],
    position: usize,
    default: u32,
    transform: &str,
) -> Result<u32, PatternTransformError> {
    if args.get(position).is_some() {
        expect_u32(args, position, transform)
    } else {
        Ok(default)
    }
}

fn midi_arg(
    args: &[PatternTransformArg],
    position: usize,
    default: u8,
    positive: bool,
    transform: &str,
) -> Result<u8, PatternTransformError> {
    let value = optional_u32(args, position, u32::from(default), transform)?;
    let valid = value <= 127 && (!positive || value > 0);
    if !valid {
        return Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position,
            message: if positive {
                format!("expected a MIDI value in 1..=127, got {value}")
            } else {
                format!("expected a MIDI value in 0..=127, got {value}")
            },
        });
    }
    Ok(value as u8)
}

fn grid_for_steps(span: Ticks, steps: u32, transform: &str) -> Result<u32, PatternTransformError> {
    let grid = span.checked_div(Ticks::from(steps)).unwrap_or(0);
    u32::try_from(grid)
        .ok()
        .filter(|grid| *grid > 0)
        .ok_or_else(|| PatternTransformError::Inapplicable {
            transform: transform.to_owned(),
            message: format!("span {span} cannot hold {steps} positive grid steps"),
        })
}

fn parse_mask(
    argument: Option<&PatternTransformArg>,
    minimum_width: usize,
) -> Result<Vec<bool>, PatternTransformError> {
    let bad_mask = |message: String| PatternTransformError::BadArg {
        transform: "onsets".to_owned(),
        position: 0,
        message,
    };
    let bits = match argument {
        Some(PatternTransformArg::UInt(mask)) => integer_mask(u64::from(*mask), minimum_width),
        Some(PatternTransformArg::Int(mask)) if *mask >= 0 => {
            integer_mask(*mask as u64, minimum_width)
        }
        Some(PatternTransformArg::Str(mask) | PatternTransformArg::Symbol(mask)) => {
            let digits = mask
                .strip_prefix("0b")
                .unwrap_or(mask)
                .chars()
                .filter(|character| *character != '_')
                .collect::<Vec<_>>();
            if digits.is_empty() || digits.len() > 64 {
                return Err(bad_mask(format!(
                    "binary mask must contain 1..=64 digits, got {}",
                    digits.len()
                )));
            }
            digits
                .into_iter()
                .map(|digit| match digit {
                    '0' => Ok(false),
                    '1' => Ok(true),
                    other => Err(bad_mask(format!(
                        "binary mask contains invalid digit `{other}`"
                    ))),
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        Some(PatternTransformArg::List(values)) if (1..=64).contains(&values.len()) => values
            .iter()
            .map(|value| match value {
                PatternTransformArg::Int(number) => Ok(*number != 0),
                PatternTransformArg::UInt(number) => Ok(*number != 0),
                PatternTransformArg::Float(number) => Ok(*number != 0.0),
                other => Err(bad_mask(format!(
                    "mask list values must be numeric, got {other:?}"
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?,
        other => {
            return Err(bad_mask(format!(
                "expected a non-negative integer, binary string, or numeric list, got {other:?}"
            )));
        }
    };
    Ok(bits)
}

fn integer_mask(mask: u64, minimum_width: usize) -> Vec<bool> {
    let significant = (u64::BITS - mask.leading_zeros()).max(1) as usize;
    let width = significant.max(minimum_width).min(64);
    (0..width)
        .map(|phase| mask & (1_u64 << phase) != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use neume_cat::instances::cyclic_tower2::CyclicTower2;
    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_stoch::SeedPath;

    use super::*;

    fn context() -> PatternTransformContext {
        PatternTransformContext {
            span: BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 9,
            voice_name: "rhythm".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    #[test]
    fn canonical_tresillo_and_cinquillo_distributions_are_pinned() {
        assert_eq!(
            bjorklund(3, 8),
            [true, false, false, true, false, false, true, false]
        );
        assert_eq!(
            bjorklund(5, 8),
            [true, false, true, true, false, true, true, false]
        );
    }

    #[test]
    fn euclid_five_of_sixteen_realizes_five_spread_onsets() {
        let (pattern, span) = Euclid
            .apply(
                &Pattern::empty("input"),
                &[PatternTransformArg::UInt(5), PatternTransformArg::UInt(16)],
                &context(),
            )
            .unwrap();
        assert_eq!(span, BAR);
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, 360, 720, 1080, 1440]
        );
    }

    #[test]
    fn onset_rotation_moves_events_forward_cyclically() {
        let pattern = realize_onsets(
            &[true, false, false, true, false, false, true, false],
            2,
            36,
            100,
            120,
            &context(),
        );
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, 240, 600]
        );
    }

    #[test]
    fn position_tables_keep_bar_boundaries() {
        let positions: &[&[i32]] = &[&[0, 3, 6], &[4, 10]];
        let pattern = from_position_pattern(positions, 37, 96, &context());
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, 360, 720, 2400, 3120]
        );
    }

    #[test]
    fn cyclic_tower_helper_accents_coarse_boundaries() {
        let pattern = realize_onsets(&[true; 16], 0, 42, 80, 120, &context());
        let accented = accent_strong_onsets(&pattern, 120, &CyclicTower2::<16, 4>, 120);
        let velocities = accented
            .events()
            .iter()
            .map(MidiEvent::velocity)
            .collect::<Vec<_>>();
        assert_eq!(
            velocities,
            [
                120, 80, 80, 80, 120, 80, 80, 80, 120, 80, 80, 80, 120, 80, 80, 80
            ]
        );
    }

    #[test]
    fn onsets_accepts_explicit_binary_masks() {
        let (pattern, _) = Onsets
            .apply(
                &Pattern::empty("input"),
                &[PatternTransformArg::Str("10010010".to_owned())],
                &context(),
            )
            .unwrap();
        assert_eq!(pattern.len(), 3);
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            [0, 720, 1440]
        );
    }
}
