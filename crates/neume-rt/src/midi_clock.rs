//! MIDI clock master / slave with a 2nd-order software PLL.
//!
//! Two responsibilities live here:
//!
//! - [`ClockOutScheduler`] - the master side. Given the audio
//!   thread's per-block call (block start frame, sample rate, BPM,
//!   block size in frames) it emits the exact set of 0xF8 timing
//!   clock bytes that should be sent during the block, each stamped
//!   with a sub-block frame offset. It also synthesises 0xFA / 0xFB /
//!   0xFC and 0xF2 Song Position Pointer messages on transport
//!   transitions, and can be configured to omit transport messages.
//!
//! - [`ClockInPll`] - the slave side. Given a stream of timestamps
//!   for incoming 0xF8 bytes (in audio frames, monotonic), the PLL
//!   estimates the master's tempo (BPM) and tracks its phase. The
//!   industry-standard topology is a 2nd-order loop: a proportional
//!   path adjusts the phase, an integral path tracks the frequency.
//!   The `bandwidth` knob sets the loop's natural frequency, which
//!   trades off jitter rejection (low) against responsiveness to real
//!   tempo changes (high). When the estimated BPM disagrees with the
//!   live transport BPM by more than 5% the slave applies a one-shot
//!   snap (industry-standard "drift" recovery), then resumes
//!   tracking.
//!
//! The wire-level MIDI bytes are defined as constants on the module
//! to avoid magic numbers throughout the runtime.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

use crate::midi_out::{MidiMessage, MidiSink};
use neume_engine::transport::Transport;

/// `0xF8` - 24 PPQ timing clock byte.
pub const MIDI_CLOCK: u8 = 0xF8;
/// `0xFA` - transport start.
pub const MIDI_START: u8 = 0xFA;
/// `0xFB` - transport continue.
pub const MIDI_CONTINUE: u8 = 0xFB;
/// `0xFC` - transport stop.
pub const MIDI_STOP: u8 = 0xFC;
/// `0xF2` - Song Position Pointer (3 bytes total: 0xF2 + 14-bit LSB,
/// MSB count of MIDI beats == sixteenth notes since song start).
pub const MIDI_SPP: u8 = 0xF2;

/// MIDI clock master / slave role.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClockRole {
    /// Generate clock + transport on a port.
    Master,
    /// Receive clock + transport from a port and slave the transport.
    Slave,
}

/// Configuration for a single MIDI-clock binding.
///
/// Aggregates the four DSL forms (`master`/`slave`, `send-transport`,
/// `pll-bandwidth`, `offset-ms`) into one struct that the live runtime
/// applies on session load.
#[derive(Clone, Debug, PartialEq)]
pub struct MidiClockConfig {
    /// Master or slave.
    pub role: ClockRole,
    /// Port substring (case-insensitive match against the OS list).
    pub port: String,
    /// `true` to send 0xFA / 0xFB / 0xFC / 0xF2 transport messages
    /// alongside 0xF8 clock bytes (master side). Default `true`.
    pub send_transport: bool,
    /// PLL bandwidth in the range `0.01..=1.0`. Clamped at use. The
    /// canonical "balanced" value is `0.1`. Lower values reject more
    /// jitter at the cost of slower response to real tempo changes.
    pub pll_bandwidth: f32,
    /// Latency-compensation offset, in milliseconds. Positive values
    /// nudge slave-side transport responses earlier to compensate for
    /// hardware round-trip; the master side delays its clock-byte
    /// emission by the same amount so external receivers stay aligned
    /// with the local transport tick.
    pub offset_ms: f32,
}

impl MidiClockConfig {
    /// Default master config bound to `port`.
    #[must_use]
    pub fn master(port: impl Into<String>) -> Self {
        Self {
            role: ClockRole::Master,
            port: port.into(),
            send_transport: true,
            pll_bandwidth: 0.1,
            offset_ms: 0.0,
        }
    }

    /// Default slave config bound to `port`.
    #[must_use]
    pub fn slave(port: impl Into<String>) -> Self {
        Self {
            role: ClockRole::Slave,
            port: port.into(),
            send_transport: true,
            pll_bandwidth: 0.1,
            offset_ms: 0.0,
        }
    }
}

