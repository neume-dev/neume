//! Per-voice musical clocks over a shared wall-clock timebase.
//!
//! [`VoiceClock`] keeps an independent [`TempoMap`] and advances it in seconds,
//! so several voices can run at different tempi while sharing the same audio
//! callback. Tick conversion between clocks always goes through wall-clock
//! seconds and therefore remains exact, within the one-tick tolerance of
//! [`TempoMap::ticks_for_seconds`], for constant and ramped maps alike.
//!
//! The current [`Warp`] carrier represents exact rational scales but cannot
//! encode a general tempo ramp. [`VoiceClock::transfer_warp`] is consequently
//! checked: it returns a rational transfer for constant maps and reports a
//! [`ClockTransferError`] for maps that vary over time.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use neume_core::{TickRange, Ticks, Warp};

use crate::StreamSource;
use neume_engine::{Scheduler, TempoMap};

/// Largest non-negative tick represented by a rational clock transfer.
///
/// Voice clocks operate on non-negative transport ticks. Keeping the projection
/// finite avoids arithmetic overflow in `Warp` while covering more than one
/// million bars at the default PPQ.
pub const TRANSFER_HORIZON_TICKS: Ticks = i32::MAX as Ticks;

/// Why two voice clocks could not be projected into a rational [`Warp`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClockTransferError {
    /// At least one map changes tempo, which requires a piecewise transfer
    /// representation not currently exposed by [`Warp`].
    NonConstantTempo,
    /// The ratio between the two constant tick rates could not be represented
    /// by a bounded positive rational without losing meaningful precision.
    UnrepresentableRatio,
}

impl fmt::Display for ClockTransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonConstantTempo => f.write_str("clock transfer requires constant tempo maps"),
            Self::UnrepresentableRatio => {
                f.write_str("clock rate ratio has no sufficiently precise rational projection")
            }
        }
    }
}

impl Error for ClockTransferError {}

/// A per-voice monotone map from shared seconds to voice-local ticks.
#[derive(Clone, Debug)]
pub struct VoiceClock {
    map: Arc<TempoMap>,
    cursor: Ticks,
}

impl VoiceClock {
    /// Construct a voice clock at local tick zero.
    #[must_use]
    pub const fn new(map: Arc<TempoMap>) -> Self {
        Self { map, cursor: 0 }
    }

    /// Borrow the immutable tempo map backing this clock.
    #[must_use]
    pub fn tempo_map(&self) -> &TempoMap {
        &self.map
    }

    /// Clone the shared tempo-map handle.
    #[must_use]
    pub fn tempo_map_arc(&self) -> Arc<TempoMap> {
        Arc::clone(&self.map)
    }

    /// Current voice-local tick.
    #[must_use]
    pub const fn cursor(&self) -> Ticks {
        self.cursor
    }

    /// Advance by a duration on the shared seconds line.
    ///
    /// Returns the half-open local tick window covered by this block. Negative
    /// and non-finite durations are treated as zero-length advances.
    pub fn advance_seconds(&mut self, dt: f64) -> (Ticks, Ticks) {
        let start = self.cursor;
        if !dt.is_finite() || dt <= 0.0 {
            return (start, start);
        }
        let end = self.map.ticks_for_seconds(start, dt).max(start);
        self.cursor = end;
        (start, end)
    }

    /// Seek to an absolute instant on the shared seconds line.
    ///
    /// Negative and non-finite positions seek to tick zero.
    pub fn seek_seconds(&mut self, seconds: f64) {
        self.cursor = if seconds.is_finite() && seconds > 0.0 {
            self.map.ticks_for_seconds(0, seconds).max(0)
        } else {
            0
        };
    }

    /// Convert a local tick to the master tick at the same instant.
    #[must_use]
    pub fn to_master(&self, master: &TempoMap, local: Ticks) -> Ticks {
        if local <= 0 {
            return 0;
        }
        let seconds = self.map.seconds_for_ticks(0, local);
        master.ticks_for_seconds(0, seconds)
    }

    /// Convert a master tick to the local tick at the same instant.
    #[must_use]
    pub fn from_master(&self, master: &TempoMap, master_tick: Ticks) -> Ticks {
        if master_tick <= 0 {
            return 0;
        }
        let seconds = master.seconds_for_ticks(0, master_tick);
        self.map.ticks_for_seconds(0, seconds)
    }

