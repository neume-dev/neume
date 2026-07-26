//! Realize tuning-relative degree events for a fixed 12-EDO MIDI sink.
//!
//! Each degree becomes the nearest MIDI note plus a residual pitch bend.
//! Overlapping notes may share a channel only when their bend values agree;
//! otherwise [`ChannelPool`] assigns distinct channels.

use neume_core::{DegreeEvent, Event, MidiEvent, Pattern, PitchBendEvent, Ticks};
use neume_synth::TuningTable;

/// Failure to configure a channel pool or realize a degree pattern.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum RetuneError {
    /// A pool needs at least one usable channel.
    #[error("a retuning channel pool cannot be empty")]
    EmptyPool,
    /// MIDI channels are limited to `0..=15`.
    #[error("MIDI channel {0} is outside 0..=15")]
    InvalidChannel(u8),
    /// Bend range must be finite and positive.
    #[error("pitch-bend range must be finite and positive")]
    InvalidBendRange,
    /// More incompatible simultaneous bends were requested than channels.
    #[error("no channel is available at tick {tick} for bend value {bend}")]
    PoolExhausted {
        /// Tick at which allocation failed.
        tick: Ticks,
        /// Signed 14-bit bend that could not be assigned.
        bend: i16,
    },
    /// A tuning frequency cannot be represented by MIDI note plus configured bend.
    #[error(
        "degree {degree} needs MIDI note {midi_note:.3}, outside the representable note/bend range"
    )]
    PitchOutOfRange {
        /// Source scale degree.
        degree: i32,
        /// Fractional 12-EDO MIDI note before quantization.
        midi_note: f64,
    },
}

/// MIDI channels available to the microtonal note allocator.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPool {
    channels: Vec<u8>,
    bend_range_semitones: f32,
    cursor: usize,
    exclusive_notes: bool,
}

impl ChannelPool {
    /// Configure a pool with the conventional ±2-semitone bend range.
    ///
    /// Duplicate channels are discarded while preserving input order.
    ///
    /// # Errors
    ///
    /// Returns [`RetuneError::EmptyPool`] or
    /// [`RetuneError::InvalidChannel`].
    pub fn try_new<I>(channels: I) -> Result<Self, RetuneError>
    where
        I: IntoIterator<Item = u8>,
    {
        let mut unique = Vec::new();
        for channel in channels {
            if channel > 15 {
                return Err(RetuneError::InvalidChannel(channel));
            }
            if !unique.contains(&channel) {
                unique.push(channel);
            }
        }
        if unique.is_empty() {
            return Err(RetuneError::EmptyPool);
        }
        Ok(Self {
            channels: unique,
            bend_range_semitones: 2.0,
            cursor: 0,
            exclusive_notes: false,
        })
    }

    /// Configure a pool, panicking when its channel set is invalid.
    ///
    /// # Panics
    ///
    /// Panics for an empty pool or a channel above 15.
    #[must_use]
    pub fn new<I>(channels: I) -> Self
    where
        I: IntoIterator<Item = u8>,
    {
        Self::try_new(channels).expect("valid MIDI retuning channel pool")
    }

    /// Set the pitch-bend range expected by the target MIDI sink.
    ///
    /// # Errors
    ///
    /// Returns [`RetuneError::InvalidBendRange`] for a non-finite or
    /// non-positive range.
    pub fn set_bend_range(&mut self, semitones: f32) -> Result<(), RetuneError> {
        if !semitones.is_finite() || semitones <= 0.0 {
            return Err(RetuneError::InvalidBendRange);
        }
        self.bend_range_semitones = semitones;
        Ok(())
    }

    /// Configured channels.
    #[must_use]
    pub fn channels(&self) -> &[u8] {
        &self.channels
    }

    /// Target sink's symmetric bend range in semitones.
    #[must_use]
    pub fn bend_range(&self) -> f32 {
        self.bend_range_semitones
    }

    /// Require every overlapping note to occupy its own channel.
    ///
    /// The default allocator may share a channel when all sounding notes have
    /// the same bend. MPE output enables this mode to retain independent
    /// per-note expression even when two notes begin at the same pitch.
    pub fn set_exclusive_notes(&mut self, exclusive: bool) {
        self.exclusive_notes = exclusive;
    }
}

impl Default for ChannelPool {
    fn default() -> Self {
        // Preserve the General MIDI percussion channel for drum traffic.
        Self::new((0..16).filter(|channel| *channel != 9))
    }
}

#[derive(Clone, Copy, Debug)]
struct ActiveNote {
    channel: u8,
    end_tick: Ticks,
    bend: i16,
}

#[derive(Clone, Copy, Debug)]
struct Assignment {
    start_tick: Ticks,
    end_tick: Ticks,
    channel: u8,
}