/// Encode a Song Position Pointer (in MIDI beats == sixteenth notes
/// from song start) as a `(status, lsb, msb)` triple. The 14-bit
/// position is clamped to `0..=0x3FFF` per the MIDI 1.0 spec.
#[must_use]
pub fn encode_spp(sixteenths: u32) -> [u8; 3] {
    let v = sixteenths.min(0x3FFF) as u16;
    let lsb = (v & 0x7F) as u8;
    let msb = ((v >> 7) & 0x7F) as u8;
    [MIDI_SPP, lsb, msb]
}

/// Decode a Song Position Pointer payload (`lsb`, `msb`) back to a
/// sixteenth-note count.
#[must_use]
pub fn decode_spp(lsb: u8, msb: u8) -> u32 {
    (u32::from(lsb & 0x7F)) | ((u32::from(msb & 0x7F)) << 7)
}

/// Convert a tick value (under `ppq` pulses per quarter) to a count
/// of MIDI sixteenth-notes (== MIDI beats per the SPP spec).
///
/// `ppq` is clamped to a minimum of `1` to avoid division by zero.
#[must_use]
pub fn tick_to_spp_sixteenths(tick: i64, ppq: u32) -> u32 {
    let ppq = i64::from(ppq.max(1));
    // 4 sixteenths per quarter.
    let raw = (tick.max(0) * 4) / ppq;
    raw.clamp(0, i64::from(u32::MAX)) as u32
}

/// Convert a sixteenth-note count back to ticks at the given PPQ.
#[must_use]
pub fn spp_sixteenths_to_tick(sixteenths: u32, ppq: u32) -> i64 {
    let ppq = i64::from(ppq.max(1));
    (i64::from(sixteenths) * ppq) / 4
}

/// Last transport state seen by the clock master, used to detect
/// edge transitions (idle -> play emits Start; play -> idle emits
/// Stop; resume from a non-zero tick emits Continue).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct MasterTransportState {
    playing: bool,
    /// Last observed transport tick. Used to detect cue-jumps that
    /// merit a Song Position Pointer broadcast.
    last_tick: i64,
}

/// Master-side clock byte scheduler.
///
/// One instance per output port. Call [`schedule_block`] once per
/// audio block with the block's starting frame, BPM, frame count, and
/// the live transport handle. The returned `Vec<MidiMessage>` carries
/// every byte (clock + transport) for this block, already stamped
/// with sub-block frame offsets relative to `start_frame`.
#[derive(Debug)]
pub struct ClockOutScheduler {
    /// Destination port substring (matched by the surrounding
    /// `MidiSink`).
    destination: String,
    /// `true` to emit 0xFA / 0xFB / 0xFC / 0xF2; `false` for clock-only.
    send_transport: bool,
    /// Latency compensation in milliseconds.
    offset_ms: f32,
    /// Frame index of the next 0xF8 byte. Always >= the most recent
    /// `start_frame`; rolls forward by `frames_per_clock` after each
    /// emission. Negative sentinel value means "uninitialised; align
    /// to the first block".
    next_clock_frame: i64,
    /// Transport state observed at the previous block boundary.
    prev: MasterTransportState,
    /// Block counter used for diagnostics / tests.
    blocks_emitted: u64,
}

impl ClockOutScheduler {
    /// Construct a master-side scheduler.
    #[must_use]
    pub fn new(destination: impl Into<String>, send_transport: bool, offset_ms: f32) -> Self {
        Self {
            destination: destination.into(),
            send_transport,
            offset_ms,
            next_clock_frame: -1,
            prev: MasterTransportState::default(),
            blocks_emitted: 0,
        }
    }

    /// Recompute frames-per-clock-byte at the given BPM / sample rate.
    /// One MIDI clock byte every `60 / (bpm * 24)` seconds.
    #[must_use]
    pub fn frames_per_clock(bpm: f64, sample_rate: u32) -> f64 {
        let bpm = bpm.max(0.001);
        let sr = f64::from(sample_rate.max(1));
        sr * 60.0 / (bpm * 24.0)
    }

