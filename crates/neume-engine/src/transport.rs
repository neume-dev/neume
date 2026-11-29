//! Sample-accurate transport state.
//!
//! The transport is the single source of truth for "where the music
//! is right now": current tempo, current meter, whether playback is
//! running, the play-head's tick position, and an absolute sample
//! counter that the audio callback advances every block.
//!
//! All fields are atomic so the audio thread can read them without
//! locking; the UI / control thread writes via the `Transport`
//! handle methods which use SeqCst semantics for ordering.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use arc_swap::ArcSwap;
use neume_core::ticks::Ticks;

use crate::tempo_map::{ActiveRamp, TempoMap};

/// Default audio sample rate when no device-driven rate is known.
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

/// Default pulses-per-quarter used by `tick_to_sample` math.
pub const DEFAULT_PPQ: u32 = 480;

/// Default tempo in beats per minute.
pub const DEFAULT_BPM: f64 = 120.0;

/// Shared, lock-free transport state.
#[derive(Debug, Clone)]
pub struct Transport {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    /// Sample rate of the audio output. Set once at startup, never
    /// changes during a session unless the device is rebound.
    sample_rate: AtomicU32,
    /// Pulses per quarter note.
    ppq: AtomicU32,
    /// Tempo in BPM, stored as `bpm * 1e6`. Holds the most recent
    /// scalar override (from `set_bpm`) and serves as a fast path for
    /// callers that only need the head-of-map BPM. Reads of
    /// `bpm_at(tick)` route through the [`tempo_map`] when the map is
    /// non-trivial.
    tempo_micro_bpm: AtomicU64,
    /// Tempo automation map, swapped lock-free via [`ArcSwap`].
    tempo_map: ArcSwap<TempoMap>,
    /// `true` when the transport is rolling.
    playing: AtomicBool,
    /// Absolute number of audio frames the output stream has
    /// consumed since the runtime started. Monotonic.
    frame_clock: AtomicU64,
    /// Current play-head tick. Equals 0 when stopped at home.
    tick_position: AtomicU64,
    /// Beats per bar of the current meter.
    beats_per_bar: AtomicU32,
    /// Beat unit (e.g. 4 for 4/4, 8 for 6/8).
    beat_unit: AtomicU32,
    /// Authoritative grouped-cycle length in transport ticks.
    cycle_ticks: AtomicU64,
    /// Remaining frames of count-in. While non-zero, [`advance`] still
    /// emits click triggers but does **not** advance the play-head
    /// tick: the count-in keeps the transport's musical time at 0
    /// until the configured bars have elapsed.
    count_in_remaining: AtomicU64,
    /// Total frames the most recent count-in was armed for. Held so
    /// the engine can compute beat boundaries inside the count-in
    /// window. Reset to 0 when no count-in is active.
    count_in_total: AtomicU64,
}

/// The outcome of advancing the transport by one audio block.
///
/// [`Transport::advance_block`] returns the block's half-open tick
/// window together with the count-in frames the block covered, so the
/// audio driver can render both the scheduled events and the count-in
/// metronome from one authoritative window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockAdvance {
    /// First tick of the block (inclusive).
    pub start: Ticks,
    /// One past the last tick of the block (exclusive). Equals `start`
    /// while the transport is stopped or frozen during a count-in.
    pub end: Ticks,
    /// Count-in frames that had already elapsed before this block
    /// began. Zero on the first count-in block and while no count-in is
    /// armed.
    pub count_in_elapsed: u64,
    /// Count-in frames this block consumed. Zero once the count-in has
    /// elapsed and whenever no count-in is armed. The count-in click
    /// detector scans the pre-advance frame span
    /// `[count_in_elapsed, count_in_elapsed + count_in_frames)`.
    pub count_in_frames: u64,
}

/// Opaque, resource-bearing tempo replacement prepared away from the audio
/// callback. The token always owns one map Arc. After a swap it owns the
/// displaced map, so reclamation occurs wherever the token is eventually
/// dropped rather than at the real-time boundary.
#[derive(Debug)]
pub struct PreparedTempoMap {
    map: Option<Arc<TempoMap>>,
    head_micro_bpm: u64,
}

