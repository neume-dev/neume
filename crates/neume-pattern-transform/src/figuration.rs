//! Style-neutral chord-relative figuration.
//!
//! The mechanism types in this module intentionally live below the genre
//! registry. Genre crates provide named [`FigurationCell`] values, while the
//! scheduler packs the selected cell into [`PatternTransformArg`] values for [`Figure`].
//! This keeps harmonic realization reusable without introducing a dependency
//! from `neume-transform` back to `neume-genres`.

use std::ops::{BitOr, BitOrAssign};

use neume_core::ticks::Ticks;
use neume_core::{HarmonicContext, MidiEvent, Pattern};

use crate::{
    PatternTransform, PatternTransformArg, PatternTransformContext, PatternTransformError,
};

/// Chord-relative pitch selection vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Selector {
    /// The root in force at the event onset.
    Root,
    /// An ordinal chord member, such as third or fifth.
    ChordTone(u8),
    /// A signed index into the current harmonic carrier, relative to the root.
    ScaleStep(i8),
    /// A chromatic displacement from the root at the next onset.
    Approach(i8),
    /// A fixed semitone displacement from the current root.
    Fixed(i8),
}

/// Articulation flags carried by one figuration step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Flags(u8);

impl Flags {
    /// No articulation flags.
    pub const NONE: Self = Self(0);
    /// Extend the note slightly across the following onset.
    pub const SLIDE: Self = Self(1 << 0);
    /// Add a velocity accent.
    pub const ACCENT: Self = Self(1 << 1);
    /// Prefer the octave above the voice-leading-minimal pitch.
    pub const OCT_UP: Self = Self(1 << 2);
    /// Prefer the octave below the voice-leading-minimal pitch.
    pub const OCT_DOWN: Self = Self(1 << 3);

    const ALL_BITS: u8 = Self::SLIDE.0 | Self::ACCENT.0 | Self::OCT_UP.0 | Self::OCT_DOWN.0;

    /// Construct flags while discarding unknown bits.
    #[must_use]
    pub const fn from_bits_truncate(bits: u8) -> Self {
        Self(bits & Self::ALL_BITS)
    }

    /// Return the packed flag bits.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Test whether every bit in `other` is present.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Flags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Flags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Style-neutral velocity class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VelocityTier {
    /// Strong accent.
    Accent,
    /// Ordinary foreground note.
    Main,
    /// Quiet supporting note.
    Ghost,
    /// Barely audible supporting note.
    SubGhost,
}

impl VelocityTier {
    fn symbol(self) -> &'static str {
        match self {
            Self::Accent => "accent",
            Self::Main => "main",
            Self::Ghost => "ghost",
            Self::SubGhost => "sub_ghost",
        }
    }

    fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "accent" => Some(Self::Accent),
            "main" => Some(Self::Main),
            "ghost" => Some(Self::Ghost),
            "sub_ghost" => Some(Self::SubGhost),
            _ => None,
        }
    }
}

/// Concrete velocity mapping for figuration tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VelMap {
    /// Velocity for [`VelocityTier::Accent`].
    pub accent: u8,
    /// Velocity for [`VelocityTier::Main`].
    pub main: u8,
    /// Velocity for [`VelocityTier::Ghost`].
    pub ghost: u8,
    /// Velocity for [`VelocityTier::SubGhost`].
    pub sub_ghost: u8,
}

impl Default for VelMap {
    fn default() -> Self {
        Self {
            accent: 118,
            main: 100,
            ghost: 72,
            sub_ghost: 46,
        }
    }
}

impl VelMap {
    fn resolve(self, tier: VelocityTier, delta: i8, flags: Flags) -> u8 {
        let base = match tier {
            VelocityTier::Accent => self.accent,
            VelocityTier::Main => self.main,
            VelocityTier::Ghost => self.ghost,
            VelocityTier::SubGhost => self.sub_ghost,
        };
        let flag_delta = if flags.contains(Flags::ACCENT) { 10 } else { 0 };
        (i16::from(base) + i16::from(delta) + flag_delta).clamp(1, 127) as u8
    }
}

/// One step in a figuration cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FigurationStep {
    /// Position on the cell's per-bar grid.
    ///
    /// Positions may exceed [`FigurationCell::grid`] for multi-bar cells.
    pub position: i32,
    /// Chord-relative pitch selection.
    pub selector: Selector,
    /// Velocity tier before the optional delta is applied.
    pub velocity: VelocityTier,
    /// Articulation flags.
    pub flags: Flags,
    /// Signed velocity adjustment after tier lookup.
    pub velocity_delta: i8,
}

