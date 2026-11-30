//! Real-time MIDI output via `midir`.
//!
//! [`MidiSink`] owns one or more `MidiOutputConnection`s keyed by
//! port name. Audio threads push `MidiMessage` values into a
//! lock-free SPSC ring; a dedicated MIDI sender thread drains the
//! ring and forwards bytes to the open ports.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use midir::{MidiOutput, MidiOutputConnection, MidiOutputPort};

/// A short MIDI message (status + up to two data bytes) tagged with
/// the destination port name. `destination` is the user-facing port
/// name as listed by the OS; an empty string means "all open ports".
#[derive(Clone, Debug)]
pub struct MidiMessage {
    /// Destination port name (empty = broadcast).
    pub destination: String,
    /// Sample frame offset relative to the audio block's start.
    pub frame_offset: u32,
    /// Three-byte MIDI message. For two-byte messages the third byte
    /// is `0` and ignored by the OS driver.
    pub bytes: [u8; 3],
    /// Number of valid bytes in `bytes` (`2` or `3`).
    pub len: u8,
}

impl MidiMessage {
    /// Note-on, channel `0..=15`, key `0..=127`, velocity `1..=127`.
    /// A velocity of zero is silently promoted to the channel's
    /// running note-off equivalent.
    #[must_use]
    pub fn note_on(channel: u8, key: u8, velocity: u8, destination: &str) -> Self {
        let ch = channel & 0x0F;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0x90 | ch, key & 0x7F, velocity & 0x7F],
            len: 3,
        }
    }

    /// Note-off, channel `0..=15`, key `0..=127`, velocity `0..=127`.
    #[must_use]
    pub fn note_off(channel: u8, key: u8, velocity: u8, destination: &str) -> Self {
        let ch = channel & 0x0F;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0x80 | ch, key & 0x7F, velocity & 0x7F],
            len: 3,
        }
    }

    /// Continuous controller change.
    #[must_use]
    pub fn cc(channel: u8, cc: u8, value: u8, destination: &str) -> Self {
        let ch = channel & 0x0F;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0xB0 | ch, cc & 0x7F, value & 0x7F],
            len: 3,
        }
    }

    /// Pitch-bend change. `value` is a signed 14-bit number;
    /// `-8192` is full-down, `0` is center, `+8191` is full-up.
    #[must_use]
    pub fn pitch_bend(channel: u8, value: i16, destination: &str) -> Self {
        let ch = channel & 0x0F;
        let v = (i32::from(value) + 8192).clamp(0, 0x3FFF) as u16;
        let lsb = (v & 0x7F) as u8;
        let msb = ((v >> 7) & 0x7F) as u8;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0xE0 | ch, lsb, msb],
            len: 3,
        }
    }

    /// Channel pressure (mono aftertouch).
    #[must_use]
    pub fn channel_pressure(channel: u8, value: u8, destination: &str) -> Self {
        let ch = channel & 0x0F;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0xD0 | ch, value & 0x7F, 0],
            len: 2,
        }
    }

    /// Polyphonic key pressure (per-note aftertouch).
    #[must_use]
    pub fn poly_aftertouch(channel: u8, key: u8, value: u8, destination: &str) -> Self {
        let ch = channel & 0x0F;
        Self {
            destination: destination.to_owned(),
            frame_offset: 0,
            bytes: [0xA0 | ch, key & 0x7F, value & 0x7F],
            len: 3,
        }
    }

    /// Stamp a sub-block frame offset onto the message. Builder
    /// style.
    #[must_use]
    pub fn with_offset(mut self, frame_offset: u32) -> Self {
        self.frame_offset = frame_offset;
        self
    }
}

