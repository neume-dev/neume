//! Unified beat authority for internal, MIDI-clock, and Ableton Link timing.
//!
//! [`PulseClock`] is the runtime-facing coproduct: callers select one
//! [`ClockAuthority`], while launchers and other timing consumers read a
//! single lock-free [`PulseSource`] interface.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

use arc_swap::ArcSwapOption;

use crate::link::{LinkProviderError, LinkSync};
use crate::midi_clock::ClockInSnapshot;
use crate::transport::Transport;

/// One lock-free sample of a beat authority.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PulseFrame {
    /// Current tempo in quarter-note beats per minute.
    pub bpm: f64,
    /// Absolute position in quarter-note beats.
    pub beat: f64,
    /// Position inside [`Self::quantum`], in beats.
    pub phase: f64,
    /// Launch / synchronization quantum in quarter-note beats.
    pub quantum: f64,
}

/// A source that can report the current musical pulse without locking.
pub trait PulseSource: Send + Sync {
    /// Sample the current tempo, beat, phase, and quantum.
    fn sample(&self) -> PulseFrame;
}

/// The active member of the runtime's beat-authority coproduct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ClockAuthority {
    /// Neume's sample-accurate transport.
    #[default]
    Internal = 0,
    /// An external MIDI clock tracked by the slave PLL.
    MidiClock = 1,
    /// The Ableton Link session timeline.
    Link = 2,
}

impl ClockAuthority {
    fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::MidiClock,
            2 => Self::Link,
            _ => Self::Internal,
        }
    }
}

fn valid_quantum(quantum: f64) -> f64 {
    if quantum.is_finite() {
        quantum.max(0.0625)
    } else {
        crate::link::DEFAULT_QUANTUM
    }
}

fn phase_at(beat: f64, quantum: f64) -> f64 {
    beat.rem_euclid(valid_quantum(quantum))
}

fn transport_quantum(transport: &Transport) -> f64 {
    f64::from(transport.beats_per_bar()) * 4.0 / f64::from(transport.beat_unit().max(1))
}

impl PulseSource for Transport {
    fn sample(&self) -> PulseFrame {
        let ppq = f64::from(self.ppq().max(1));
        let beat = self.tick() as f64 / ppq;
        let quantum = transport_quantum(self);
        PulseFrame {
            bpm: self.bpm(),
            beat,
            phase: phase_at(beat, quantum),
            quantum,
        }
    }
}

impl PulseSource for LinkSync {
    fn sample(&self) -> PulseFrame {
        let snapshot = self.snapshot();
        PulseFrame {
            bpm: snapshot.bpm,
            beat: snapshot.beat,
            phase: snapshot.phase,
            quantum: snapshot.quantum,
        }
    }
}

/// MIDI-clock pulse backed by the slave PLL snapshot and transport PPQ.
/// SPP establishes a position, then the consumed clock-byte count advances it
/// at MIDI clock's canonical 24 pulses per quarter note.
pub struct MidiClockPulse {
    snapshot: Arc<ClockInSnapshot>,
    transport: Transport,
    quantum_bits: AtomicU64,
}

impl MidiClockPulse {
    /// Bind a slave snapshot to the transport it disciplines.
    #[must_use]
    pub fn new(snapshot: Arc<ClockInSnapshot>, transport: Transport, quantum: f64) -> Self {
        Self {
            snapshot,
            transport,
            quantum_bits: AtomicU64::new(valid_quantum(quantum).to_bits()),
        }
    }

    /// Change the phase quantum without replacing the source.
    pub fn set_quantum(&self, quantum: f64) {
        self.quantum_bits
            .store(valid_quantum(quantum).to_bits(), Ordering::Release);
    }
}