impl FigurationStep {
    /// Construct a cell step without articulation or velocity adjustment.
    #[must_use]
    pub const fn new(position: i32, selector: Selector, velocity: VelocityTier) -> Self {
        Self {
            position,
            selector,
            velocity,
            flags: Flags::NONE,
            velocity_delta: 0,
        }
    }

    /// Attach articulation flags.
    #[must_use]
    pub const fn with_flags(mut self, flags: Flags) -> Self {
        self.flags = flags;
        self
    }

    /// Attach a velocity adjustment.
    #[must_use]
    pub const fn with_velocity_delta(mut self, delta: i8) -> Self {
        self.velocity_delta = delta;
        self
    }
}

/// A cyclic figuration cell over a per-bar integer grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FigurationCell {
    /// Number of integer grid divisions per bar.
    pub grid: u32,
    /// Ordered steps. Multi-bar cells use positions greater than `grid - 1`.
    pub steps: Vec<FigurationStep>,
}

impl FigurationCell {
    /// Construct a cell.
    #[must_use]
    pub fn new(grid: u32, steps: impl Into<Vec<FigurationStep>>) -> Self {
        Self {
            grid,
            steps: steps.into(),
        }
    }

    /// Number of bars occupied by one complete cell cycle.
    #[must_use]
    pub fn cycle_bars(&self) -> u32 {
        self.steps
            .iter()
            .filter_map(|step| u32::try_from(step.position).ok())
            .max()
            .map_or(1, |position| {
                position
                    .checked_div(self.grid.max(1))
                    .unwrap_or(0)
                    .saturating_add(1)
            })
    }

    /// Pack this cell for scheduler-to-transform dispatch.
    ///
    /// The result occupies argument positions 1 and 2 after the scheduler
    /// places the registry name at position 0.
    #[must_use]
    pub fn transform_arguments(&self) -> Vec<PatternTransformArg> {
        vec![
            PatternTransformArg::UInt(self.grid),
            PatternTransformArg::List(
                self.steps
                    .iter()
                    .map(|step| {
                        let (selector, value) = selector_parts(step.selector);
                        PatternTransformArg::Tuple(vec![
                            PatternTransformArg::Int(step.position),
                            PatternTransformArg::Symbol(selector.to_owned()),
                            PatternTransformArg::Int(value),
                            PatternTransformArg::Symbol(step.velocity.symbol().to_owned()),
                            PatternTransformArg::UInt(u32::from(step.flags.bits())),
                            PatternTransformArg::Int(i32::from(step.velocity_delta)),
                        ])
                    })
                    .collect(),
            ),
        ]
    }
}