    /// Number of bytes emitted across the previous blocks (test
    /// telemetry).
    #[must_use]
    pub fn blocks_emitted(&self) -> u64 {
        self.blocks_emitted
    }

    /// Plan this block's outgoing bytes.
    ///
    /// Returns a `Vec` so the caller can enqueue each message onto a
    /// [`MidiSink`]. Bytes are returned in frame-offset order.
    #[must_use]
    pub fn schedule_block(
        &mut self,
        start_frame: i64,
        block_size: u32,
        transport: &Transport,
    ) -> Vec<MidiMessage> {
        let mut out = Vec::new();
        let block_size_i64 = i64::from(block_size);
        let end_frame = start_frame.saturating_add(block_size_i64);
        let sr = transport.sample_rate();
        let bpm = transport.bpm();
        let frames_per_clock = Self::frames_per_clock(bpm, sr);
        // Offset-ms shift: a positive offset pushes clock emission
        // *later* by `offset_ms`, so external receivers (which see
        // their own buffering latency) align with our local transport
        // tick. The shift is applied at byte-scheduling time so the
        // PLL on the other end sees a steady stream.
        let offset_frames = ((f64::from(self.offset_ms) / 1000.0) * f64::from(sr.max(1))) as i64;

        // Emit transport edge messages first.
        let now = MasterTransportState {
            playing: transport.is_playing(),
            last_tick: transport.tick(),
        };
        if self.send_transport {
            // Idle -> playing.
            if now.playing && !self.prev.playing {
                // Start when resuming from tick 0; Continue otherwise.
                let byte = if now.last_tick == 0 {
                    MIDI_START
                } else {
                    MIDI_CONTINUE
                };
                out.push(self.byte_msg(byte, 0));
                // Align the next clock byte to the start of this
                // block so the cadence resets cleanly on Start.
                self.next_clock_frame = start_frame + offset_frames;
            }
            // Playing -> idle.
            if !now.playing && self.prev.playing {
                out.push(self.byte_msg(MIDI_STOP, 0));
            }
            // Cue jump detection: if the transport tick moved by more
            // than one block's worth of ticks while playing, treat it
            // as a position change and broadcast SPP.
            let expected_advance = ticks_per_block(bpm, sr, transport.ppq(), block_size);
            let actual_delta = now.last_tick.saturating_sub(self.prev.last_tick);
            let jumped = (actual_delta - expected_advance).abs() > expected_advance.max(1);
            // Always SPP on the playing-edge from idle (so a remote
            // master adopts our position when we Start mid-song), and
            // on suspected cue jumps while playing.
            let resumed_with_position = !self.prev.playing && now.last_tick > 0;
            let cued_jump_while_playing = self.prev.playing && jumped;
            let should_spp = now.playing && (resumed_with_position || cued_jump_while_playing);
            if should_spp {
                let sixteenths = tick_to_spp_sixteenths(now.last_tick, transport.ppq());
                let [s, l, m] = encode_spp(sixteenths);
                out.push(MidiMessage {
                    destination: self.destination.clone(),
                    frame_offset: 0,
                    bytes: [s, l, m],
                    len: 3,
                });
            }
        }

        // Emit 0xF8 clock bytes while playing.
        if now.playing {
            if self.next_clock_frame < 0 {
                // First playing block: align to start_frame.
                self.next_clock_frame = start_frame + offset_frames;
            }
            // Drop any past-due clocks forward to inside the block.
            while self.next_clock_frame < start_frame {
                self.next_clock_frame =
                    (self.next_clock_frame as f64 + frames_per_clock).round() as i64;
            }
            while self.next_clock_frame < end_frame {
                let offset = (self.next_clock_frame - start_frame).max(0) as u32;
                if offset < block_size {
                    out.push(self.byte_msg(MIDI_CLOCK, offset));
                }
                self.next_clock_frame =
                    (self.next_clock_frame as f64 + frames_per_clock).round() as i64;
            }
        } else {
            // Reset cadence when stopped so the next Start aligns
            // cleanly to its block.
            self.next_clock_frame = -1;
        }

        self.prev = now;
        self.blocks_emitted = self.blocks_emitted.wrapping_add(1);
        out
    }