/// Failure modes for [`MidiSink`].
#[derive(Debug, thiserror::Error)]
pub enum MidiError {
    /// Could not open the MIDI subsystem.
    #[error("midir: {0}")]
    Init(#[from] midir::InitError),
    /// Could not open a port for output.
    #[error("midir connect: {0}")]
    Connect(#[from] midir::ConnectError<MidiOutput>),
    /// No port matched the requested name.
    #[error("no MIDI port matched `{0}`")]
    NoPort(String),
    /// Send buffer full or the receiver thread terminated.
    #[error("send buffer is full or receiver dropped")]
    SendFailed,
}

/// Forward one message to every connection whose port name matches
/// the message destination (an empty destination broadcasts to all).
fn deliver_to_ports(conns: &mut [(String, MidiOutputConnection)], msg: &MidiMessage) {
    let bytes = &msg.bytes[..usize::from(msg.len.min(3))];
    for (name, conn) in conns.iter_mut() {
        if msg.destination.is_empty()
            || name
                .to_lowercase()
                .contains(&msg.destination.to_lowercase())
        {
            let _ = conn.send(bytes);
        }
    }
}

/// Live MIDI sink. One sink can own multiple connections.
pub struct MidiSink {
    sender: crossbeam_channel::Sender<MidiMessage>,
    /// Names of the currently-open ports.
    ports: Vec<String>,
    /// Set to `true` to ask the sender thread to exit; joined in
    /// `Drop`.
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl MidiSink {
    /// Open MIDI ports whose names contain any of `port_substrings`
    /// (case-insensitive). A `port_substrings` value of `["*"]`
    /// opens every available port; an empty slice opens none and
    /// produces a sink that swallows all messages.
    pub fn open(port_substrings: &[&str]) -> Result<Self, MidiError> {
        let midi_out = MidiOutput::new("neume")?;
        let ports: Vec<MidiOutputPort> = midi_out.ports();
        let mut connections: Vec<(String, MidiOutputConnection)> = Vec::new();
        for port in ports {
            let name = midi_out
                .port_name(&port)
                .unwrap_or_else(|_| "unknown".to_owned());
            let wants = port_substrings
                .iter()
                .any(|pat| *pat == "*" || name.to_lowercase().contains(&pat.to_lowercase()));
            if wants {
                // Each MidiOutputConnection consumes the MidiOutput,
                // so we have to recreate one per port.
                let one = MidiOutput::new("neume")?;
                let conn = one.connect(&port, "neume-out").map_err(MidiError::from)?;
                connections.push((name, conn));
            }
        }
        Self::spawn(connections)
    }

    /// Spawn the sender thread around `connections`. Returns a
    /// sink whose `send` posts to the thread.
    fn spawn(connections: Vec<(String, MidiOutputConnection)>) -> Result<Self, MidiError> {
        let ports = connections.iter().map(|(n, _)| n.clone()).collect();
        let (tx, rx) = crossbeam_channel::bounded::<MidiMessage>(4096);
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let mut conns = connections;
        let join = std::thread::Builder::new()
            .name("neume-midi-tx".to_owned())
            .spawn(move || {
                while !shutdown_clone.load(Ordering::SeqCst) {
                    match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                        Ok(msg) => deliver_to_ports(&mut conns, &msg),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
                // Deliver anything still queued when asked to shut down.
                // A stop / quit note-off flush is posted just before the
                // sink drops, so draining here is what actually gets the
                // CC120 / CC123 panic to the hardware before the port
                // connections close.
                while let Ok(msg) = rx.try_recv() {
                    deliver_to_ports(&mut conns, &msg);
                }
            })
            .map_err(|_| MidiError::SendFailed)?;
        Ok(Self {
            sender: tx,
            ports,
            shutdown,
            join: Some(join),
        })
    }

    /// Names of currently-open output ports.
    #[must_use]
    pub fn open_ports(&self) -> &[String] {
        &self.ports
    }

    /// Enqueue a MIDI message for the sender thread. Returns an
    /// error if the buffer is full (signalling overload).
    pub fn send(&self, msg: MidiMessage) -> Result<(), MidiError> {
        self.sender.try_send(msg).map_err(|_| MidiError::SendFailed)
    }

    /// Build a sink that records every delivered message into a shared
    /// buffer instead of forwarding bytes to hardware ports. The sink
    /// keeps the same architecture as [`open`](Self::open) (bounded
    /// channel plus a dedicated drain thread that empties the queue on
    /// shutdown), so it exercises the exact non-blocking `send` path and
    /// the drop-time flush. Returned alongside the capture buffer the
    /// caller reads once the drain thread has forwarded the messages.
    #[doc(hidden)]
    #[must_use]
    pub fn capturing() -> (Self, Arc<Mutex<Vec<MidiMessage>>>) {
        let captured: Arc<Mutex<Vec<MidiMessage>>> = Arc::new(Mutex::new(Vec::new()));
        let captured_thread = captured.clone();
        let (tx, rx) = crossbeam_channel::bounded::<MidiMessage>(4096);
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_clone = shutdown.clone();
        let join = std::thread::Builder::new()
            .name("neume-midi-capture".to_owned())
            .spawn(move || {
                let record = |msg: MidiMessage| {
                    if let Ok(mut buf) = captured_thread.lock() {
                        buf.push(msg);
                    }
                };
                while !shutdown_clone.load(Ordering::SeqCst) {
                    match rx.recv_timeout(std::time::Duration::from_millis(5)) {
                        Ok(msg) => record(msg),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
                while let Ok(msg) = rx.try_recv() {
                    record(msg);
                }
            })
            .expect("spawn capture thread");
        (
            Self {
                sender: tx,
                ports: Vec::new(),
                shutdown,
                join: Some(join),
            },
            captured,
        )
    }
}

impl Drop for MidiSink {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

/// List every output port name the host advertises. Returns an empty
/// vec when the MIDI subsystem can't be opened (e.g. CI environments
/// without an audio stack).
pub fn list_output_ports() -> Vec<String> {
    let Ok(out) = MidiOutput::new("neume-probe") else {
        return Vec::new();
    };
    out.ports()
        .iter()
        .filter_map(|p| out.port_name(p).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_on_status_byte() {
        let m = MidiMessage::note_on(0, 60, 100, "drums");
        assert_eq!(m.bytes, [0x90, 60, 100]);
        assert_eq!(m.len, 3);
        let m = MidiMessage::note_on(15, 60, 100, "");
        assert_eq!(m.bytes[0], 0x9F);
    }

    #[test]
    fn note_off_status_byte() {
        let m = MidiMessage::note_off(0, 60, 0, "drums");
        assert_eq!(m.bytes, [0x80, 60, 0]);
    }

    #[test]
    fn cc_status_byte() {
        let m = MidiMessage::cc(2, 74, 64, "lead");
        assert_eq!(m.bytes, [0xB2, 74, 64]);
    }

    #[test]
    fn frame_offset_builder() {
        let m = MidiMessage::note_on(0, 60, 100, "drums").with_offset(512);
        assert_eq!(m.frame_offset, 512);
    }

    #[test]
    fn list_output_ports_does_not_panic() {
        // Just ensure the call returns without panicking; in CI the
        // list may be empty.
        let _ = list_output_ports();
    }

    #[test]
    fn cc_clamps_high_bit() {
        let m = MidiMessage::cc(0, 200, 200, "");
        // Top bits stripped via & 0x7F.
        assert_eq!(m.bytes[1], 72);
        assert_eq!(m.bytes[2], 72);
    }

    #[test]
    fn open_with_nonexistent_port_yields_empty_sink() {
        // Asking for a port substring that can't match anything should
        // still succeed and return a sink with no open ports.
        let sink = match MidiSink::open(&["NONEXISTENT_PORT_xyz_neume_test"]) {
            Ok(s) => s,
            Err(MidiError::Init(_)) => return, // no MIDI subsystem in CI
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        assert!(sink.open_ports().is_empty());
    }

    #[test]
    fn enqueue_and_drain_many_events() {
        // With no ports open, sends are accepted by the channel and
        // silently discarded by the sender thread. We verify that we
        // can push and observe no errors for capacity-1 events.
        let sink = match MidiSink::open(&[]) {
            Ok(s) => s,
            Err(MidiError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        // Push a moderate number; sender thread drains them on a
        // 50ms tick so plenty get consumed.
        for i in 0..128 {
            let msg = MidiMessage::note_on(0, (i % 128) as u8, 100, "");
            sink.send(msg).expect("send should succeed");
        }
    }

    #[test]
    fn overflow_rejects_newest_when_full() {
        // The internal bounded ring is 4096. We need to overflow it
        // without giving the sender thread a chance to drain. The
        // sender uses recv_timeout(50ms), so a tight burst from this
        // thread will saturate the channel before the receiver wakes.
        // We open the sink with no ports (sender thread does almost
        // no work, but still sleeps 50ms between polls when empty,
        // and we burst fast).
        let sink = match MidiSink::open(&[]) {
            Ok(s) => s,
            Err(MidiError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        // Push capacity (4096) + 1 events as fast as possible.
        let mut last_err = None;
        let mut accepted = 0usize;
        for i in 0..4097 {
            let msg = MidiMessage::note_on(0, (i % 128) as u8, 100, "");
            match sink.send(msg) {
                Ok(()) => accepted += 1,
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }
        // Overflow semantics observed: crossbeam-channel bounded
        // try_send rejects the *newest* message when full
        // (returns Err(TrySendError::Full)). Older queued events are
        // preserved. We accept that some may have been drained.
        if let Some(err) = last_err {
            assert!(matches!(err, MidiError::SendFailed));
            assert!(accepted >= 1);
        } else {
            // The sender drained fast enough that no overflow
            // occurred; that's also acceptable as long as all
            // 4097 fit through the pipe.
            assert_eq!(accepted, 4097);
        }
    }

    #[test]
    fn capturing_sink_records_every_message_including_drop_flush() {
        let (sink, captured) = MidiSink::capturing();
        assert!(sink.open_ports().is_empty());
        for i in 0..8u8 {
            sink.send(MidiMessage::cc(0, 120, i, "")).expect("send ok");
        }
        // Dropping the sink joins the drain thread, which forwards any
        // still-queued messages before exiting.
        drop(sink);
        let buf = captured.lock().expect("capture buffer");
        assert_eq!(buf.len(), 8);
        for (i, msg) in buf.iter().enumerate() {
            assert_eq!(msg.bytes, [0xB0, 120, i as u8]);
        }
    }

    #[test]
    fn drop_sink_mid_send_does_not_panic() {
        let sink = match MidiSink::open(&[]) {
            Ok(s) => s,
            Err(MidiError::Init(_)) => return,
            Err(e) => panic!("unexpected error: {e:?}"),
        };
        for i in 0..32 {
            let _ = sink.send(MidiMessage::note_on(0, (i % 128) as u8, 100, ""));
        }
        drop(sink);
    }
}