/// Realize a named cell through the current harmony and register.
///
/// `bars` is the number of active meter bars to emit. The cell's `grid`
/// always divides one active bar, so the same data remains meaningful in
/// simple, compound, and asymmetric meters.
///
/// A `SLIDE` step is represented as an overlapping legato note. This is the
/// MIDI-note fallback for output paths that do not carry per-note pitch-bend
/// events.
///
/// # Errors
///
/// Returns [`PatternTransformError::Inapplicable`] when no harmonic context is available,
/// the register is invalid, or the cell has invalid positions. Returns the
/// same error if a validated MIDI event cannot be constructed.
pub fn realize_cell(
    cell: &FigurationCell,
    harmonic: Option<&dyn HarmonicContext>,
    register: (u8, u8),
    velocities: &VelMap,
    bars: u32,
    context: &PatternTransformContext,
) -> Result<Pattern<MidiEvent>, PatternTransformError> {
    let harmonic = harmonic.ok_or_else(|| PatternTransformError::Inapplicable {
        transform: "figure".to_owned(),
        message: "no harmonic context is available".to_owned(),
    })?;
    if cell.grid == 0 {
        return Err(inapplicable("cell grid must be positive"));
    }
    if register.0 > register.1 {
        return Err(inapplicable("register floor exceeds register ceiling"));
    }
    if cell.steps.iter().any(|step| step.position < 0) {
        return Err(inapplicable("cell positions must be non-negative"));
    }
    if bars == 0 || cell.steps.is_empty() {
        return Ok(Pattern::empty(context.voice_name.clone()));
    }

    let bar_ticks = context.bar_ticks().max(1);
    let cycle_bars = cell.cycle_bars().max(1);
    let mut scheduled = Vec::new();
    let mut cycle_start_bar = 0_u32;
    while cycle_start_bar < bars {
        for step in &cell.steps {
            let position = u32::try_from(step.position)
                .map_err(|_| inapplicable("cell positions must be non-negative"))?;
            let bar_offset = position / cell.grid;
            let bar = cycle_start_bar.saturating_add(bar_offset);
            if bar >= bars || bar_offset >= cycle_bars {
                continue;
            }
            let phase = position % cell.grid;
            let tick = Ticks::from(bar).saturating_mul(bar_ticks).saturating_add(
                bar_ticks.saturating_mul(Ticks::from(phase)) / Ticks::from(cell.grid),
            );
            scheduled.push((tick, *step));
        }
        cycle_start_bar = cycle_start_bar.saturating_add(cycle_bars);
    }
    scheduled.sort_by_key(|(tick, _)| *tick);
    let total_ticks = Ticks::from(bars).saturating_mul(bar_ticks);
    let mut previous_pitch = None;
    let mut events = Vec::with_capacity(scheduled.len());

    for (index, (tick, step)) in scheduled.iter().copied().enumerate() {
        let next_tick = scheduled
            .iter()
            .skip(index + 1)
            .map(|(candidate, _)| *candidate)
            .find(|candidate| *candidate > tick)
            .unwrap_or(total_ticks);
        let base_duration = next_tick.saturating_sub(tick).max(1);
        let duration = if step.flags.contains(Flags::SLIDE) && next_tick < total_ticks {
            base_duration.saturating_add((base_duration / 8).max(1))
        } else {
            base_duration
        };
        let selection_tick = if matches!(step.selector, Selector::Approach(_)) {
            next_tick
        } else {
            tick
        };
        let (pitch_class, octave_shift) =
            selected_pitch_class(step.selector, harmonic, tick, selection_tick);
        let anchor = previous_pitch.unwrap_or_else(|| {
            let midpoint = u16::midpoint(u16::from(register.0), u16::from(register.1));
            midpoint as u8
        });
        let flag_shift = i8::from(step.flags.contains(Flags::OCT_UP))
            - i8::from(step.flags.contains(Flags::OCT_DOWN));
        let pitch = nearest_pitch_class(
            pitch_class,
            register,
            anchor,
            octave_shift.saturating_add(flag_shift),
        )
        .ok_or_else(|| inapplicable("register contains no pitch for the selected pitch class"))?;
        let velocity = velocities.resolve(step.velocity, step.velocity_delta, step.flags);
        let event = MidiEvent::new(tick, duration, pitch, velocity, context.channel)
            .map_err(|error| inapplicable(error.to_string()))?;
        previous_pitch = Some(pitch);
        events.push(event);
    }

    Ok(Pattern::from_events(events, context.voice_name.clone()))
}

/// Generator transform `figure(:name, grid, steps, lo?, hi?, bars?)`.
///
/// User-facing calls contain only `(:name, lo?, hi?, bars?)`. The scheduler
/// resolves the name in `neume-genres`, then rewrites the arguments to the
/// packed layout documented by [`FigurationCell::transform_arguments`].
pub struct Figure;

impl PatternTransform for Figure {
    fn name(&self) -> &'static str {
        "figure"
    }

    fn apply(
        &self,
        _pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let (name, cell) = packed_cell(args)?;
        let lo = optional_midi(args.get(3), 36, 3)?;
        let hi = optional_midi(args.get(4), 60, 4)?;
        let default_bars = u32::try_from(
            context
                .span
                .saturating_add(context.bar_ticks().saturating_sub(1))
                / context.bar_ticks().max(1),
        )
        .unwrap_or(u32::MAX)
        .max(1);
        let bars = optional_u32(args.get(5), default_bars, 5)?;
        let harmonic = context
            .harmonic_context
            .as_ref()
            .map(|context| context.as_ref() as &dyn HarmonicContext);
        let mut realized =
            realize_cell(&cell, harmonic, (lo, hi), &VelMap::default(), bars, context)?;
        realized.name = if name.is_empty() {
            context.voice_name.clone()
        } else {
            format!("{}:{name}", context.voice_name)
        };
        Ok((
            realized,
            Ticks::from(bars).saturating_mul(context.bar_ticks()),
        ))
    }
}