    fn byte_msg(&self, status: u8, frame_offset: u32) -> MidiMessage {
        MidiMessage {
            destination: self.destination.clone(),
            frame_offset,
            bytes: [status, 0, 0],
            len: 1,
        }
    }
}

/// Expected tick advance across one block, used by the master to
/// distinguish "normal advance" from a cue jump.
fn ticks_per_block(bpm: f64, sample_rate: u32, ppq: u32, block_size: u32) -> i64 {
    let sr = f64::from(sample_rate.max(1));
    let seconds = f64::from(block_size) / sr;
    let ticks = seconds * bpm.max(0.001) * f64::from(ppq.max(1)) / 60.0;
    ticks.round().max(0.0) as i64
}

/// 2nd-order software PLL for slaving to an external MIDI clock.
///
/// State variables, in audio-frame units:
///
/// - `period`: estimated frames between two consecutive 0xF8 bytes.
///   Equivalent to a BPM estimate via `bpm = 60 * sr / (period *
///   24)`.
/// - `phase`: estimated frame of the *next* expected 0xF8 byte. Each
///   incoming clock byte's error is `arrival - phase`; we feed that
///   error through the loop filter to update both `period` (integral
///   path) and `phase` (proportional path).
///
/// The loop coefficients `(kp, ki)` are derived from the bandwidth
/// knob using the textbook critically-damped 2nd-order PLL design
/// (damping factor `zeta = sqrt(2)/2`, natural frequency
/// `omega_n = bandwidth`):
///
/// ```text
/// kp = 2 * zeta * omega_n
/// ki = omega_n * omega_n
/// ```
///
/// `bandwidth` is a normalised "responsiveness" knob in roughly
/// `0.01..=1.0`; internally it's interpreted as a fraction of the
/// nominal clock rate so the same value behaves the same regardless
/// of the master tempo.
#[derive(Debug)]
pub struct ClockInPll {
    /// Loop bandwidth (normalised, 0.01..=1.0).
    bandwidth: f32,
    /// Sample rate of the audio thread, fixed at construction.
    sample_rate: u32,
    /// Estimated frames per 0xF8 byte (the "period").
    period: f64,
    /// Estimated arrival frame of the next clock byte.
    phase: f64,
    /// `true` after the second clock byte (so we have a baseline
    /// period to start tracking from).
    locked: bool,
    /// Last clock arrival frame, used to seed the period on the
    /// second sample.
    last_arrival: i64,
    /// Number of clock bytes fed in so far.
    samples: u64,
}

impl ClockInPll {
    /// Construct a PLL bound to the given audio sample rate. `bpm`
    /// seeds the period; pass the host's current BPM so the loop
    /// starts close to the truth and converges in tens of samples
    /// rather than hundreds.
    #[must_use]
    pub fn new(sample_rate: u32, seed_bpm: f64, bandwidth: f32) -> Self {
        let period = ClockOutScheduler::frames_per_clock(seed_bpm, sample_rate);
        Self {
            bandwidth: bandwidth.clamp(0.01, 1.0),
            sample_rate: sample_rate.max(1),
            period,
            phase: 0.0,
            locked: false,
            last_arrival: 0,
            samples: 0,
        }
    }

    /// Update bandwidth without resetting the PLL state.
    pub fn set_bandwidth(&mut self, bandwidth: f32) {
        self.bandwidth = bandwidth.clamp(0.01, 1.0);
    }

    /// Current bandwidth setting.
    #[must_use]
    pub fn bandwidth(&self) -> f32 {
        self.bandwidth
    }

    /// Number of clock bytes the PLL has consumed.
    #[must_use]
    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// Whether the PLL has acquired lock (i.e. has a period estimate).
    #[must_use]
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Current period estimate in audio frames.
    #[must_use]
    pub fn period_frames(&self) -> f64 {
        self.period
    }

    /// Current BPM estimate.
    #[must_use]
    pub fn estimated_bpm(&self) -> f64 {
        if self.period <= 0.0 {
            0.0
        } else {
            60.0 * f64::from(self.sample_rate) / (self.period * 24.0)
        }
    }

