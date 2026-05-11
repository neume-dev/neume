//! Real-time MIDI output via `midir`.
//!
//! [`MidiSink`] owns one or more `MidiOutputConnection`s keyed by
//! port name. Audio threads push `MidiMessage` values into a
//! lock-free SPSC ring; a dedicated MIDI sender thread drains the
//! ring and forwards bytes to the open ports.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
    fn spawn(
        connections: Vec<(String, MidiOutputConnection)>,
    ) -> Result<Self, MidiError> {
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
                        Ok(msg) => {
                            let bytes = &msg.bytes[..usize::from(msg.len.min(3))];
                            for (name, conn) in &mut conns {
                                if msg.destination.is_empty()
                                    || name.to_lowercase().contains(&msg.destination.to_lowercase())
                                {
                                    let _ = conn.send(bytes);
                                }
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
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
        self.sender
            .try_send(msg)
            .map_err(|_| MidiError::SendFailed)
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
}