    /// Project the transfer from this clock to `other` into an exact rational
    /// [`Warp`] over [`TRANSFER_HORIZON_TICKS`].
    ///
    /// `master` names the shared seconds reference and makes the intended
    /// clock groupoid explicit. It does not change the ratio because the master
    /// conversion cancels when composing source-to-master and master-to-target.
    ///
    /// # Errors
    ///
    /// Returns [`ClockTransferError::NonConstantTempo`] if either local map
    /// varies over time. Returns [`ClockTransferError::UnrepresentableRatio`]
    /// when a constant tick-rate ratio cannot be represented precisely by the
    /// bounded rational projection.
    pub fn transfer_warp(
        &self,
        _master: &TempoMap,
        other: &VoiceClock,
    ) -> Result<Warp, ClockTransferError> {
        // The shared master cancels from source -> master -> target. Comparing
        // the local maps directly also catches identity exactly when Arc
        // handles differ.
        if self.map.as_ref() == other.map.as_ref() {
            return Ok(Warp::identity());
        }

        let source_rate = constant_tick_rate(&self.map)?;
        let target_rate = constant_tick_rate(&other.map)?;
        let ratio = target_rate / source_rate;
        let (numerator, denominator) =
            rational_approximation(ratio).ok_or(ClockTransferError::UnrepresentableRatio)?;

        if numerator == denominator {
            return Ok(Warp::identity());
        }
        TRANSFER_HORIZON_TICKS
            .checked_mul(numerator)
            .ok_or(ClockTransferError::UnrepresentableRatio)?;
        Ok(Warp::scale(
            numerator,
            denominator,
            TickRange::new(0, TRANSFER_HORIZON_TICKS),
        ))
    }
}

/// A coalgebraic stream paired with its independent voice clock.
pub struct ClockedSource {
    clock: VoiceClock,
    source: StreamSource,
}

impl ClockedSource {
    /// Pair a clock with a stream, aligning the stream cursor to the clock.
    #[must_use]
    pub fn new(clock: VoiceClock, mut source: StreamSource) -> Self {
        source.seek(clock.cursor());
        Self { clock, source }
    }

    /// Borrow the voice clock.
    #[must_use]
    pub const fn clock(&self) -> &VoiceClock {
        &self.clock
    }

    /// Borrow the underlying stream source.
    #[must_use]
    pub const fn source(&self) -> &StreamSource {
        &self.source
    }

    /// Seek the clock and stream together on the shared seconds line.
    pub fn seek_seconds(&mut self, seconds: f64) {
        self.clock.seek_seconds(seconds);
        self.source.seek(self.clock.cursor());
    }

    /// Advance one wall-clock block and schedule the corresponding local span.
    ///
    /// Returns the number of musical events emitted by the stream. Each event
    /// contributes a NoteOn and NoteOff entry to the scheduler.
    pub fn advance_seconds(&mut self, scheduler: &mut Scheduler, dt: f64) -> usize {
        let (_, end) = self.clock.advance_seconds(dt);
        // StreamSource may read one complete coalgebra step past `end`. Keep
        // that read-ahead cursor: rewinding it to the exact block boundary
        // would query the same step repeatedly when audio blocks are narrower
        // than the stream's step size.
        self.source.advance(scheduler, end)
    }

    /// Split the adapter back into its clock and stream source.
    #[must_use]
    pub fn into_parts(self) -> (VoiceClock, StreamSource) {
        (self.clock, self.source)
    }
}

fn constant_tick_rate(map: &TempoMap) -> Result<f64, ClockTransferError> {
    let mut points = map.points();
    let Some(first) = points.next() else {
        return Err(ClockTransferError::NonConstantTempo);
    };
    let bpm = first.bpm;
    let same = |value: f64| (value - bpm).abs() <= f64::EPSILON * bpm.abs().max(1.0) * 8.0;
    if first
        .ramp
        .as_ref()
        .is_some_and(|ramp| !same(ramp.target_bpm))
        || points.any(|point| {
            !same(point.bpm)
                || point
                    .ramp
                    .as_ref()
                    .is_some_and(|ramp| !same(ramp.target_bpm))
        })
    {
        return Err(ClockTransferError::NonConstantTempo);
    }
    Ok(bpm * f64::from(map.ppq()) / 60.0)
}