    /// Feed one incoming 0xF8 byte's arrival frame into the loop.
    /// Returns the post-update phase error (in frames) for telemetry.
    pub fn process_clock(&mut self, arrival_frame: i64) -> f64 {
        self.samples = self.samples.saturating_add(1);
        if !self.locked {
            if self.samples == 1 {
                // Seed phase: the next clock is expected one period
                // later than this arrival.
                self.phase = arrival_frame as f64 + self.period;
                self.last_arrival = arrival_frame;
                return 0.0;
            }
            // After two samples we have a real measured period; refine
            // the initial seed before engaging the loop filter.
            let measured = (arrival_frame - self.last_arrival) as f64;
            if measured > 0.0 {
                self.period = 0.5 * self.period + 0.5 * measured;
            }
            self.phase = arrival_frame as f64 + self.period;
            self.last_arrival = arrival_frame;
            self.locked = true;
            return 0.0;
        }

        // Loop filter coefficients. The bandwidth knob is interpreted
        // as a per-sample fractional natural frequency; squaring gives
        // the integral gain, doubling-times-zeta gives the
        // proportional gain.
        let zeta = std::f64::consts::FRAC_1_SQRT_2; // sqrt(2)/2
        let omega = f64::from(self.bandwidth);
        let kp = 2.0 * zeta * omega;
        let ki = omega * omega;

        let error = arrival_frame as f64 - self.phase;
        // 2nd-order loop update. Integral path tracks frequency
        // (period); proportional path corrects phase. The corrected
        // period (period + Kp*err) is used as the *next* phase
        // increment; the Ki*err contribution to period accumulates so
        // a constant frequency offset is driven to zero rather than
        // tracked at a residual lag.
        self.period += ki * error;
        // Clamp period to a sane range (40..=400 BPM).
        let min_period = ClockOutScheduler::frames_per_clock(400.0, self.sample_rate);
        let max_period = ClockOutScheduler::frames_per_clock(40.0, self.sample_rate);
        if self.period < min_period {
            self.period = min_period;
        }
        if self.period > max_period {
            self.period = max_period;
        }
        let phase_inc = self.period + kp * error;
        self.phase += phase_inc;
        self.last_arrival = arrival_frame;
        error
    }
}

/// One slave-side "BPM-snap" decision. The runtime applies it as a
/// brief glide if the new BPM differs from the current transport BPM
/// by more than the 5% drift threshold (industry standard).
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum DriftAction {
    /// No snap necessary; keep tracking continuously.
    Track,
    /// Snap to `new_bpm` with a brief glide.
    Snap {
        /// The new tempo we should adopt immediately.
        new_bpm: f64,
    },
}

/// Decide whether the slave should snap to a freshly-estimated BPM
/// based on the standard 5% deviation rule.
#[must_use]
pub fn drift_decision(current_bpm: f64, new_bpm: f64) -> DriftAction {
    if current_bpm <= 0.0 {
        return DriftAction::Snap { new_bpm };
    }
    let delta = (new_bpm - current_bpm).abs() / current_bpm;
    if delta > 0.05 {
        DriftAction::Snap { new_bpm }
    } else {
        DriftAction::Track
    }
}

/// Shared, atomic snapshot of the slave-side runtime state. Owned by
/// the live runtime; the audio thread updates the BPM atomic on each
/// PLL step so the TUI status bar can read it without locking.
#[derive(Debug, Default)]
pub struct ClockInSnapshot {
    /// `true` when the PLL is currently locked to a master.
    pub locked: AtomicBool,
    /// Most recent estimated BPM, scaled by `1e6` so we can store it
    /// in a `u64` atomic.
    pub estimated_bpm_micro: AtomicU64,
    /// Total clock bytes the slave has consumed.
    pub samples_consumed: AtomicU64,
    /// Most recent transport tick the slave received via SPP, or `-1`
    /// when no SPP has been seen this session.
    pub last_spp_tick: AtomicI64,
    /// Clock-byte count captured with `last_spp_tick`, used to advance
    /// the MIDI pulse position from that seek point.
    pub spp_samples_consumed: AtomicU64,
}