impl Transport {
    /// Construct a transport at the default tempo / meter / PPQ.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                sample_rate: AtomicU32::new(DEFAULT_SAMPLE_RATE),
                ppq: AtomicU32::new(DEFAULT_PPQ),
                tempo_micro_bpm: AtomicU64::new((DEFAULT_BPM * 1_000_000.0) as u64),
                tempo_map: ArcSwap::from_pointee(TempoMap::constant(DEFAULT_BPM)),
                playing: AtomicBool::new(false),
                frame_clock: AtomicU64::new(0),
                tick_position: AtomicU64::new(0),
                beats_per_bar: AtomicU32::new(4),
                beat_unit: AtomicU32::new(4),
                cycle_ticks: AtomicU64::new(1_920),
                count_in_remaining: AtomicU64::new(0),
                count_in_total: AtomicU64::new(0),
            }),
        }
    }

    /// Arm a count-in of `bars` bars. The count-in fires when the
    /// transport next [`play`](Self::play)s; until it elapses the
    /// play-head tick stays frozen but the frame clock advances so
    /// the click track can still tick.
    pub fn arm_count_in(&self, bars: u32) {
        if bars == 0 {
            self.inner.count_in_remaining.store(0, Ordering::SeqCst);
            self.inner.count_in_total.store(0, Ordering::SeqCst);
            return;
        }
        let frames = self.count_in_frames(bars);
        self.inner
            .count_in_remaining
            .store(frames, Ordering::SeqCst);
        self.inner.count_in_total.store(frames, Ordering::SeqCst);
    }

    /// Total frame count of the currently-armed count-in. Returns 0
    /// when no count-in is armed.
    #[must_use]
    pub fn count_in_total_frames(&self) -> u64 {
        self.inner.count_in_total.load(Ordering::SeqCst)
    }

    /// Frames in `bars` bars at the current BPM / meter / sample rate.
    #[must_use]
    pub fn count_in_frames(&self, bars: u32) -> u64 {
        if bars == 0 {
            return 0;
        }
        let sr = f64::from(self.sample_rate());
        let bpm = self.bpm().max(0.001);
        let bps = bpm / 60.0;
        let quarter_beats = self.cycle_ticks() as f64 / f64::from(self.ppq().max(1));
        let beats = f64::from(bars) * quarter_beats;
        ((beats / bps) * sr).round().max(0.0) as u64
    }

    /// Remaining count-in frames; `0` once the count-in has elapsed
    /// or when no count-in is armed.
    #[must_use]
    pub fn count_in_remaining_frames(&self) -> u64 {
        self.inner.count_in_remaining.load(Ordering::SeqCst)
    }

    /// `true` when a count-in is currently active.
    #[must_use]
    pub fn is_in_count_in(&self) -> bool {
        self.count_in_remaining_frames() > 0
    }

    /// Tempo in BPM at the **current play-head tick**. When the
    /// transport's tempo map is a constant, this is the scalar set by
    /// [`Self::set_bpm`]. When the map carries ramps or multiple
    /// points, this returns the instantaneous BPM at `self.tick()`.
    pub fn bpm(&self) -> f64 {
        self.bpm_at(self.tick())
    }

    /// Instantaneous BPM at an arbitrary tick.
    pub fn bpm_at(&self, tick: Ticks) -> f64 {
        let map = self.inner.tempo_map.load();
        map.bpm_at(tick)
    }

    /// Snapshot of an active tempo ramp at the current play-head, if
    /// one is in progress. Used by the UI to render `→ 140 in 12.0 bars`.
    pub fn active_ramp(&self) -> Option<ActiveRamp> {
        let map = self.inner.tempo_map.load();
        map.active_ramp_at(self.tick())
    }

    /// Set the tempo. Sample-accurate: takes effect on the next
    /// audio block. Collapses the [`TempoMap`] to a constant - any
    /// tempo automation in flight is overridden by the live knob,
    /// matching DAW behaviour where the user takes manual control.
    pub fn set_bpm(&self, bpm: f64) {
        let micros = (bpm * 1_000_000.0).round().max(1.0) as u64;
        self.inner.tempo_micro_bpm.store(micros, Ordering::SeqCst);
        let collapsed = TempoMap::constant(bpm);
        self.inner.tempo_map.store(Arc::new(collapsed));
    }

    /// Swap the tempo automation map. Lock-free on the audio thread:
    /// `ArcSwap` does an atomic pointer swap. Updates the cached
    /// scalar BPM to match the head of the new map.
    pub fn set_tempo_map(&self, map: TempoMap) {
        let head_bpm = map.bpm_at(0);
        self.inner.tempo_map.store(Arc::new(map));
        let micros = (head_bpm * 1_000_000.0).round().max(1.0) as u64;
        self.inner.tempo_micro_bpm.store(micros, Ordering::SeqCst);
    }

    /// Materialize a tempo-map owner for a later allocation-free swap.
    ///
    /// `TempoMap` smart constructors have already sanitized ordering, PPQ,
    /// leading-point, and ramp-boundary invariants. This method additionally
    /// computes the exact cached scalar that must be published with the map,
    /// leaving no validation or allocation for the callback.
    #[must_use]
    pub fn prepare_tempo_map(&self, map: TempoMap) -> PreparedTempoMap {
        let head_micro_bpm = (map.bpm_at(0) * 1_000_000.0).round().max(1.0) as u64;
        PreparedTempoMap {
            map: Some(Arc::new(map)),
            head_micro_bpm,
        }
    }

    /// Atomically exchange the active map with a prepared owner.
    ///
    /// This performs one `ArcSwap` exchange and one scalar atomic store. The
    /// displaced Arc is written back into `prepared`; no Arc is allocated or
    /// destroyed on this path. Reusing the same token swaps the two maps back.
    pub fn swap_prepared_tempo_map(&self, prepared: &mut PreparedTempoMap) {
        let next = prepared
            .map
            .take()
            .expect("prepared tempo token always owns one map");
        let next_head = prepared.head_micro_bpm;
        let displaced = self.inner.tempo_map.swap(next);
        prepared.head_micro_bpm = (displaced.bpm_at(0) * 1_000_000.0).round().max(1.0) as u64;
        prepared.map = Some(displaced);
        self.inner
            .tempo_micro_bpm
            .store(next_head, Ordering::SeqCst);
    }

    /// Snapshot the current tempo map. Cheap (Arc clone).
    pub fn tempo_map(&self) -> Arc<TempoMap> {
        self.inner.tempo_map.load_full()
    }

    /// Wall-clock seconds elapsed between `start_tick` and `end_tick`
    /// under the current tempo map.
    pub fn seconds_for_ticks(&self, start_tick: Ticks, end_tick: Ticks) -> f64 {
        let map = self.inner.tempo_map.load();
        map.seconds_for_ticks(start_tick, end_tick)
    }

    /// Inverse of [`Self::seconds_for_ticks`]: tick after `seconds`
    /// of wall-clock time starting at `start_tick`.
    pub fn ticks_for_seconds(&self, start_tick: Ticks, seconds: f64) -> Ticks {
        let map = self.inner.tempo_map.load();
        map.ticks_for_seconds(start_tick, seconds)
    }

    /// Current audio sample rate (frames per second).
    pub fn sample_rate(&self) -> u32 {
        self.inner.sample_rate.load(Ordering::SeqCst)
    }

    /// Bind the audio sample rate. Called once when the audio device
    /// is opened.
    pub fn set_sample_rate(&self, sr: u32) {
        self.inner.sample_rate.store(sr.max(1), Ordering::SeqCst);
    }

    /// Pulses per quarter note.
    pub fn ppq(&self) -> u32 {
        self.inner.ppq.load(Ordering::SeqCst)
    }

    /// Set the pulses-per-quarter. Only safe to change while
    /// transport is stopped.
    pub fn set_ppq(&self, ppq: u32) {
        let old = self.ppq().max(1);
        let next = ppq.max(1);
        let scaled = (i128::from(self.cycle_ticks().max(1)) * i128::from(next) / i128::from(old))
            .clamp(1, i128::from(Ticks::MAX)) as Ticks;
        self.inner.ppq.store(next, Ordering::SeqCst);
        self.set_cycle_ticks(scaled);
    }

    /// Beats per bar (numerator of the time signature).
    pub fn beats_per_bar(&self) -> u32 {
        self.inner.beats_per_bar.load(Ordering::SeqCst)
    }

    /// Beat unit (denominator of the time signature).
    pub fn beat_unit(&self) -> u32 {
        self.inner.beat_unit.load(Ordering::SeqCst)
    }

    /// Set the time signature.
    pub fn set_meter(&self, beats_per_bar: u32, beat_unit: u32) {
        self.inner
            .beats_per_bar
            .store(beats_per_bar.max(1), Ordering::SeqCst);
        self.inner
            .beat_unit
            .store(beat_unit.max(1), Ordering::SeqCst);
        let ticks = (u128::from(self.ppq()) * 4 * u128::from(beats_per_bar.max(1))
            / u128::from(beat_unit.max(1)))
        .clamp(1, Ticks::MAX as u128) as u64;
        self.inner.cycle_ticks.store(ticks, Ordering::SeqCst);
    }

    /// Authoritative ticks in the active grouped cycle.
    #[must_use]
    pub fn cycle_ticks(&self) -> Ticks {
        self.inner
            .cycle_ticks
            .load(Ordering::SeqCst)
            .min(Ticks::MAX as u64) as Ticks
    }

    /// Set the grouped-cycle length without erasing the displayed time signature.
    pub fn set_cycle_ticks(&self, cycle_ticks: Ticks) {
        self.inner
            .cycle_ticks
            .store(cycle_ticks.max(1) as u64, Ordering::SeqCst);
    }

    /// Zero-based cycle index and tick offset within that cycle.
    #[must_use]
    pub fn bar_position(&self) -> (u64, Ticks) {
        let cycle = self.cycle_ticks().max(1);
        let tick = self.tick().max(0);
        ((tick / cycle) as u64, tick.rem_euclid(cycle))
    }

    /// `true` if the transport is rolling.
    pub fn is_playing(&self) -> bool {
        self.inner.playing.load(Ordering::SeqCst)
    }

    /// Start playback. Idempotent.
    pub fn play(&self) {
        self.inner.playing.store(true, Ordering::SeqCst);
    }

    /// Stop playback. The tick position is preserved so a later
    /// `play` resumes from here; call [`rewind`] to reset to 0.
    pub fn stop(&self) {
        self.inner.playing.store(false, Ordering::SeqCst);
    }

    /// Rewind the play-head to the bar 0.
    pub fn rewind(&self) {
        self.inner.tick_position.store(0, Ordering::SeqCst);
    }

    /// Current tick position.
    pub fn tick(&self) -> Ticks {
        self.inner.tick_position.load(Ordering::SeqCst) as Ticks
    }

    /// Override the play-head tick position. Sample-accurate.
    pub fn set_tick(&self, tick: Ticks) {
        self.inner
            .tick_position
            .store(tick.max(0) as u64, Ordering::SeqCst);
    }

    /// Absolute frame counter.
    pub fn frame(&self) -> u64 {
        self.inner.frame_clock.load(Ordering::SeqCst)
    }

    /// Advance the transport by `frames` audio frames and report the
    /// block's [`BlockAdvance`]. Called by the audio driver once per
    /// block; the returned window - the half-open tick interval
    /// `[start, end)` together with the count-in frame span the block
    /// covered - is the single source of truth the block callback
    /// renders against. The tick interval is empty (`start == end`)
    /// when stopped, frozen during a count-in, or when `frames == 0`.
    ///
    /// Honours the tempo map: a block straddling a ramp advances the
    /// play-head by the integral of `bpm_at(tick)` over the block's
    /// wall-clock duration, not by a single scalar BPM.
    pub fn advance_block(&self, frames: u32) -> BlockAdvance {
        let start = self.tick();
        self.inner
            .frame_clock
            .fetch_add(u64::from(frames), Ordering::SeqCst);
        if !self.is_playing() || frames == 0 {
            return BlockAdvance {
                start,
                end: start,
                count_in_elapsed: 0,
                count_in_frames: 0,
            };
        }
        // Count-in: while frames remain, freeze the play-head tick. We
        // decrement the count-in counter by `frames` (clamped) so the
        // remainder of the block (if any) advances normally. `remaining`
        // is the count-in budget before this block; `consumed` is what
        // this block takes from it, and `count_in_elapsed` is how far
        // into the count-in the block starts. The click detector needs
        // this pre-advance span because the counter is decremented here
        // before the callback runs.
        let total = self.inner.count_in_total.load(Ordering::SeqCst);
        let remaining = self.inner.count_in_remaining.load(Ordering::SeqCst);
        let consumed = remaining.min(u64::from(frames));
        if consumed > 0 {
            self.inner
                .count_in_remaining
                .store(remaining - consumed, Ordering::SeqCst);
        }
        let count_in_elapsed = total.saturating_sub(remaining);
        let active_frames = u64::from(frames) - consumed;
        if active_frames == 0 {
            return BlockAdvance {
                start,
                end: start,
                count_in_elapsed,
                count_in_frames: consumed,
            };
        }
        // Tempo-map-aware advance: integrate `bpm_at(tick)` over the
        // block's wall-clock duration so ramps contribute correctly.
        let sr = self.sample_rate();
        let seconds = active_frames as f64 / f64::from(sr.max(1));
        let end = self.ticks_for_seconds(start, seconds);
        let end = end.max(start);
        self.inner.tick_position.store(end as u64, Ordering::SeqCst);
        BlockAdvance {
            start,
            end,
            count_in_elapsed,
            count_in_frames: consumed,
        }
    }

    /// Advance the transport by `frames` audio frames, returning the
    /// half-open tick interval `[start_tick, end_tick)` the block
    /// covered. A thin projection of [`advance_block`] for callers that
    /// only need the tick window; the interval is empty (`start == end`)
    /// when stopped, frozen during a count-in, or when `frames == 0`.
    pub fn advance(&self, frames: u32) -> (Ticks, Ticks) {
        let adv = self.advance_block(frames);
        (adv.start, adv.end)
    }

    /// Convert a tick value to an absolute frame offset under the
    /// current sample rate / tempo map / PPQ. Integrates the tempo
    /// map from tick 0 so ramps contribute correctly.
    pub fn tick_to_frames(&self, ticks: Ticks) -> u64 {
        let seconds = self.seconds_for_ticks(0, ticks.max(0));
        let sr = f64::from(self.sample_rate());
        (seconds * sr).round().max(0.0) as u64
    }
}

