//! Audio-thread plugin host trait shared by the CLAP and VST3
//! integrations.
//!
//! # Audio-thread safety
//!
//! [`PluginHost::process`] is the only method that is guaranteed
//! audio-thread safe: implementations must not allocate, lock, or
//! make blocking system calls inside it. [`PluginHost::activate`]
//! and [`PluginHost::deactivate`] are the lifecycle entry points and
//! are explicitly **not** audio-thread safe: they may allocate audio
//! buffers, run the plugin's `init` / `activate` callbacks (which in
//! turn may call into the platform), and may take locks inside the
//! plugin implementation. Drive both from a non-realtime thread and
//! send the activated host to the audio thread via the existing
//! command-channel pattern in `neume_live::runtime`.
//!
//! Plugins may post messages (parameter automation tail, log lines,
//! GUI updates) back to the host. Those callbacks are routed through
//! a non-realtime worker; the audio thread only ever sees the
//! [`PluginHost`] trait surface.

use std::fmt;

/// Per-block plugin event delivered to [`PluginHost::process`].
///
/// `frame` is the sample offset inside the block at which the event
/// should fire. The host implementation translates this into the
/// plugin format's native event representation (CLAP `clap_event_*`
/// or VST3 `Event` / `ProcessContext`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PluginEvent {
    /// MIDI note-on.
    NoteOn {
        /// Channel, 0-15.
        channel: u8,
        /// MIDI note number.
        key: u8,
        /// Velocity, 0-127.
        velocity: u8,
        /// Sample offset inside the block.
        frame: u32,
    },
    /// MIDI note-off.
    NoteOff {
        /// Channel, 0-15.
        channel: u8,
        /// MIDI note number.
        key: u8,
        /// Sample offset inside the block.
        frame: u32,
    },
    /// MIDI continuous controller.
    Cc {
        /// Channel, 0-15.
        channel: u8,
        /// Controller number, 0-127.
        cc: u8,
        /// Controller value, 0-127.
        value: u8,
        /// Sample offset inside the block.
        frame: u32,
    },
}

/// Errors raised by the plugin host lifecycle.
#[derive(Debug)]
pub enum PluginHostError {
    /// The plugin factory rejected instantiation.
    InstantiationFailed(String),
    /// `activate` returned an error or the plugin refused the
    /// supplied audio configuration.
    ActivationFailed(String),
    /// `process` was called before `activate`.
    NotActivated,
    /// Host-side callback failure (audio I/O wiring, parameter map,
    /// etc.).
    HostFailure(String),
}

impl fmt::Display for PluginHostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InstantiationFailed(msg) => write!(f, "plugin instantiation failed: {msg}"),
            Self::ActivationFailed(msg) => write!(f, "plugin activation failed: {msg}"),
            Self::NotActivated => write!(f, "plugin process() called before activate()"),
            Self::HostFailure(msg) => write!(f, "plugin host failure: {msg}"),
        }
    }
}

impl std::error::Error for PluginHostError {}

/// Audio-thread plugin host trait.
///
/// Implementations wrap a single plugin instance and expose three
/// lifecycle phases:
///
/// 1. [`activate`](PluginHost::activate): non-realtime; commit a
///    sample rate and a maximum block size and let the plugin
///    allocate its working buffers.
/// 2. [`process`](PluginHost::process): realtime-safe; one stereo
///    interleaved block in, one stereo interleaved block out, with
///    a sub-block-accurate event list.
/// 3. [`deactivate`](PluginHost::deactivate): non-realtime; release
///    the plugin's working buffers.
pub trait PluginHost: Send {
    /// Activate at a known sample rate and maximum block size.
    /// Must be called before [`process`](PluginHost::process).
    ///
    /// Not audio-thread safe.
    fn activate(
        &mut self,
        sample_rate: f32,
        max_block_size: usize,
    ) -> Result<(), PluginHostError>;

    /// Process one stereo block. `input` and `output` are
    /// interleaved stereo buffers of length `2 * frames`. Events are
    /// sorted by `frame` ascending; the host implementation is
    /// responsible for translating them into the plugin format's
    /// native event representation.
    ///
    /// Audio-thread safe.
    fn process(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        events: &[PluginEvent],
    ) -> Result<(), PluginHostError>;

    /// Deactivate the plugin and release its working buffers.
    ///
    /// Not audio-thread safe.
    fn deactivate(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_smoke() {
        let e = PluginHostError::InstantiationFailed("oops".into());
        assert!(format!("{e}").contains("oops"));
        let e = PluginHostError::ActivationFailed("bad rate".into());
        assert!(format!("{e}").contains("bad rate"));
        let e = PluginHostError::NotActivated;
        assert!(format!("{e}").contains("activate"));
        let e = PluginHostError::HostFailure("io".into());
        assert!(format!("{e}").contains("io"));
    }

    #[test]
    fn event_variants_are_copy() {
        let n = PluginEvent::NoteOn {
            channel: 0,
            key: 60,
            velocity: 100,
            frame: 0,
        };
        let copy = n;
        let again = copy;
        match again {
            PluginEvent::NoteOn { key, .. } => assert_eq!(key, 60),
            _ => unreachable!(),
        }
    }
}