impl ClockInSnapshot {
    /// Empty snapshot, suitable as the initial value behind an `Arc`.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            locked: AtomicBool::new(false),
            estimated_bpm_micro: AtomicU64::new(0),
            samples_consumed: AtomicU64::new(0),
            last_spp_tick: AtomicI64::new(-1),
            spp_samples_consumed: AtomicU64::new(0),
        })
    }

    /// Write a fresh PLL state. Cheap; safe to call from any thread.
    pub fn update(&self, locked: bool, bpm: f64, samples: u64) {
        self.locked.store(locked, Ordering::Relaxed);
        self.estimated_bpm_micro.store(
            (bpm * 1_000_000.0).round().max(0.0) as u64,
            Ordering::Relaxed,
        );
        self.samples_consumed.store(samples, Ordering::Relaxed);
    }

    /// Read the most recent BPM estimate.
    #[must_use]
    pub fn estimated_bpm(&self) -> f64 {
        self.estimated_bpm_micro.load(Ordering::Relaxed) as f64 / 1_000_000.0
    }

    /// Record the most recent SPP-driven tick jump.
    pub fn note_spp(&self, tick: i64) {
        self.spp_samples_consumed.store(
            self.samples_consumed.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
        self.last_spp_tick.store(tick, Ordering::Release);
    }
}