fn selected_pitch_class(
    selector: Selector,
    harmonic: &dyn HarmonicContext,
    tick: Ticks,
    selection_tick: Ticks,
) -> (u8, i8) {
    let root = harmonic.root_at(selection_tick) % 12;
    match selector {
        Selector::Root => (harmonic.root_at(tick) % 12, 0),
        Selector::Fixed(offset) => offset_from_root(harmonic.root_at(tick) % 12, offset),
        Selector::Approach(offset) => offset_from_root(root, offset),
        Selector::ChordTone(ordinal) => {
            let mut intervals = harmonic
                .pitch_classes_at(tick)
                .into_iter()
                .map(|pitch_class| (pitch_class + 12 - harmonic.root_at(tick) % 12) % 12)
                .collect::<Vec<_>>();
            intervals.sort_unstable();
            intervals.dedup();
            if intervals.is_empty() {
                return (harmonic.root_at(tick) % 12, 0);
            }
            let index = if ordinal <= 1 {
                0
            } else {
                usize::from((ordinal - 1) / 2)
            };
            let interval = intervals[index % intervals.len()];
            let octave = i8::try_from(index / intervals.len()).unwrap_or(i8::MAX);
            offset_from_root(harmonic.root_at(tick) % 12, interval as i8)
                .map_octave(|value| value.saturating_add(octave))
        }
        Selector::ScaleStep(step) => {
            let current_root = harmonic.root_at(tick) % 12;
            let mut intervals = harmonic
                .pitch_classes_at(tick)
                .into_iter()
                .map(|pitch_class| (pitch_class + 12 - current_root) % 12)
                .collect::<Vec<_>>();
            intervals.sort_unstable();
            intervals.dedup();
            if intervals.is_empty() {
                return (current_root, 0);
            }
            let length = i32::try_from(intervals.len()).unwrap_or(i32::MAX);
            let signed_step = i32::from(step);
            let index = signed_step.rem_euclid(length) as usize;
            let octave = signed_step.div_euclid(length).clamp(-10, 10) as i8;
            offset_from_root(current_root, intervals[index] as i8)
                .map_octave(|value| value.saturating_add(octave))
        }
    }
}

trait PitchSelectionExt {
    fn map_octave(self, map: impl FnOnce(i8) -> i8) -> Self;
}

impl PitchSelectionExt for (u8, i8) {
    fn map_octave(self, map: impl FnOnce(i8) -> i8) -> Self {
        (self.0, map(self.1))
    }
}

fn offset_from_root(root: u8, offset: i8) -> (u8, i8) {
    let absolute = i16::from(root) + i16::from(offset);
    (
        absolute.rem_euclid(12) as u8,
        absolute.div_euclid(12).clamp(-10, 10) as i8,
    )
}

fn nearest_pitch_class(
    pitch_class: u8,
    register: (u8, u8),
    anchor: u8,
    octave_shift: i8,
) -> Option<u8> {
    let desired = i16::from(anchor) + i16::from(octave_shift) * 12;
    (register.0..=register.1)
        .filter(|pitch| pitch % 12 == pitch_class % 12)
        .min_by_key(|pitch| {
            (
                (i16::from(*pitch) - desired).unsigned_abs(),
                (i16::from(*pitch) - i16::from(anchor)).unsigned_abs(),
                *pitch,
            )
        })
}

fn selector_parts(selector: Selector) -> (&'static str, i32) {
    match selector {
        Selector::Root => ("root", 0),
        Selector::ChordTone(ordinal) => ("chord_tone", i32::from(ordinal)),
        Selector::ScaleStep(step) => ("scale_step", i32::from(step)),
        Selector::Approach(offset) => ("approach", i32::from(offset)),
        Selector::Fixed(offset) => ("fixed", i32::from(offset)),
    }
}

fn selector_from_parts(symbol: &str, value: i32) -> Option<Selector> {
    let signed = i8::try_from(value).ok()?;
    match symbol {
        "root" => Some(Selector::Root),
        "chord_tone" => u8::try_from(value).ok().map(Selector::ChordTone),
        "scale_step" => Some(Selector::ScaleStep(signed)),
        "approach" => Some(Selector::Approach(signed)),
        "fixed" => Some(Selector::Fixed(signed)),
        _ => None,
    }
}

