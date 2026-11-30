//! Real-time MIDI input via `midir`.
//!
//! [`MidiInput`] mirrors the structure of [`crate::midi_out::MidiSink`]:
//! it opens one or more `MidiInputConnection`s keyed by port name,
//! decodes each inbound MIDI byte stream into a tagged
//! [`MidiInputEvent`], and pushes events into a bounded shared queue
//! drained by the audio thread.
//!
//! The audio thread calls [`MidiInput::pump`] once per block to drain
//! the ring and obtain every event received since the previous block.
//! Bytes that don't form a complete message (running status, sysex
//! payloads, malformed sequences) are dropped silently; the
//! `midir` callback already presents one complete message at a time,
//! so the decoder operates on whole messages.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use midir::{Ignore, MidiInput as MidirInput, MidiInputConnection, MidiInputPort};

/// A decoded MIDI message received from an external port. Mirrors the
/// outbound [`crate::midi_out::MidiMessage`] variants so the runtime
/// can re-emit any input as scheduler events on the same channel.
#[derive(Clone, Debug, PartialEq)]
pub enum MidiMessage {
    /// Note-on (velocity > 0). A velocity-zero note-on is rewritten to
    /// `NoteOff` during decode so consumers see consistent semantics.
    NoteOn {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI key `0..=127`.
        key: u8,
        /// Velocity `1..=127`.
        velocity: u8,
    },
    /// Note-off (or velocity-zero note-on, normalised).
    NoteOff {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI key `0..=127`.
        key: u8,
        /// Release velocity `0..=127`.
        velocity: u8,
    },
    /// Continuous controller change.
    Cc {
        /// Channel `0..=15`.
        channel: u8,
        /// CC number `0..=127`.
        cc: u8,
        /// Value `0..=127`.
        value: u8,
    },
    /// Program change.
    ProgramChange {
        /// Channel `0..=15`.
        channel: u8,
        /// Program number `0..=127`.
        program: u8,
    },
    /// Pitch bend `-8192..=8191` (centered at zero).
    PitchBend {
        /// Channel `0..=15`.
        channel: u8,
        /// 14-bit signed value, `-8192..=8191`.
        value: i16,
    },
    /// Channel pressure (mono aftertouch).
    ChannelPressure {
        /// Channel `0..=15`.
        channel: u8,
        /// Pressure value `0..=127`.
        value: u8,
    },
    /// Polyphonic key pressure.
    PolyAftertouch {
        /// Channel `0..=15`.
        channel: u8,
        /// MIDI key `0..=127`.
        key: u8,
        /// Pressure value `0..=127`.
        value: u8,
    },
    /// MIDI Clock pulse (0xF8). 24 per quarter note.
    Clock,
    /// Real-time Start (0xFA).
    Start,
    /// Real-time Continue (0xFB).
    Continue,
    /// Real-time Stop (0xFC).
    Stop,
    /// Song Position Pointer (0xF2). Value is a 14-bit unsigned MIDI
    /// beats-since-song-start count (1 MIDI beat = 6 clocks).
    SongPosition {
        /// 14-bit beat position.
        position: u16,
    },
}

impl MidiMessage {
    /// Channel for channel-voice messages; `None` for real-time and
    /// system common messages.
    #[must_use]
    pub fn channel(&self) -> Option<u8> {
        match self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::Cc { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PolyAftertouch { channel, .. } => Some(*channel),
            Self::Clock | Self::Start | Self::Continue | Self::Stop | Self::SongPosition { .. } => {
                None
            }
        }
    }
}

/// A timestamped MIDI message tagged with the originating port name.
#[derive(Clone, Debug, PartialEq)]
pub struct MidiInputEvent {
    /// User-facing port name as reported by the OS.
    pub port: String,
    /// Wall-clock nanosecond timestamp (`SystemTime` since the UNIX
    /// epoch on the host thread that received the event). Recovery ordering is
    /// owned separately by [`MidiInputEventClock`].
    pub timestamp_ns: u64,
    /// The decoded message.
    pub message: MidiMessage,
}