/// Fallible degree-to-MIDI realization.
///
/// The returned MIDI and pitch-bend patterns retain the source pattern name.
/// A neutral bend is emitted when the last assigned note releases from a
/// channel, unless another assigned note begins on that channel at the same
/// tick.
///
/// # Errors
///
/// Returns [`RetuneError::PoolExhausted`] when simultaneous incompatible
/// bends exceed the pool, or [`RetuneError::PitchOutOfRange`] when the
/// requested frequency cannot fit MIDI note range plus the configured bend.
pub fn try_retune(
    pattern: &Pattern<DegreeEvent>,
    tuning: &TuningTable,
    pool: &mut ChannelPool,
) -> Result<(Pattern<MidiEvent>, Pattern<PitchBendEvent>), RetuneError> {
    let mut active = Vec::<ActiveNote>::new();
    let mut assignments = Vec::<Assignment>::with_capacity(pattern.len());
    let mut notes = Vec::with_capacity(pattern.len());
    let mut bends = Vec::with_capacity(pattern.len() * 2);

    for event in pattern.events() {
        let start_tick = event.start_tick();
        active.retain(|note| note.end_tick > start_tick);

        let midi_float = 69.0
            + 12.0 * (f64::from(tuning.base_hz) / 440.0).log2()
            + tuning.degree_to_cents(event.degree()) / 100.0;
        let nearest_unclamped = midi_float.round();
        let nearest = nearest_unclamped.clamp(0.0, 127.0);
        let residual = midi_float - nearest;
        if !(0.0..=127.0).contains(&nearest_unclamped)
            || residual.abs() > f64::from(pool.bend_range_semitones)
        {
            return Err(RetuneError::PitchOutOfRange {
                degree: event.degree(),
                midi_note: midi_float,
            });
        }

        let provisional_bend = PitchBendEvent::from_semitones(
            start_tick,
            event.duration_ticks(),
            residual as f32,
            pool.bend_range_semitones,
            0,
        )
        .value();
        let channel = allocate_channel(event.channel(), provisional_bend, &active, pool).ok_or(
            RetuneError::PoolExhausted {
                tick: start_tick,
                bend: provisional_bend,
            },
        )?;
        let bend = PitchBendEvent::from_semitones(
            start_tick,
            event.duration_ticks(),
            residual as f32,
            pool.bend_range_semitones,
            channel,
        );
        let note = MidiEvent::new(
            start_tick,
            event.duration_ticks(),
            nearest as u8,
            event.velocity(),
            channel,
        )
        .expect("realization clamps MIDI fields");

        let end_tick = Event::end_tick(event);
        if end_tick > start_tick {
            active.push(ActiveNote {
                channel,
                end_tick,
                bend: bend.value(),
            });
        }
        assignments.push(Assignment {
            start_tick,
            end_tick,
            channel,
        });
        notes.push(note);
        bends.push(bend);
    }

    for assignment in &assignments {
        let another_note_controls_channel = assignments.iter().any(|other| {
            other.channel == assignment.channel
                && (other.start_tick == assignment.end_tick
                    || (other.start_tick < assignment.end_tick
                        && other.end_tick > assignment.end_tick))
        });
        if assignment.end_tick > assignment.start_tick && !another_note_controls_channel {
            bends.push(PitchBendEvent::neutral(
                assignment.end_tick,
                assignment.channel,
            ));
        }
    }

    // Multiple notes with an identical bend may share a channel and onset.
    bends.sort_by_key(|bend| (bend.start_tick(), bend.channel(), bend.value()));
    bends.dedup_by_key(|bend| (bend.start_tick(), bend.channel(), bend.value()));

    Ok((
        Pattern::from_events(notes, pattern.name.clone()),
        Pattern::from_events(bends, pattern.name.clone()),
    ))
}

/// Realize a degree pattern, panicking if the configured pool cannot
/// represent it.
///
/// # Panics
///
/// Panics under the error conditions documented by [`try_retune`].
#[must_use]
pub fn retune(
    pattern: &Pattern<DegreeEvent>,
    tuning: &TuningTable,
    pool: &mut ChannelPool,
) -> (Pattern<MidiEvent>, Pattern<PitchBendEvent>) {
    try_retune(pattern, tuning, pool).expect("degree pattern must fit retuning channel pool")
}