fn packed_cell(
    args: &[PatternTransformArg],
) -> Result<(String, FigurationCell), PatternTransformError> {
    let name = match args.first() {
        Some(PatternTransformArg::Symbol(name) | PatternTransformArg::Str(name)) => name.clone(),
        _ => return Err(bad_arg(0, "expected a figuration-cell name")),
    };
    let grid = match args.get(1) {
        Some(PatternTransformArg::UInt(grid)) if *grid > 0 => *grid,
        Some(PatternTransformArg::Int(grid)) if *grid > 0 => {
            u32::try_from(*grid).map_err(|_| bad_arg(1, "grid does not fit u32"))?
        }
        _ => return Err(bad_arg(1, "expected a positive grid size")),
    };
    let Some(PatternTransformArg::List(tuples)) = args.get(2) else {
        return Err(bad_arg(2, "expected a list of packed figuration steps"));
    };
    let steps = tuples
        .iter()
        .enumerate()
        .map(|(index, tuple)| unpack_step(tuple, index))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((name, FigurationCell::new(grid, steps)))
}

fn unpack_step(
    argument: &PatternTransformArg,
    index: usize,
) -> Result<FigurationStep, PatternTransformError> {
    let PatternTransformArg::Tuple(fields) = argument else {
        return Err(bad_arg(
            2,
            format!("step {index} must be a six-field tuple"),
        ));
    };
    if fields.len() != 6 {
        return Err(bad_arg(
            2,
            format!("step {index} must be a six-field tuple"),
        ));
    }
    let position = signed(&fields[0])
        .ok_or_else(|| bad_arg(2, format!("step {index} position must be an integer")))?;
    let selector_name = symbol(&fields[1])
        .ok_or_else(|| bad_arg(2, format!("step {index} selector must be a symbol")))?;
    let selector_value = signed(&fields[2])
        .ok_or_else(|| bad_arg(2, format!("step {index} selector value must be an integer")))?;
    let selector = selector_from_parts(selector_name, selector_value)
        .ok_or_else(|| bad_arg(2, format!("step {index} has an invalid selector")))?;
    let tier_name = symbol(&fields[3])
        .ok_or_else(|| bad_arg(2, format!("step {index} velocity tier must be a symbol")))?;
    let velocity = VelocityTier::from_symbol(tier_name)
        .ok_or_else(|| bad_arg(2, format!("step {index} has an invalid velocity tier")))?;
    let flag_bits = unsigned(&fields[4])
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(|| bad_arg(2, format!("step {index} flags must fit u8")))?;
    let velocity_delta = signed(&fields[5])
        .and_then(|value| i8::try_from(value).ok())
        .ok_or_else(|| bad_arg(2, format!("step {index} velocity delta must fit i8")))?;
    Ok(FigurationStep {
        position,
        selector,
        velocity,
        flags: Flags::from_bits_truncate(flag_bits),
        velocity_delta,
    })
}

fn optional_midi(
    argument: Option<&PatternTransformArg>,
    default: u8,
    position: usize,
) -> Result<u8, PatternTransformError> {
    match argument {
        None => Ok(default),
        Some(argument) => signed(argument)
            .and_then(|value| u8::try_from(value).ok())
            .ok_or_else(|| bad_arg(position, "expected a MIDI pitch in 0..=127")),
    }
}