impl Default for Transport {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert `frames` audio frames into a tick count under the given
/// sample rate, tempo, and PPQ. Always non-negative.
#[must_use]
pub fn frames_to_ticks(frames: u32, sample_rate: u32, bpm: f64, ppq: u32) -> Ticks {
    let sr = f64::from(sample_rate.max(1));
    let ppq_f = f64::from(ppq.max(1));
    let seconds = f64::from(frames) / sr;
    let ticks = seconds * bpm.max(0.001) * ppq_f / 60.0;
    ticks.round().max(0.0) as Ticks
}

/// Convert `ticks` into a frame count under the given sample rate /
/// tempo / PPQ. Always non-negative.
#[must_use]
pub fn ticks_to_frames(ticks: Ticks, sample_rate: u32, bpm: f64, ppq: u32) -> u64 {
    let sr = f64::from(sample_rate.max(1));
    let ppq_f = f64::from(ppq.max(1));
    let seconds = (ticks as f64) * 60.0 / (bpm.max(0.001) * ppq_f);
    (seconds * sr).round().max(0.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_transport_idle() {
        let t = Transport::new();
        assert!(!t.is_playing());
        assert_eq!(t.tick(), 0);
        assert_eq!(t.frame(), 0);
        assert!((t.bpm() - DEFAULT_BPM).abs() < 1e-6);
        assert_eq!(t.sample_rate(), DEFAULT_SAMPLE_RATE);
        assert_eq!(t.ppq(), DEFAULT_PPQ);
    }

    #[test]
    fn play_then_advance_moves_ticks() {
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.play();
        // 24_000 frames at 48 kHz / 120 BPM = 0.5 s = 1 beat = 480
        // ticks.
        let (s, e) = t.advance(24_000);
        assert_eq!(s, 0);
        assert_eq!(e, 480);
        assert_eq!(t.frame(), 24_000);
    }

    #[test]
    fn stopped_transport_keeps_position() {
        let t = Transport::new();
        t.set_tick(960);
        t.advance(48_000);
        assert_eq!(t.tick(), 960);
        // Frame clock still advances so wall-clock timing isn't lost.
        assert_eq!(t.frame(), 48_000);
    }

    #[test]
    fn tick_to_frames_inverts_frames_to_ticks_within_rounding() {
        let f = ticks_to_frames(480, 48_000, 120.0, 480);
        let back = frames_to_ticks(f as u32, 48_000, 120.0, 480);
        assert!((back as i64 - 480).abs() <= 1);
    }

    #[test]
    fn meter_round_trip() {
        let t = Transport::new();
        t.set_meter(7, 8);
        assert_eq!(t.beats_per_bar(), 7);
        assert_eq!(t.beat_unit(), 8);
    }

    #[test]
    fn grouped_cycle_drives_bar_position_and_count_in_length() {
        let t = Transport::new();
        t.set_meter(7, 8);
        t.set_cycle_ticks(7 * 240);
        t.set_tick(7 * 240 + 120);
        assert_eq!(t.bar_position(), (1, 120));
        // 7/8 is 3.5 quarter-note beats. At 120 BPM and 48 kHz one
        // cycle lasts 1.75 seconds.
        assert_eq!(t.count_in_frames(1), 84_000);
    }

    #[test]
    fn state_transition_play_then_stop() {
        let t = Transport::new();
        assert!(!t.is_playing());
        t.play();
        assert!(t.is_playing());
        t.stop();
        assert!(!t.is_playing());
    }

    #[test]
    fn state_transition_stop_then_play() {
        let t = Transport::new();
        t.stop();
        assert!(!t.is_playing());
        t.play();
        assert!(t.is_playing());
    }

    #[test]
    fn state_transition_play_then_rewind_keeps_playing() {
        // Documented behavior: `rewind` resets the tick position to 0
        // but does NOT change the playing state. A rewind while
        // playing leaves the transport rolling from tick 0.
        let t = Transport::new();
        t.play();
        t.set_tick(1234);
        t.rewind();
        assert_eq!(t.tick(), 0);
        assert!(t.is_playing(), "rewind must not stop the transport");
    }

    #[test]
    fn state_transition_stop_then_rewind() {
        let t = Transport::new();
        t.set_tick(5000);
        t.stop();
        t.rewind();
        assert_eq!(t.tick(), 0);
        assert!(!t.is_playing());
    }

    #[test]
    fn frame_tick_round_trip_combos() {
        let combos: &[(u32, f64, u32)] = &[
            (48_000, 120.0, 480),
            (44_100, 92.5, 960),
            (96_000, 60.0, 480),
        ];
        let sample_ticks: &[Ticks] = &[0, 1, 120, 480, 1920, 7680];
        for &(sr, bpm, ppq) in combos {
            for &t in sample_ticks {
                let frames = ticks_to_frames(t, sr, bpm, ppq);
                // u64 -> u32 narrowing is safe for these block sizes.
                let back = frames_to_ticks(frames as u32, sr, bpm, ppq);
                let diff = (back - t).abs();
                assert!(
                    diff <= 1,
                    "round-trip lost > 1 tick at sr={sr} bpm={bpm} ppq={ppq} t={t}: got {back}",
                );
            }
        }
    }

    #[test]
    fn monotonic_tick_under_concurrent_advance() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;

        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.play();

        let done = Arc::new(AtomicBool::new(false));

        let writer_t = t.clone();
        let writer_done = Arc::clone(&done);
        let writer = thread::spawn(move || {
            for _ in 0..1_000 {
                writer_t.advance(64);
            }
            writer_done.store(true, Ordering::SeqCst);
        });

        let reader_t = t.clone();
        let reader_done = Arc::clone(&done);
        let reader = thread::spawn(move || {
            let mut last: Ticks = 0;
            let mut reads = 0u64;
            // Keep polling until the writer signals done, then do a
            // final read to capture the post-loop value.
            loop {
                let cur = reader_t.tick();
                assert!(
                    cur >= last,
                    "tick went backwards: {last} -> {cur} after {reads} reads",
                );
                last = cur;
                reads += 1;
                if reader_done.load(Ordering::SeqCst) {
                    let final_tick = reader_t.tick();
                    assert!(final_tick >= last);
                    break;
                }
            }
        });

        writer.join().expect("writer thread panicked");
        reader.join().expect("reader thread panicked");
    }

    #[test]
    fn set_sample_rate_propagates_to_conversion() {
        let t = Transport::new();
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.set_sample_rate(48_000);
        let f48 = t.tick_to_frames(480);
        t.set_sample_rate(96_000);
        let f96 = t.tick_to_frames(480);
        assert_eq!(f48, 24_000);
        assert_eq!(f96, 48_000);
        assert_eq!(t.sample_rate(), 96_000);
    }

    #[test]
    fn set_bpm_propagates() {
        let t = Transport::new();
        t.set_bpm(60.0);
        assert!((t.bpm() - 60.0).abs() < 1e-6);
        t.set_bpm(150.0);
        assert!((t.bpm() - 150.0).abs() < 1e-6);
    }

    #[test]
    fn prepared_tempo_swap_keeps_map_and_scalar_consistent() {
        let t = Transport::new();
        let mut prepared = t.prepare_tempo_map(TempoMap::constant(137.25));

        t.swap_prepared_tempo_map(&mut prepared);

        assert!((t.bpm_at(0) - 137.25).abs() < 1e-9);
        assert_eq!(t.inner.tempo_micro_bpm.load(Ordering::SeqCst), 137_250_000);
    }

    #[test]
    fn prepared_tempo_token_supports_repeated_owner_swaps() {
        let t = Transport::new();
        let mut prepared = t.prepare_tempo_map(TempoMap::constant(91.0));

        t.swap_prepared_tempo_map(&mut prepared);
        assert!((t.bpm() - 91.0).abs() < 1e-9);
        t.swap_prepared_tempo_map(&mut prepared);
        assert!((t.bpm() - DEFAULT_BPM).abs() < 1e-9);
        t.swap_prepared_tempo_map(&mut prepared);
        assert!((t.bpm() - 91.0).abs() < 1e-9);
    }

    #[test]
    fn prepared_tempo_swap_retains_both_arc_owners() {
        let t = Transport::new();
        let old = t.tempo_map();
        let mut prepared = t.prepare_tempo_map(TempoMap::constant(77.0));
        let candidate = Arc::downgrade(prepared.map.as_ref().expect("prepared map"));
        let old_count_before = Arc::strong_count(&old);

        t.swap_prepared_tempo_map(&mut prepared);

        assert_eq!(Arc::strong_count(&old), old_count_before);
        assert_eq!(candidate.strong_count(), 1, "transport owns candidate Arc");
        assert!(Arc::ptr_eq(
            &old,
            prepared.map.as_ref().expect("displaced map retained")
        ));
    }

    #[test]
    fn set_meter_propagates() {
        let t = Transport::new();
        t.set_meter(6, 8);
        assert_eq!(t.beats_per_bar(), 6);
        assert_eq!(t.beat_unit(), 8);
        t.set_meter(3, 4);
        assert_eq!(t.beats_per_bar(), 3);
        assert_eq!(t.beat_unit(), 4);
    }

    #[test]
    fn extreme_meter_saturates_cycle_without_signed_wraparound() {
        let t = Transport::new();
        t.set_ppq(u32::MAX);
        t.set_meter(u32::MAX, 1);

        assert_eq!(t.cycle_ticks(), Ticks::MAX);
        assert!(t.cycle_ticks().is_positive());

        t.set_tick(Ticks::MAX - 1);
        assert_eq!(t.bar_position(), (0, Ticks::MAX - 1));
        t.set_tick(Ticks::MAX);
        assert_eq!(t.bar_position(), (1, 0));
    }

    #[test]
    fn set_sample_rate_clamps_zero_to_one() {
        let t = Transport::new();
        t.set_sample_rate(0);
        assert_eq!(t.sample_rate(), 1);
    }

    #[test]
    fn arm_count_in_freezes_tick_until_consumed() {
        // 2 bars at 120 BPM 4/4 @ 48 kHz = 4 beats / 2 bps * sr.
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.set_meter(4, 4);
        t.arm_count_in(2);
        let frames = t.count_in_frames(2);
        assert_eq!(frames, 192_000);
        t.play();
        // Pump 192_000 frames in one shot; tick must remain 0 because
        // the entire block is consumed by count-in.
        t.advance(192_000);
        assert_eq!(t.tick(), 0);
        assert_eq!(t.count_in_remaining_frames(), 0);
        // The next block advances ticks normally.
        let (_s, e) = t.advance(1024);
        assert!(e > 0);
    }

    #[test]
    fn advance_block_reports_pre_advance_count_in_span() {
        // 1 bar at 120 BPM 4/4 @ 48 kHz = 96_000 count-in frames. Each
        // block must report the count-in frames elapsed BEFORE it plus
        // the frames it consumed, so the caller can scan the correct
        // pre-advance range even though `advance_block` has already
        // decremented the remaining counter.
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.set_meter(4, 4);
        t.arm_count_in(1);
        t.play();

        // First fully-frozen block: elapsed 0, consumes the whole block,
        // and does not advance the play-head.
        let a0 = t.advance_block(512);
        assert_eq!(a0.count_in_elapsed, 0);
        assert_eq!(a0.count_in_frames, 512);
        assert_eq!(a0.start, a0.end);

        // Second block starts 512 frames into the count-in.
        let a1 = t.advance_block(512);
        assert_eq!(a1.count_in_elapsed, 512);
        assert_eq!(a1.count_in_frames, 512);
        assert_eq!(a1.start, a1.end);

        // Jump to the block that finishes the count-in. 96_000 total,
        // 1_024 already consumed, so 94_976 remain: a 96_000-frame block
        // consumes the final 94_976 count-in frames and then advances the
        // play-head with the leftover 1_024 frames (~20 ticks).
        let a2 = t.advance_block(96_000);
        assert_eq!(a2.count_in_elapsed, 1_024);
        assert_eq!(a2.count_in_frames, 94_976);
        assert!(a2.end > a2.start, "leftover frames must advance the head");
        assert_eq!(t.count_in_remaining_frames(), 0);

        // Past the count-in there are no more count-in frames to report.
        let a3 = t.advance_block(512);
        assert_eq!(a3.count_in_frames, 0);
    }

    #[test]
    fn arm_count_in_zero_is_immediate_play() {
        let t = Transport::new();
        t.set_sample_rate(48_000);
        t.set_bpm(120.0);
        t.set_ppq(480);
        t.arm_count_in(0);
        t.play();
        let (s, e) = t.advance(24_000);
        assert_eq!(s, 0);
        assert!(e > 0);
    }

    #[test]
    fn set_ppq_clamps_zero_to_one() {
        let t = Transport::new();
        t.set_ppq(0);
        assert_eq!(t.ppq(), 1);
    }
}