fn allocate_channel(
    preferred: u8,
    bend: i16,
    active: &[ActiveNote],
    pool: &mut ChannelPool,
) -> Option<u8> {
    let compatible = |channel| {
        if pool.exclusive_notes {
            !active.iter().any(|note| note.channel == channel)
        } else {
            active
                .iter()
                .filter(|note| note.channel == channel)
                .all(|note| note.bend == bend)
        }
    };

    if pool.channels.contains(&preferred) && compatible(preferred) {
        pool.cursor = (pool
            .channels
            .iter()
            .position(|ch| *ch == preferred)
            .unwrap()
            + 1)
            % pool.channels.len();
        return Some(preferred);
    }

    for offset in 0..pool.channels.len() {
        let index = (pool.cursor + offset) % pool.channels.len();
        let channel = pool.channels[index];
        if compatible(channel) {
            pool.cursor = (index + 1) % pool.channels.len();
            return Some(channel);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn degree(start: Ticks, duration: Ticks, value: i32, channel: u8) -> DegreeEvent {
        DegreeEvent::new(start, duration, value, 100, channel).unwrap()
    }

    #[test]
    fn twelve_edo_realizes_to_unbent_midi() {
        let source = Pattern::from_events([degree(0, 480, 0, 2)], "a4");
        let mut pool = ChannelPool::new([2]);
        let (notes, bends) = retune(&source, &TuningTable::edo(12), &mut pool);

        assert_eq!(notes.events()[0].pitch(), 69);
        assert_eq!(notes.events()[0].channel(), 2);
        assert_eq!(bends.events()[0].value(), 0);
        assert_eq!(bends.events().last().unwrap().start_tick(), 480);
    }

    #[test]
    fn quarter_tone_uses_nearest_note_and_residual_bend() {
        let source = Pattern::from_events([degree(0, 480, 1, 0)], "quarter-tone");
        let mut pool = ChannelPool::new([0]);
        let (notes, bends) = retune(&source, &TuningTable::edo(24), &mut pool);

        assert_eq!(notes.events()[0].pitch(), 70);
        assert_eq!(bends.events()[0].value(), -2048);
        let realized_hz = 440.0_f64
            * 2.0_f64.powf(
                (f64::from(notes.events()[0].pitch()) - 69.0
                    + f64::from(bends.events()[0].to_semitones(2.0)))
                    / 12.0,
            );
        assert!((realized_hz - f64::from(TuningTable::edo(24).degree_to_hz(1))).abs() < 0.02);
    }

    #[test]
    fn incompatible_overlapping_bends_receive_distinct_channels() {
        let source = Pattern::from_events([degree(0, 480, 1, 0), degree(0, 480, 2, 0)], "dyad");
        let mut pool = ChannelPool::new([0, 1]);
        let (notes, _) = retune(&source, &TuningTable::edo(24), &mut pool);
        assert_ne!(notes.events()[0].channel(), notes.events()[1].channel());
    }

    #[test]
    fn equal_overlapping_bends_can_share_a_channel() {
        let source = Pattern::from_events([degree(0, 480, 1, 0), degree(0, 480, 25, 0)], "octaves");
        let mut pool = ChannelPool::new([0]);
        let (notes, _) = retune(&source, &TuningTable::edo(24), &mut pool);
        assert_eq!(notes.events()[0].channel(), notes.events()[1].channel());
    }

    #[test]
    fn exhausted_pool_is_explicit() {
        let source = Pattern::from_events([degree(0, 480, 1, 0), degree(0, 480, 2, 0)], "dyad");
        let mut pool = ChannelPool::new([0]);
        assert!(matches!(
            try_retune(&source, &TuningTable::edo(24), &mut pool),
            Err(RetuneError::PoolExhausted { .. })
        ));
    }

    #[test]
    fn sequential_notes_reuse_and_reset_a_channel() {
        let source = Pattern::from_events([degree(0, 240, 1, 0), degree(240, 240, 2, 0)], "line");
        let mut pool = ChannelPool::new([0]);
        let (notes, bends) = retune(&source, &TuningTable::edo(24), &mut pool);
        assert!(notes.events().iter().all(|note| note.channel() == 0));
        assert!(
            bends
                .events()
                .iter()
                .any(|bend| bend.start_tick() == 480 && bend.value() == 0)
        );
        let at_boundary: Vec<_> = bends
            .events()
            .iter()
            .filter(|bend| bend.start_tick() == 240)
            .collect();
        assert_eq!(at_boundary.len(), 1);
        assert_eq!(at_boundary[0].duration_ticks(), 240);
    }

    proptest! {
        #[test]
        fn overlapping_assignments_never_share_incompatible_bends(
            raw in prop::collection::vec((0_i64..960, 1_i64..480, -24_i32..48), 1..12)
        ) {
            let events = raw.into_iter().map(|(start, duration, degree_value)| {
                degree(start, duration, degree_value, 0)
            });
            let source = Pattern::from_events(events, "generated");
            let mut pool = ChannelPool::default();
            let (notes, bends) =
                try_retune(&source, &TuningTable::edo(31), &mut pool).unwrap();

            let realized: Vec<_> = notes
                .events()
                .iter()
                .map(|note| {
                    let bend = bends.events().iter().find(|bend| {
                        bend.start_tick() == note.start_tick()
                            && bend.channel() == note.channel()
                            && bend.duration_ticks() > 0
                    }).expect("every note onset has a bend");
                    (note, bend.value())
                })
                .collect();

            for (index, (left, left_bend)) in realized.iter().enumerate() {
                for (right, right_bend) in realized.iter().skip(index + 1) {
                    let overlaps = left.start_tick() < Event::end_tick(*right)
                        && right.start_tick() < Event::end_tick(*left);
                    if overlaps && left.channel() == right.channel() {
                        prop_assert_eq!(left_bend, right_bend);
                    }
                }
            }
        }
    }
}