fn rational_approximation(value: f64) -> Option<(i64, i64)> {
    const MAX_DENOMINATOR: i64 = 1_000_000;
    const RELATIVE_TOLERANCE: f64 = 1.0e-9;

    if !value.is_finite() || value <= 0.0 {
        return None;
    }

    let mut x = value;
    let mut previous_numerator = 0_i64;
    let mut numerator = 1_i64;
    let mut previous_denominator = 1_i64;
    let mut denominator = 0_i64;

    for _ in 0..64 {
        let integer = x.floor();
        if integer > i64::MAX as f64 {
            return None;
        }
        let coefficient = integer as i64;
        let next_numerator = coefficient
            .checked_mul(numerator)?
            .checked_add(previous_numerator)?;
        let next_denominator = coefficient
            .checked_mul(denominator)?
            .checked_add(previous_denominator)?;
        if next_denominator > MAX_DENOMINATOR {
            break;
        }

        previous_numerator = numerator;
        numerator = next_numerator;
        previous_denominator = denominator;
        denominator = next_denominator;

        let approximation = numerator as f64 / denominator as f64;
        if ((approximation - value) / value).abs() <= RELATIVE_TOLERANCE {
            return Some((numerator, denominator));
        }
        let fraction = x - integer;
        if fraction.abs() <= f64::EPSILON {
            break;
        }
        x = fraction.recip();
    }

    if denominator > 0 {
        let approximation = numerator as f64 / denominator as f64;
        (((approximation - value) / value).abs() <= RELATIVE_TOLERANCE)
            .then_some((numerator, denominator))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::time_pattern::StreamStep;
    use neume_core::{Ease, MidiEvent, QUARTER};

    use neume_engine::TempoPoint;

    fn pulse(destination: &str) -> StreamSource {
        StreamSource::from_query(
            |cursor| StreamStep {
                events: vec![
                    MidiEvent::new(cursor, QUARTER / 2, 60, 100, 0).expect("valid pulse event"),
                ],
                step_ticks: QUARTER,
            },
            destination,
        )
    }

    #[test]
    fn advance_seconds_is_monotone() {
        let mut clock = VoiceClock::new(Arc::new(TempoMap::constant(137.5)));
        let mut previous = 0;
        for dt in [0.001, 0.01, 0.1, 0.5, 1.0] {
            let (start, end) = clock.advance_seconds(dt);
            assert_eq!(start, previous);
            assert!(end >= start);
            previous = end;
        }
        let (start, end) = clock.advance_seconds(f64::NAN);
        assert_eq!((start, end), (previous, previous));
    }

    #[test]
    fn master_conversion_round_trips_constant_and_ramped_maps() {
        let master = TempoMap::new(
            480,
            vec![
                TempoPoint::ramp(0, 120.0, QUARTER * 8, 150.0, Ease::EaseInOut),
                TempoPoint::constant(QUARTER * 8, 150.0),
            ],
        );
        let voices = [
            TempoMap::constant(90.0),
            TempoMap::new(
                480,
                vec![
                    TempoPoint::ramp(0, 180.0, QUARTER * 6, 110.0, Ease::Linear),
                    TempoPoint::constant(QUARTER * 6, 110.0),
                ],
            ),
        ];

        for map in voices {
            let clock = VoiceClock::new(Arc::new(map));
            for tick in [0, 1, 120, 479, 960, 2_401, 7_680] {
                let master_tick = clock.to_master(&master, tick);
                let recovered = clock.from_master(&master, master_tick);
                assert!(
                    (recovered - tick).abs() <= 1,
                    "{tick} -> {master_tick} -> {recovered}"
                );
            }
        }
    }

    #[test]
    fn identity_transfer_is_the_warp_identity() {
        let map = Arc::new(TempoMap::constant(120.0));
        let clock = VoiceClock::new(Arc::clone(&map));
        let identity = clock
            .transfer_warp(&map, &clock)
            .expect("identity is representable");
        assert_eq!(identity, Warp::identity());
    }

    #[test]
    fn constant_three_to_two_transfer_has_expected_master_spacing() {
        let master = TempoMap::constant(120.0);
        let reference = VoiceClock::new(Arc::new(TempoMap::constant(120.0)));
        let faster = VoiceClock::new(Arc::new(TempoMap::constant(180.0)));
        let transfer = faster
            .transfer_warp(&master, &reference)
            .expect("constant ratio is representable");

        assert_eq!(faster.to_master(&master, QUARTER), 320);
        assert_eq!(transfer.apply(QUARTER), 320);
    }

    #[test]
    fn ramp_transfer_refuses_an_inexact_warp_projection() {
        let master = TempoMap::constant(120.0);
        let ramp = TempoMap::new(
            480,
            vec![TempoPoint::ramp(0, 120.0, QUARTER * 4, 180.0, Ease::Linear)],
        );
        let source = VoiceClock::new(Arc::new(ramp));
        let target = VoiceClock::new(Arc::new(master.clone()));
        assert_eq!(
            source.transfer_warp(&master, &target),
            Err(ClockTransferError::NonConstantTempo)
        );
    }

    #[test]
    fn constant_transfer_remains_exact_over_a_ramped_master() {
        let master = TempoMap::new(
            480,
            vec![TempoPoint::ramp(
                0,
                90.0,
                QUARTER * 4,
                180.0,
                Ease::EaseInOut,
            )],
        );
        let source = VoiceClock::new(Arc::new(TempoMap::constant(120.0)));
        let target = VoiceClock::new(Arc::new(TempoMap::constant(180.0)));
        let transfer = source
            .transfer_warp(&master, &target)
            .expect("the common master cancels from a constant clock transfer");
        assert_eq!(transfer.apply(QUARTER), QUARTER * 3 / 2);
    }

    #[test]
    fn clocked_source_three_to_two_golden() {
        let mut reference = ClockedSource::new(
            VoiceClock::new(Arc::new(TempoMap::constant(120.0))),
            pulse("reference"),
        );
        let mut faster = ClockedSource::new(
            VoiceClock::new(Arc::new(TempoMap::constant(180.0))),
            pulse("faster"),
        );
        let mut reference_scheduler = Scheduler::new();
        let mut faster_scheduler = Scheduler::new();

        // Four 4/4 bars at 120 BPM take eight seconds.
        let reference_events = reference.advance_seconds(&mut reference_scheduler, 8.0);
        let faster_events = faster.advance_seconds(&mut faster_scheduler, 8.0);

        assert_eq!(reference.clock().cursor(), QUARTER * 16);
        assert_eq!(faster.clock().cursor(), QUARTER * 24);
        assert_eq!(reference_events, 16);
        assert_eq!(faster_events, 24);
        assert_eq!(faster_events * 2, reference_events * 3);
        assert_eq!(reference_scheduler.len(), reference_events * 2);
        assert_eq!(faster_scheduler.len(), faster_events * 2);
    }

    #[test]
    fn clocked_source_seek_keeps_both_cursors_aligned() {
        let mut source = ClockedSource::new(
            VoiceClock::new(Arc::new(TempoMap::constant(180.0))),
            pulse("voice"),
        );
        source.seek_seconds(1.0);
        assert_eq!(source.clock().cursor(), QUARTER * 3);
        assert_eq!(source.source().cursor(), QUARTER * 3);
    }

    #[test]
    fn narrow_blocks_do_not_requery_a_read_ahead_stream_step() {
        let mut source = ClockedSource::new(
            VoiceClock::new(Arc::new(TempoMap::constant(120.0))),
            pulse("voice"),
        );
        let mut scheduler = Scheduler::new();
        let emitted: usize = (0..6)
            .map(|_| source.advance_seconds(&mut scheduler, 0.1))
            .sum();

        // Six blocks cover 576 ticks. The quarter-step stream is queried at
        // ticks 0 and 480, once each, rather than once per narrow audio block.
        assert_eq!(source.clock().cursor(), 576);
        assert_eq!(source.source().cursor(), 960);
        assert_eq!(emitted, 2);
        assert_eq!(scheduler.len(), 4);
    }
}