/// Shared sequence authority for MIDI inputs consumed by one audio callback.
///
/// Every producer reserves a sequence when its host callback receives the
/// event, before it contends for the bounded input queue lock. A replacement
/// audio callback marks a cutoff as its first action, then consumers discard
/// every event whose receipt precedes that cutoff, including a delayed insert
/// observed by a later audio block.
#[derive(Clone, Debug, Default)]
pub struct MidiInputEventClock {
    next_sequence: Arc<AtomicU64>,
    current_cutoff: Arc<AtomicU64>,
}

impl MidiInputEventClock {
    /// Create an event clock with no active cutoff.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn reserve_event(&self) -> u64 {
        self.next_sequence.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Establish one recovery cutoff in producer ordering.
    ///
    /// This method is intended to be called by the replacement audio callback,
    /// not by the control thread that prepares or starts the stream.
    pub fn mark_replacement_cutoff(&self) -> u64 {
        let cutoff = self.next_sequence.fetch_add(1, Ordering::AcqRel) + 1;
        self.current_cutoff.store(cutoff, Ordering::Release);
        cutoff
    }

    fn current_cutoff(&self) -> u64 {
        self.current_cutoff.load(Ordering::Acquire)
    }
}

/// One bounded MIDI drain after applying the active recovery cutoff.
#[derive(Debug, Default)]
pub struct MidiInputDrain {
    events: Vec<SequencedMidiInputEvent>,
    /// Events deliberately discarded because their reservation preceded the
    /// cutoff.
    pub discarded_before_cutoff: usize,
}

impl MidiInputDrain {
    /// Number of events admitted after the replacement cutoff.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether no event was admitted after the replacement cutoff.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Consume admitted events from the input queue's existing allocation.
    pub fn into_events(self) -> impl Iterator<Item = MidiInputEvent> {
        self.events.into_iter().map(|queued| queued.event)
    }

    #[cfg(test)]
    fn storage_capacity(&self) -> usize {
        self.events.capacity()
    }
}