/// Bind a [`MidiSink`] to a master-side scheduler. The caller pumps
/// `schedule_block` once per audio block; this helper sends each byte
/// in order. Returns the count of bytes sent (drops are silent if the
/// sink buffer is full, matching the rest of the engine's MIDI-out
/// path).
pub fn pump_master_block(
    sched: &mut ClockOutScheduler,
    sink: &MidiSink,
    start_frame: i64,
    block_size: u32,
    transport: &Transport,
) -> usize {
    let msgs = sched.schedule_block(start_frame, block_size, transport);
    let mut sent = 0usize;
    for msg in msgs {
        if sink.send(msg).is_ok() {
            sent += 1;
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play_transport(bpm: f64, sr: u32) -> Transport {
        let t = Transport::new();
        t.set_sample_rate(sr);
        t.set_bpm(bpm);
        t.set_ppq(480);
        t.play();
        t
    }

    #[test]
    fn spp_encode_decode_round_trip() {
        for s in [0u32, 1, 16, 128, 4096, 0x3FFE, 0x3FFF] {
            let [_, lsb, msb] = encode_spp(s);
            let back = decode_spp(lsb, msb);
            assert_eq!(back, s.min(0x3FFF));
        }
    }

    #[test]
    fn spp_clamps_to_14_bits() {
        let [_, lsb, msb] = encode_spp(u32::MAX);
        assert_eq!(decode_spp(lsb, msb), 0x3FFF);
    }

    #[test]
    fn tick_spp_round_trip_at_default_ppq() {
        // 4 sixteenths per quarter at PPQ=480 -> 120 ticks per sixteenth.
        for ticks in [0i64, 120, 240, 480, 960, 1920, 7680] {
            let s = tick_to_spp_sixteenths(ticks, 480);
            let back = spp_sixteenths_to_tick(s, 480);
            assert_eq!(back, ticks);
        }
    }

    #[test]
    fn frames_per_clock_at_120bpm_48k_is_canonical() {
        // (60 / 120 / 24) seconds * 48_000 Hz = 1000 frames per clock.
        let f = ClockOutScheduler::frames_per_clock(120.0, 48_000);
        assert!((f - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn master_cadence_one_second_at_120bpm_emits_24_clocks_per_quarter() {
        let t = play_transport(120.0, 48_000);
        let mut sched = ClockOutScheduler::new("port", true, 0.0);
        // One second of audio = 48_000 frames; at 120 BPM that's 2
        // quarters = 48 clock bytes. The first Start consumes one
        // "slot" so we expect exactly 48 0xF8 bytes plus one 0xFA.
        let block = 512u32;
        let mut total_clocks = 0u32;
        let mut start_seen = false;
        let blocks = 48_000 / block;
        for i in 0..blocks {
            let start_frame = i64::from(i * block);
            let msgs = sched.schedule_block(start_frame, block, &t);
            for m in &msgs {
                match m.bytes[0] {
                    MIDI_CLOCK => total_clocks += 1,
                    MIDI_START => start_seen = true,
                    _ => {}
                }
            }
        }
        assert!(
            start_seen,
            "Start byte should be emitted on the first block"
        );
        // Allow a small rounding tolerance for clocks landing on the
        // block boundary.
        assert!(
            (47..=49).contains(&total_clocks),
            "expected ~48 clocks per second at 120 BPM, got {total_clocks}",
        );
    }

    #[test]
    fn master_clock_frame_offsets_are_sample_accurate_at_120bpm() {
        // At 120 BPM / 48 kHz we expect a 0xF8 byte every 1000 frames
        // exactly. Schedule 96 blocks of 512 frames (~1 second) and
        // verify the global frame index of each clock byte matches
        // i * 1000 within 1 sample.
        let t = play_transport(120.0, 48_000);
        let mut sched = ClockOutScheduler::new("port", false, 0.0);
        let block = 512u32;
        let mut global_clock_frames = Vec::new();
        for i in 0..96u32 {
            let start_frame = i64::from(i * block);
            let msgs = sched.schedule_block(start_frame, block, &t);
            for m in &msgs {
                if m.bytes[0] == MIDI_CLOCK {
                    global_clock_frames.push(start_frame + i64::from(m.frame_offset));
                }
            }
        }
        assert!(global_clock_frames.len() >= 48);
        for (i, &frame) in global_clock_frames.iter().enumerate() {
            let expected = i as i64 * 1000;
            assert!(
                (frame - expected).abs() <= 1,
                "clock {i} at frame {frame}, expected {expected}",
            );
        }
    }

    #[test]
    fn master_emits_start_then_stop_on_transport_transitions() {
        let t = play_transport(120.0, 48_000);
        let mut sched = ClockOutScheduler::new("port", true, 0.0);
        let msgs = sched.schedule_block(0, 256, &t);
        assert!(msgs.iter().any(|m| m.bytes[0] == MIDI_START));
        // Stop the transport, run another block.
        t.stop();
        let msgs2 = sched.schedule_block(256, 256, &t);
        assert!(msgs2.iter().any(|m| m.bytes[0] == MIDI_STOP));
    }

    #[test]
    fn master_emits_continue_when_resuming_from_nonzero_tick() {
        let t = play_transport(120.0, 48_000);
        // Run one block, stop, set a non-zero tick, then resume.
        let _ = ClockOutScheduler::new("p", true, 0.0).schedule_block(0, 256, &t);
        let mut sched = ClockOutScheduler::new("p", true, 0.0);
        t.stop();
        // Prime the scheduler with a single stopped block so prev
        // state records `playing == false`.
        let _ = sched.schedule_block(0, 256, &t);
        t.set_tick(960);
        t.play();
        let msgs = sched.schedule_block(256, 256, &t);
        assert!(msgs.iter().any(|m| m.bytes[0] == MIDI_CONTINUE));
        assert!(
            msgs.iter().any(|m| m.bytes[0] == MIDI_SPP),
            "resume from non-zero tick should broadcast SPP",
        );
    }

    #[test]
    fn master_send_transport_off_suppresses_transport_bytes() {
        let t = play_transport(120.0, 48_000);
        let mut sched = ClockOutScheduler::new("p", false, 0.0);
        let msgs = sched.schedule_block(0, 256, &t);
        // Clock-only: must contain 0xF8s, must NOT contain Start/Stop/SPP.
        assert!(msgs.iter().any(|m| m.bytes[0] == MIDI_CLOCK));
        for m in &msgs {
            assert!(!matches!(
                m.bytes[0],
                MIDI_START | MIDI_STOP | MIDI_CONTINUE | MIDI_SPP
            ));
        }
    }

    #[test]
    fn pll_converges_to_120bpm_within_50_samples() {
        // Feed synthetic 0xF8 arrivals at 1000 frames apart (= 120 BPM
        // at 48 kHz), with ±2 ms jitter, and assert the PLL settles
        // to within 0.5 BPM by sample 50.
        let sr = 48_000u32;
        let mut pll = ClockInPll::new(sr, 110.0, 0.1);
        // Deterministic LCG-style "jitter".
        let jitter_frames: Vec<i64> = (0..200)
            .map(|i| {
                // ±2 ms = ±96 frames. Use a simple deterministic shape.
                let theta = f64::from(i) * 1.7;
                (theta.sin() * 96.0).round() as i64
            })
            .collect();
        let mut frame = 0i64;
        for (i, j) in jitter_frames.iter().enumerate() {
            frame += 1000;
            let arrival = frame + j;
            pll.process_clock(arrival);
            if i == 49 {
                let bpm = pll.estimated_bpm();
                assert!(
                    (bpm - 120.0).abs() < 0.5,
                    "PLL at sample 50 estimates {bpm} BPM, want 120 ±0.5",
                );
            }
        }
        // After 200 samples the estimate should be very tight.
        let final_bpm = pll.estimated_bpm();
        assert!(
            (final_bpm - 120.0).abs() < 0.5,
            "PLL final BPM {final_bpm} drifted from 120 ±0.5",
        );
    }

    #[test]
    fn pll_tracks_tempo_change_from_120_to_140() {
        let sr = 48_000u32;
        let mut pll = ClockInPll::new(sr, 120.0, 0.3);
        let mut frame = 0i64;
        // 200 clocks at 120 BPM (1000 frames apart).
        for _ in 0..200 {
            frame += 1000;
            pll.process_clock(frame);
        }
        assert!((pll.estimated_bpm() - 120.0).abs() < 0.5);
        // Switch to 140 BPM: 60/140/24 s * 48 kHz = 857.142857 frames.
        let new_period = 60.0 * f64::from(sr) / (140.0 * 24.0);
        // Feed 500 samples at the new rate so the loop has time to
        // track. At bandwidth=0.3 this should converge within tens of
        // samples.
        let mut acc = frame as f64;
        for _ in 0..500 {
            acc += new_period;
            pll.process_clock(acc.round() as i64);
        }
        assert!(
            (pll.estimated_bpm() - 140.0).abs() < 1.0,
            "PLL failed to track 140 BPM, estimate = {}",
            pll.estimated_bpm(),
        );
    }

    #[test]
    fn drift_decision_snaps_above_5pct() {
        assert_eq!(
            drift_decision(120.0, 130.0),
            DriftAction::Snap { new_bpm: 130.0 }
        );
        assert_eq!(drift_decision(120.0, 122.0), DriftAction::Track);
        assert_eq!(
            drift_decision(0.0, 120.0),
            DriftAction::Snap { new_bpm: 120.0 }
        );
    }

    #[test]
    fn spp_round_trip_through_master_and_slave_at_tick_t() {
        // Master encodes SPP for a given tick; slave decodes back to
        // the same tick (modulo SPP's sixteenth-note granularity).
        let ppq = 480u32;
        let tick = 7_680i64; // 4 beats = 16 sixteenths
        let sixteenths = tick_to_spp_sixteenths(tick, ppq);
        let [_, lsb, msb] = encode_spp(sixteenths);
        let recovered_sixteenths = decode_spp(lsb, msb);
        let recovered_tick = spp_sixteenths_to_tick(recovered_sixteenths, ppq);
        assert_eq!(recovered_tick, tick);
    }

    #[test]
    fn snapshot_updates_round_trip() {
        let snap = ClockInSnapshot::new();
        snap.update(true, 120.5, 42);
        assert!(snap.locked.load(Ordering::Relaxed));
        assert!((snap.estimated_bpm() - 120.5).abs() < 1e-6);
        assert_eq!(snap.samples_consumed.load(Ordering::Relaxed), 42);
        snap.note_spp(9600);
        assert_eq!(snap.last_spp_tick.load(Ordering::Relaxed), 9600);
    }

    #[test]
    fn pump_master_block_into_empty_sink_does_not_panic() {
        let t = play_transport(120.0, 48_000);
        let mut sched = ClockOutScheduler::new("nonexistent", true, 0.0);
        let Ok(sink) = MidiSink::open(&[]) else {
            return;
        };
        let sent = pump_master_block(&mut sched, &sink, 0, 256, &t);
        // At least the Start byte should have been accepted by the
        // channel even with no real ports open.
        assert!(sent >= 1);
    }
}