impl PulseSource for MidiClockPulse {
    fn sample(&self) -> PulseFrame {
        let quantum = f64::from_bits(self.quantum_bits.load(Ordering::Acquire));
        let ppq = f64::from(self.transport.ppq().max(1));
        let spp_tick = self.snapshot.last_spp_tick.load(Ordering::Acquire);
        let samples = self.snapshot.samples_consumed.load(Ordering::Relaxed);
        let spp_samples = self.snapshot.spp_samples_consumed.load(Ordering::Relaxed);
        let clocks_since_position = samples.saturating_sub(spp_samples);
        let base_tick = spp_tick.max(0) as f64;
        // MIDI clock sends 24 timing bytes per quarter note.
        let tick = base_tick + clocks_since_position as f64 * ppq / 24.0;
        let beat = tick / ppq;
        let estimated = self.snapshot.estimated_bpm();
        PulseFrame {
            bpm: if estimated > 0.0 {
                estimated
            } else {
                self.transport.bpm()
            },
            beat,
            phase: phase_at(beat, quantum),
            quantum,
        }
    }
}

/// Lock-free selector over the runtime's available beat authorities.
///
/// Missing external sources fall back to the internal transport, so selecting
/// an unavailable authority never stalls clip launching.
pub struct PulseClock {
    authority: AtomicU8,
    internal: Transport,
    midi: ArcSwapOption<MidiClockPulse>,
    link: ArcSwapOption<LinkSync>,
    quantum_bits: AtomicU64,
}

impl PulseClock {
    /// Construct an internal-only pulse clock.
    #[must_use]
    pub fn new(transport: Transport) -> Self {
        let quantum = transport_quantum(&transport);
        Self {
            authority: AtomicU8::new(ClockAuthority::Internal as u8),
            internal: transport,
            midi: ArcSwapOption::empty(),
            link: ArcSwapOption::empty(),
            quantum_bits: AtomicU64::new(quantum.to_bits()),
        }
    }

    /// Construct a pulse clock with a production Link bridge installed.
    #[must_use]
    pub fn with_link(transport: Transport, link: Arc<LinkSync>) -> Self {
        let this = Self::new(transport);
        this.link.store(Some(link));
        this
    }

    /// Install or replace the MIDI-clock slave source.
    pub fn install_midi_clock(&self, snapshot: Arc<ClockInSnapshot>) {
        let quantum = self.quantum();
        self.midi.store(Some(Arc::new(MidiClockPulse::new(
            snapshot,
            self.internal.clone(),
            quantum,
        ))));
    }

    /// Select the authority sampled by [`PulseSource::sample`].
    pub fn set_authority(&self, authority: ClockAuthority) {
        self.authority.store(authority as u8, Ordering::Release);
    }

    /// Return the selected authority.
    #[must_use]
    pub fn authority(&self) -> ClockAuthority {
        ClockAuthority::from_u8(self.authority.load(Ordering::Acquire))
    }

    /// Set the shared launch quantum and forward it to installed sources.
    pub fn set_quantum(&self, quantum: f64) {
        let quantum = valid_quantum(quantum);
        self.quantum_bits
            .store(quantum.to_bits(), Ordering::Release);
        if let Some(midi) = self.midi.load_full() {
            midi.set_quantum(quantum);
        }
        if let Some(link) = self.link.load_full() {
            let _ = link.set_quantum(quantum);
        }
    }

    /// Return the currently configured quantum.
    #[must_use]
    pub fn quantum(&self) -> f64 {
        f64::from_bits(self.quantum_bits.load(Ordering::Acquire))
    }

    /// Enable Link and select it as the active authority.
    pub fn enable_link(&self) -> Result<(), LinkProviderError> {
        let link = self
            .link
            .load_full()
            .ok_or(LinkProviderError::Unavailable {
                reason: "no Link provider boundary is installed",
            })?;
        link.enable()?;
        self.set_authority(ClockAuthority::Link);
        Ok(())
    }

    /// Disable Link and return to the internal authority when Link was active.
    pub fn disable_link(&self) {
        if let Some(link) = self.link.load_full() {
            let _ = link.disable();
        }
        if self.authority() == ClockAuthority::Link {
            self.set_authority(ClockAuthority::Internal);
        }
    }