/// Failure modes for [`MidiInput`].
#[derive(Debug, thiserror::Error)]
pub enum MidiInError {
    /// Could not open the MIDI subsystem.
    #[error("midir: {0}")]
    Init(#[from] midir::InitError),
    /// Could not open a port for input.
    #[error("midir connect: {0}")]
    Connect(#[from] midir::ConnectError<MidirInput>),
    /// No port matched the requested name.
    #[error("no MIDI input port matched `{0}`")]
    NoPort(String),
}

/// Per-port input bookkeeping. The connection is held to keep the
/// callback thread alive; dropping it closes the port.
struct OpenPort {
    name: String,
    _connection: MidiInputConnection<()>,
}

/// Live MIDI input. One [`MidiInput`] can own multiple connections,
/// each draining decoded events into the shared ring.
pub struct MidiInput {
    /// Open connections, in open-order.
    open: Vec<OpenPort>,
    /// Shared event buffer. Each callback invocation pushes one
    /// [`MidiInputEvent`]; [`Self::pump`] drains the whole vec.
    buffer: Arc<Mutex<Vec<SequencedMidiInputEvent>>>,
    /// Soft cap on the buffer length. When the buffer reaches this
    /// size the oldest event is dropped to make room for the newest;
    /// the eviction is silent because losing inbound notes during
    /// catastrophic UI-thread stalls is preferable to unbounded
    /// memory growth on the audio path.
    cap: usize,
    /// Shared ordering authority used by every producer feeding this input.
    event_clock: MidiInputEventClock,
}

#[derive(Debug)]
struct SequencedMidiInputEvent {
    sequence: u64,
    event: MidiInputEvent,
}

impl MidiInput {
    /// Open every input port whose name contains any of `port_substrings`
    /// (case-insensitive). `port_substrings == ["*"]` opens every
    /// available port; an empty slice opens none and yields an input
    /// whose `pump` always returns an empty vec.
    pub fn open(port_substrings: &[&str]) -> Result<Self, MidiInError> {
        Self::open_with_capacity(port_substrings, 4096)
    }

    /// Same as [`Self::open`] but with an explicit ring capacity.
    pub fn open_with_capacity(
        port_substrings: &[&str],
        capacity: usize,
    ) -> Result<Self, MidiInError> {
        Self::open_with_event_clock(port_substrings, capacity, MidiInputEventClock::new())
    }

    /// Open inputs using a shared event-ordering authority.
    ///
    /// Inputs drained by the same audio callback must share one clock so a
    /// recovery cutoff is linearized across every source.
    pub fn open_with_event_clock(
        port_substrings: &[&str],
        capacity: usize,
        event_clock: MidiInputEventClock,
    ) -> Result<Self, MidiInError> {
        let probe = MidirInput::new("neume-probe")?;
        let ports: Vec<MidiInputPort> = probe.ports();
        let buffer: Arc<Mutex<Vec<SequencedMidiInputEvent>>> =
            Arc::new(Mutex::new(Vec::with_capacity(256)));
        let mut open: Vec<OpenPort> = Vec::new();
        for port in ports {
            let name = probe
                .port_name(&port)
                .unwrap_or_else(|_| "unknown".to_owned());
            let wants = port_substrings
                .iter()
                .any(|pat| *pat == "*" || name.to_lowercase().contains(&pat.to_lowercase()));
            if !wants {
                continue;
            }
            // `connect` consumes the MidirInput, so recreate one per
            // port being opened, mirroring `MidiSink::open`.
            let mut one = MidirInput::new("neume")?;
            // Ignore sysex / active-sensing / time-code so the
            // callback only sees musically-relevant messages.
            one.ignore(Ignore::SysexAndTime);
            let buf = buffer.clone();
            let port_name = name.clone();
            let cap = capacity;
            let callback_clock = event_clock.clone();
            let conn = one
                .connect(
                    &port,
                    "neume-in",
                    move |_ts, bytes, _state| {
                        let ts = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map_or(0, |d| d.as_nanos() as u64);
                        let Some(msg) = decode_message(bytes) else {
                            return;
                        };
                        let event = SequencedMidiInputEvent {
                            sequence: callback_clock.reserve_event(),
                            event: MidiInputEvent {
                                port: port_name.clone(),
                                timestamp_ns: ts,
                                message: msg,
                            },
                        };
                        if let Ok(mut guard) = buf.lock() {
                            if guard.len() >= cap {
                                // Drop oldest to bound memory.
                                guard.remove(0);
                            }
                            guard.push(event);
                        }
                    },
                    (),
                )
                .map_err(MidiInError::from)?;
            open.push(OpenPort {
                name,
                _connection: conn,
            });
        }
        Ok(Self {
            open,
            buffer,
            cap: capacity,
            event_clock,
        })
    }

    /// Names of the currently-open input ports.
    #[must_use]
    pub fn open_ports(&self) -> Vec<String> {
        self.open.iter().map(|p| p.name.clone()).collect()
    }

    /// Drain every event received since the previous call. Returns an
    /// empty drain when no events have arrived.
    pub fn pump(&self) -> MidiInputDrain {
        let mut guard = match self.buffer.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        MidiInputDrain {
            events: std::mem::take(&mut *guard),
            discarded_before_cutoff: 0,
        }
    }

    /// Drain events reserved after the current replacement cutoff.
    ///
    /// A pre-cutoff reservation is discarded even when its producer loses the
    /// queue-lock race and appends it after the callback's first drain.
    pub fn pump_after_replacement_cutoff(&self) -> MidiInputDrain {
        let cutoff = self.event_clock.current_cutoff();
        let mut guard = match self.buffer.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut events = std::mem::take(&mut *guard);
        let received = events.len();
        events.retain(|queued| queued.sequence > cutoff);
        MidiInputDrain {
            discarded_before_cutoff: received.saturating_sub(events.len()),
            events,
        }
    }

    /// Push an event into the ring as if it had arrived from a real
    /// port. Used by tests and by the CLI's `--midi-route` injector
    /// to drive the audio thread deterministically.
    pub fn inject(&self, event: MidiInputEvent) {
        let queued = SequencedMidiInputEvent {
            sequence: self.event_clock.reserve_event(),
            event,
        };
        self.inject_sequenced(queued);
    }

    fn inject_sequenced(&self, queued: SequencedMidiInputEvent) {
        if let Ok(mut guard) = self.buffer.lock() {
            if guard.len() >= self.cap {
                guard.remove(0);
            }
            guard.push(queued);
        }
    }

    /// Soft capacity of the per-input ring buffer.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.cap
    }
}

/// Decode one complete MIDI message produced by the `midir` callback.
/// Returns `None` for messages we don't model (sysex F0..F7, MTC F1,
/// tune-request F6, active-sensing FE, etc.).
fn decode_message(bytes: &[u8]) -> Option<MidiMessage> {
    let status = *bytes.first()?;
    // Real-time messages first (single byte, no channel).
    match status {
        0xF8 => return Some(MidiMessage::Clock),
        0xFA => return Some(MidiMessage::Start),
        0xFB => return Some(MidiMessage::Continue),
        0xFC => return Some(MidiMessage::Stop),
        0xF2 => {
            // Song Position Pointer: status + lsb + msb (14-bit).
            let lsb = *bytes.get(1)? & 0x7F;
            let msb = *bytes.get(2)? & 0x7F;
            let pos = u16::from(lsb) | (u16::from(msb) << 7);
            return Some(MidiMessage::SongPosition { position: pos });
        }
        _ => {}
    }
    // Channel-voice messages: top nibble selects message, bottom
    // nibble selects channel.
    let channel = status & 0x0F;
    match status & 0xF0 {
        0x80 => {
            let key = *bytes.get(1)? & 0x7F;
            let velocity = *bytes.get(2)? & 0x7F;
            Some(MidiMessage::NoteOff {
                channel,
                key,
                velocity,
            })
        }
        0x90 => {
            let key = *bytes.get(1)? & 0x7F;
            let velocity = *bytes.get(2)? & 0x7F;
            if velocity == 0 {
                Some(MidiMessage::NoteOff {
                    channel,
                    key,
                    velocity: 0,
                })
            } else {
                Some(MidiMessage::NoteOn {
                    channel,
                    key,
                    velocity,
                })
            }
        }
        0xA0 => {
            let key = *bytes.get(1)? & 0x7F;
            let value = *bytes.get(2)? & 0x7F;
            Some(MidiMessage::PolyAftertouch {
                channel,
                key,
                value,
            })
        }
        0xB0 => {
            let cc = *bytes.get(1)? & 0x7F;
            let value = *bytes.get(2)? & 0x7F;
            Some(MidiMessage::Cc { channel, cc, value })
        }
        0xC0 => {
            let program = *bytes.get(1)? & 0x7F;
            Some(MidiMessage::ProgramChange { channel, program })
        }
        0xD0 => {
            let value = *bytes.get(1)? & 0x7F;
            Some(MidiMessage::ChannelPressure { channel, value })
        }
        0xE0 => {
            let lsb = u16::from(*bytes.get(1)? & 0x7F);
            let msb = u16::from(*bytes.get(2)? & 0x7F);
            let raw = lsb | (msb << 7);
            let value = i32::from(raw) - 8192;
            Some(MidiMessage::PitchBend {
                channel,
                value: value as i16,
            })
        }
        _ => None,
    }
}

/// List every input port name the host advertises. Returns an empty
/// vec when the MIDI subsystem can't be opened (e.g. CI environments
/// without a MIDI stack).
#[must_use]
pub fn list_input_ports() -> Vec<String> {
    let Ok(input) = MidirInput::new("neume-probe") else {
        return Vec::new();
    };
    input
        .ports()
        .iter()
        .filter_map(|p| input.port_name(p).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_note_on() {
        let m = decode_message(&[0x90, 60, 100]).expect("decode");
        match m {
            MidiMessage::NoteOn {
                channel,
                key,
                velocity,
            } => {
                assert_eq!(channel, 0);
                assert_eq!(key, 60);
                assert_eq!(velocity, 100);
            }
            other => panic!("expected NoteOn, got {other:?}"),
        }
    }

    #[test]
    fn note_on_velocity_zero_becomes_note_off() {
        let m = decode_message(&[0x95, 64, 0]).expect("decode");
        match m {
            MidiMessage::NoteOff {
                channel,
                key,
                velocity,
            } => {
                assert_eq!(channel, 5);
                assert_eq!(key, 64);
                assert_eq!(velocity, 0);
            }
            other => panic!("expected NoteOff, got {other:?}"),
        }
    }

    #[test]
    fn decode_note_off() {
        let m = decode_message(&[0x82, 70, 30]).expect("decode");
        assert!(matches!(
            m,
            MidiMessage::NoteOff {
                channel: 2,
                key: 70,
                velocity: 30
            }
        ));
    }

    #[test]
    fn decode_cc() {
        let m = decode_message(&[0xB1, 74, 64]).expect("decode");
        assert!(matches!(
            m,
            MidiMessage::Cc {
                channel: 1,
                cc: 74,
                value: 64
            }
        ));
    }

    #[test]
    fn decode_program_change() {
        let m = decode_message(&[0xC4, 12]).expect("decode");
        assert!(matches!(
            m,
            MidiMessage::ProgramChange {
                channel: 4,
                program: 12
            }
        ));
    }

    #[test]
    fn decode_channel_pressure() {
        let m = decode_message(&[0xD2, 100]).expect("decode");
        assert!(matches!(
            m,
            MidiMessage::ChannelPressure {
                channel: 2,
                value: 100
            }
        ));
    }

    #[test]
    fn decode_poly_aftertouch() {
        let m = decode_message(&[0xA3, 60, 80]).expect("decode");
        assert!(matches!(
            m,
            MidiMessage::PolyAftertouch {
                channel: 3,
                key: 60,
                value: 80
            }
        ));
    }

    #[test]
    fn decode_pitch_bend_center() {
        let m = decode_message(&[0xE0, 0x00, 0x40]).expect("decode");
        match m {
            MidiMessage::PitchBend { channel, value } => {
                assert_eq!(channel, 0);
                assert_eq!(value, 0);
            }
            other => panic!("expected PitchBend, got {other:?}"),
        }
    }

    #[test]
    fn decode_pitch_bend_full_down_and_up() {
        let down = decode_message(&[0xE0, 0x00, 0x00]).expect("decode");
        let up = decode_message(&[0xE0, 0x7F, 0x7F]).expect("decode");
        match down {
            MidiMessage::PitchBend { value, .. } => assert_eq!(value, -8192),
            other => panic!("expected PitchBend, got {other:?}"),
        }
        match up {
            MidiMessage::PitchBend { value, .. } => assert_eq!(value, 8191),
            other => panic!("expected PitchBend, got {other:?}"),
        }
    }

    #[test]
    fn decode_realtime() {
        assert!(matches!(
            decode_message(&[0xF8]).unwrap(),
            MidiMessage::Clock
        ));
        assert!(matches!(
            decode_message(&[0xFA]).unwrap(),
            MidiMessage::Start
        ));
        assert!(matches!(
            decode_message(&[0xFB]).unwrap(),
            MidiMessage::Continue
        ));
        assert!(matches!(
            decode_message(&[0xFC]).unwrap(),
            MidiMessage::Stop
        ));
    }

    #[test]
    fn decode_song_position() {
        let m = decode_message(&[0xF2, 0x40, 0x02]).expect("decode");
        match m {
            MidiMessage::SongPosition { position } => {
                assert_eq!(position, 0x40 | (0x02 << 7));
            }
            other => panic!("expected SongPosition, got {other:?}"),
        }
    }

    #[test]
    fn decode_returns_none_for_unknown_status() {
        // 0xF1 (MIDI Time Code) is not modelled; we return None.
        assert!(decode_message(&[0xF1, 0x00]).is_none());
        // Sysex starts (0xF0) are also not modelled here.
        assert!(decode_message(&[0xF0]).is_none());
        assert!(decode_message(&[]).is_none());
    }

    #[test]
    fn decode_short_buffer_returns_none() {
        // Missing data bytes should not panic.
        assert!(decode_message(&[0x90]).is_none());
        assert!(decode_message(&[0x90, 60]).is_none());
    }

    #[test]
    fn channel_accessor_matches_decoded() {
        assert_eq!(decode_message(&[0x95, 60, 100]).unwrap().channel(), Some(5));
        assert_eq!(decode_message(&[0xF8]).unwrap().channel(), None);
    }

    #[test]
    fn list_input_ports_does_not_panic() {
        let _ = list_input_ports();
    }

    #[test]
    fn open_with_no_match_yields_empty_input() {
        let inp = match MidiInput::open(&["NONEXISTENT_NEUME_TEST_PORT_xyz"]) {
            Ok(i) => i,
            Err(MidiInError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        assert!(inp.open_ports().is_empty());
        assert!(inp.pump().is_empty());
    }

    #[test]
    fn inject_routes_to_pump() {
        // We build an input with no ports and inject directly. This
        // exercises the same buffer path the callback uses.
        let inp = match MidiInput::open(&[]) {
            Ok(i) => i,
            Err(MidiInError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        inp.inject(MidiInputEvent {
            port: "test".into(),
            timestamp_ns: 42,
            message: MidiMessage::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
            },
        });
        let drained = inp.pump();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained.into_events().next().unwrap().port, "test");
        // Second pump returns empty.
        assert!(inp.pump().is_empty());
    }

    #[test]
    fn inject_respects_capacity_by_dropping_oldest() {
        let inp = match MidiInput::open_with_capacity(&[], 4) {
            Ok(i) => i,
            Err(MidiInError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        for i in 0..6u8 {
            inp.inject(MidiInputEvent {
                port: "test".into(),
                timestamp_ns: u64::from(i),
                message: MidiMessage::Cc {
                    channel: 0,
                    cc: 1,
                    value: i,
                },
            });
        }
        let drained = inp.pump();
        assert_eq!(drained.len(), 4);
        let drained = drained.into_events().collect::<Vec<_>>();
        // Oldest two dropped, so the first surviving event has
        // timestamp_ns = 2.
        assert_eq!(drained[0].timestamp_ns, 2);
        assert_eq!(drained[3].timestamp_ns, 5);
    }

    #[test]
    fn replacement_cutoff_rejects_delayed_pre_cutoff_insertion() {
        let clock = MidiInputEventClock::new();
        let inp = match MidiInput::open_with_event_clock(&[], 4, clock.clone()) {
            Ok(i) => i,
            Err(MidiInError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };

        // Deterministically model the strongest interleaving: the producer
        // receives and sequences a gap-era note after the control-side drain,
        // loses the queue-lock race to the replacement callback's cutoff and
        // first drain, then appends the older reservation afterward.
        assert!(inp.pump().is_empty());
        let gap_sequence = clock.reserve_event();
        let cutoff = clock.mark_replacement_cutoff();
        assert!(gap_sequence < cutoff);
        assert!(inp.pump_after_replacement_cutoff().is_empty());
        inp.inject_sequenced(SequencedMidiInputEvent {
            sequence: gap_sequence,
            event: MidiInputEvent {
                port: "gap".into(),
                timestamp_ns: 1,
                message: MidiMessage::NoteOn {
                    channel: 0,
                    key: 60,
                    velocity: 100,
                },
            },
        });
        inp.inject(MidiInputEvent {
            port: "live".into(),
            timestamp_ns: 2,
            message: MidiMessage::NoteOn {
                channel: 0,
                key: 64,
                velocity: 100,
            },
        });

        let queue_capacity = inp.buffer.lock().unwrap().capacity();
        let drain = inp.pump_after_replacement_cutoff();
        assert_eq!(drain.discarded_before_cutoff, 1);
        assert_eq!(drain.len(), 1);
        assert_eq!(drain.storage_capacity(), queue_capacity);
        let events = drain.into_events().collect::<Vec<_>>();
        assert_eq!(events[0].port, "live");
    }
}