fn optional_u32(
    argument: Option<&PatternTransformArg>,
    default: u32,
    position: usize,
) -> Result<u32, PatternTransformError> {
    match argument {
        None => Ok(default),
        Some(argument) => {
            unsigned(argument).ok_or_else(|| bad_arg(position, "expected a non-negative integer"))
        }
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

fn symbol(argument: &PatternTransformArg) -> Option<&str> {
    match argument {
        PatternTransformArg::Symbol(value) | PatternTransformArg::Str(value) => Some(value),
        _ => None,
    }
}

fn bad_arg(position: usize, message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::BadArg {
        transform: "figure".to_owned(),
        position,
        message: message.into(),
    }
}

fn inapplicable(message: impl Into<String>) -> PatternTransformError {
    PatternTransformError::Inapplicable {
        transform: "figure".to_owned(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_core::{HarmonicContext, TickRange};
    use neume_harmony::{HarmonicTimeline, parse_chord_symbol};
    use neume_stoch::SeedPath;

    use super::*;

    fn context(harmony: HarmonicTimeline, bars: u32) -> PatternTransformContext {
        PatternTransformContext {
            span: Ticks::from(bars) * BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 2,
            voice_name: "bass".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: Some(Arc::new(harmony)),
        }
    }

    fn walking_cell() -> FigurationCell {
        FigurationCell::new(
            16,
            vec![
                FigurationStep::new(0, Selector::Root, VelocityTier::Accent),
                FigurationStep::new(4, Selector::ChordTone(3), VelocityTier::Main),
                FigurationStep::new(8, Selector::ChordTone(5), VelocityTier::Main),
                FigurationStep::new(12, Selector::Approach(-1), VelocityTier::Ghost),
            ],
        )
    }

    #[test]
    fn walking_bass_tracks_chords_and_approaches_changes() {
        let harmony = HarmonicTimeline::from_chords(
            "ii-v-i",
            vec![
                parse_chord_symbol("Dm7").unwrap(),
                parse_chord_symbol("G7").unwrap(),
                parse_chord_symbol("Cmaj7").unwrap(),
            ],
            BAR,
        )
        .unwrap();
        let ctx = context(harmony.clone(), 3);
        let realized = realize_cell(
            &walking_cell(),
            Some(&harmony),
            (36, 60),
            &VelMap::default(),
            3,
            &ctx,
        )
        .unwrap();
        assert_eq!(realized.len(), 12);
        for event in realized.events() {
            let phase = event.start_tick().rem_euclid(BAR);
            if matches!(phase, 0 | 480 | 960) {
                assert!(
                    harmony.is_chord_tone(event.pitch(), event.start_tick()),
                    "{} is not in the chord at {}",
                    event.pitch(),
                    event.start_tick()
                );
            }
        }
        let first_approach = realized
            .events()
            .iter()
            .find(|event| event.start_tick() == 1_440)
            .unwrap();
        assert_eq!(first_approach.pitch() % 12, 6);
        let second_approach = realized
            .events()
            .iter()
            .find(|event| event.start_tick() == BAR + 1_440)
            .unwrap();
        assert_eq!(second_approach.pitch() % 12, 11);
    }

    #[test]
    fn packed_cell_round_trips_through_generator_transform() {
        let harmony = HarmonicTimeline::new(
            "fallback-from-key",
            vec![(TickRange::new(0, BAR), parse_chord_symbol("A").unwrap())],
        )
        .unwrap();
        let ctx = context(harmony, 1);
        let cell = walking_cell();
        let mut args = vec![PatternTransformArg::Symbol("walking_4".to_owned())];
        args.extend(cell.transform_arguments());
        args.extend([
            PatternTransformArg::UInt(36),
            PatternTransformArg::UInt(60),
            PatternTransformArg::UInt(1),
        ]);
        let (realized, span) = Figure
            .apply(&Pattern::empty("source"), &args, &ctx)
            .unwrap();
        assert_eq!(span, BAR);
        assert_eq!(realized.len(), 4);
        assert!(realized.events().iter().all(|event| event.channel() == 2));
    }

    #[test]
    fn slide_has_a_documented_legato_fallback() {
        let harmony =
            HarmonicTimeline::from_chords("acid", vec![parse_chord_symbol("C").unwrap()], BAR)
                .unwrap();
        let ctx = context(harmony.clone(), 1);
        let cell = FigurationCell::new(
            16,
            vec![
                FigurationStep::new(0, Selector::Root, VelocityTier::Accent)
                    .with_flags(Flags::SLIDE),
                FigurationStep::new(1, Selector::Fixed(7), VelocityTier::Main),
            ],
        );
        let result =
            realize_cell(&cell, Some(&harmony), (36, 60), &VelMap::default(), 1, &ctx).unwrap();
        assert!(result.events()[0].duration_ticks() > BAR / 16);
    }

    #[test]
    fn figuration_respects_non_four_four_bar_grid() {
        let harmony =
            HarmonicTimeline::from_chords("three", vec![parse_chord_symbol("C").unwrap()], 1_440)
                .unwrap();
        let mut ctx = context(harmony.clone(), 1);
        ctx.span = 1_440;
        ctx.cycle = Meter::new(3, 4).to_cycle();
        let result = realize_cell(
            &walking_cell(),
            Some(&harmony),
            (36, 60),
            &VelMap::default(),
            1,
            &ctx,
        )
        .unwrap();
        assert_eq!(
            result
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![0, 360, 720, 1_080]
        );
    }
}