    /// Mirror a transport start into the active external authority.
    pub fn start_active(&self) {
        if self.authority() == ClockAuthority::Link {
            if let Some(link) = self.link.load_full() {
                if link.start().is_err() {
                    self.set_authority(ClockAuthority::Internal);
                }
            }
        }
    }

    /// Mirror a transport stop into the active external authority.
    pub fn stop_active(&self) {
        if self.authority() == ClockAuthority::Link {
            if let Some(link) = self.link.load_full() {
                if link.stop().is_err() {
                    self.set_authority(ClockAuthority::Internal);
                }
            }
        }
    }

    /// Mirror a tempo change into Link when it is authoritative.
    pub fn set_active_bpm(&self, bpm: f64) {
        if self.authority() == ClockAuthority::Link {
            if let Some(link) = self.link.load_full() {
                if link.set_bpm(bpm).is_err() {
                    self.set_authority(ClockAuthority::Internal);
                }
            }
        }
    }

    fn internal_frame(&self) -> PulseFrame {
        let mut frame = self.internal.sample();
        frame.quantum = self.quantum();
        frame.phase = phase_at(frame.beat, frame.quantum);
        frame
    }
}

impl PulseSource for PulseClock {
    fn sample(&self) -> PulseFrame {
        match self.authority() {
            ClockAuthority::Internal => self.internal_frame(),
            ClockAuthority::MidiClock => self
                .midi
                .load_full()
                .map_or_else(|| self.internal_frame(), |source| source.sample()),
            ClockAuthority::Link => self
                .link
                .load_full()
                .map_or_else(|| self.internal_frame(), |source| source.sample()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use panproto_gat::{
        Equation, GatError, Model, ModelValue, Operation, Sort, SortExpr, Term, Theory, check_model,
    };

    #[test]
    fn internal_pulse_is_monotone_and_phase_coherent() {
        let transport = Transport::new();
        transport.set_ppq(480);
        transport.set_meter(4, 4);
        let pulse = PulseClock::new(transport.clone());

        let mut previous = pulse.sample();
        for tick in 0..=(8 * 480) {
            transport.set_tick(tick);
            let frame = pulse.sample();
            assert!(frame.beat >= previous.beat);
            assert!((frame.phase - frame.beat.rem_euclid(frame.quantum)).abs() < 1e-9);
            if frame.phase.abs() < 1e-9 {
                assert!((frame.beat / frame.quantum).fract().abs() < 1e-9);
            }
            previous = frame;
        }
    }

    #[test]
    fn unavailable_external_authority_falls_back_to_internal() {
        let transport = Transport::new();
        transport.set_tick(960);
        let pulse = PulseClock::new(transport);
        pulse.set_authority(ClockAuthority::MidiClock);
        assert!((pulse.sample().beat - 2.0).abs() <= f64::EPSILON);
    }

    #[test]
    fn unavailable_link_provider_cannot_become_authoritative() {
        let transport = Transport::new();
        let link = Arc::new(LinkSync::unavailable(transport.bpm()));
        let pulse = PulseClock::with_link(transport, link);
        let error = pulse.enable_link().unwrap_err();
        assert!(error.to_string().contains("separately licensed"));
        assert_eq!(pulse.authority(), ClockAuthority::Internal);
    }

    #[test]
    fn midi_clock_pulse_advances_from_clock_bytes_and_spp() {
        let transport = Transport::new();
        transport.set_ppq(480);
        let snapshot = ClockInSnapshot::new();
        snapshot.update(true, 123.5, 24);
        let pulse = MidiClockPulse::new(snapshot.clone(), transport, 4.0);
        let first = pulse.sample();
        assert!((first.bpm - 123.5).abs() < 1e-9);
        assert!((first.beat - 1.0).abs() < 1e-9);

        snapshot.note_spp(960);
        snapshot.update(true, 123.5, 36);
        let after_seek = pulse.sample();
        assert!((after_seek.beat - 2.5).abs() < 1e-9);
        assert!((after_seek.phase - 2.5).abs() < 1e-9);
    }

    #[test]
    fn pulse_laws_pass_check_model_on_finite_samples() {
        const FRAME: &str = "Frame";
        const TRUTH: &str = "Truth";
        const TRUE: &str = "true";
        const MONOTONE: &str = "monotone";
        const COHERENT: &str = "boundary_coherent";

        let frame_sort = SortExpr::app(FRAME, Vec::new());
        let truth_sort = SortExpr::app(TRUTH, Vec::new());
        let theory = Theory::new(
            "Pulse",
            vec![Sort::simple(FRAME), Sort::simple(TRUTH)],
            vec![
                Operation::nullary(TRUE, truth_sort.clone()),
                Operation::unary(MONOTONE, "frame", frame_sort.clone(), truth_sort.clone()),
                Operation::unary(COHERENT, "frame", frame_sort, truth_sort),
            ],
            vec![
                Equation::new(
                    "beat_monotonicity",
                    Term::app(MONOTONE, vec![Term::var("frame")]),
                    Term::app(TRUE, vec![]),
                ),
                Equation::new(
                    "internal_boundary_coherence",
                    Term::app(COHERENT, vec![Term::var("frame")]),
                    Term::app(TRUE, vec![]),
                ),
            ],
        );

        let transport = Transport::new();
        transport.set_ppq(4);
        transport.set_meter(4, 4);
        let pulse = PulseClock::new(transport.clone());
        let frames: Arc<Vec<PulseFrame>> = Arc::new(
            (0..=32)
                .map(|tick| {
                    transport.set_tick(tick);
                    pulse.sample()
                })
                .collect(),
        );
        let mut model = Model::new("finite internal pulse");
        model.add_sort(
            FRAME,
            (0..frames.len())
                .map(|index| ModelValue::Int(index as i64))
                .collect(),
        );
        model.add_sort(TRUTH, vec![ModelValue::Bool(false), ModelValue::Bool(true)]);
        model.add_op(TRUE, |_| Ok(ModelValue::Bool(true)));

        let monotone_frames = frames.clone();
        model.add_op(MONOTONE, move |args| {
            let ModelValue::Int(index) = args
                .first()
                .ok_or_else(|| GatError::ModelError("monotone expects one frame".to_owned()))?
            else {
                return Err(GatError::ModelError(
                    "monotone frame must be an integer index".to_owned(),
                ));
            };
            let index = *index as usize;
            let current = monotone_frames
                .get(index)
                .ok_or_else(|| GatError::ModelError(format!("frame index {index} out of range")))?;
            let next = monotone_frames
                .get(index.saturating_add(1))
                .unwrap_or(current);
            Ok(ModelValue::Bool(next.beat >= current.beat))
        });

        let coherent_frames = frames;
        model.add_op(COHERENT, move |args| {
            let ModelValue::Int(index) = args.first().ok_or_else(|| {
                GatError::ModelError("boundary_coherent expects one frame".to_owned())
            })?
            else {
                return Err(GatError::ModelError(
                    "boundary frame must be an integer index".to_owned(),
                ));
            };
            let index = *index as usize;
            let frame = coherent_frames
                .get(index)
                .ok_or_else(|| GatError::ModelError(format!("frame index {index} out of range")))?;
            let now_tick = index as i64;
            let transport_boundary = if now_tick.rem_euclid(16) == 0 {
                now_tick
            } else {
                now_tick + (16 - now_tick.rem_euclid(16))
            };
            let phase = frame.phase.rem_euclid(frame.quantum);
            let beats_until = if phase.abs() < 1e-9 {
                0.0
            } else {
                frame.quantum - phase
            };
            let pulse_boundary = now_tick + (beats_until * 4.0).ceil() as i64;
            Ok(ModelValue::Bool(pulse_boundary == transport_boundary))
        });

        let violations = check_model(&model, &theory).expect("pulse model evaluates");
        assert!(
            violations.is_empty(),
            "pulse law violations: {violations:?}"
        );
    }
}
