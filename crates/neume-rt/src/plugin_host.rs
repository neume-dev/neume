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
//! [`PluginHost::params`], [`PluginHost::set_param`],
//! [`PluginHost::get_param`], and [`PluginHost::lookup_param_id`] are
//! parameter-introspection / control entry points. They are also not
//! audio-thread safe in the strict sense (they allocate or take the
//! plugin's parameter lock), and are intended to be driven from the
//! same coordination thread that owns `activate` / `deactivate`.
//! Parameter automation that must arrive in-band with audio
//! processing uses [`PluginEvent::ParamValue`] inside the events slice
//! passed to [`PluginHost::process`].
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
/// or VST3 `Event` / `IParameterChanges`).
#[derive(Copy, Clone, Debug, PartialEq)]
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
    /// MIDI pitch bend. `value` is signed and centered at zero;
    /// `-8192` is full-down, `0` is centered, `+8191` is full-up.
    /// Hosts map this to MIDI 0xE0 status with the 14-bit value split
    /// across the two data bytes (LSB first, then MSB).
    PitchBend {
        /// Channel, 0-15.
        channel: u8,
        /// 14-bit signed value, `-8192..=8191`.
        value: i16,
        /// Sample offset inside the block.
        frame: u32,
    },
    /// MIDI channel pressure (aftertouch), 0-127.
    ChannelPressure {
        /// Channel, 0-15.
        channel: u8,
        /// Pressure value, 0-127.
        value: u8,
        /// Sample offset inside the block.
        frame: u32,
    },
    /// MIDI polyphonic key pressure (per-key aftertouch), 0-127.
    PolyAftertouch {
        /// Channel, 0-15.
        channel: u8,
        /// MIDI note number, 0-127.
        key: u8,
        /// Pressure value, 0-127.
        value: u8,
        /// Sample offset inside the block.
        frame: u32,
    },
    /// Per-block parameter automation point. `id` is the plugin's
    /// stable parameter id as reported by [`PluginHost::params`];
    /// `value` is the plain (non-normalized) parameter value for CLAP
    /// or the normalized 0..=1 value for VST3 (each host
    /// implementation converts to the format's expected scale).
    ParamValue {
        /// Plugin-stable parameter id.
        id: u32,
        /// Parameter value at this frame.
        value: f32,
        /// Sample offset inside the block.
        frame: u32,
    },
}

/// Boolean flags describing a single parameter.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct PluginParamFlags {
    /// Automation can be recorded on this parameter.
    pub is_automatable: bool,
    /// Parameter is quantized to integer steps. `value` between
    /// `min` and `max` is interpreted as a discrete step.
    pub is_stepped: bool,
    /// Parameter should not be shown in user interfaces.
    pub is_hidden: bool,
    /// Parameter cannot be changed by the host.
    pub is_readonly: bool,
}

/// Plugin parameter descriptor, returned by [`PluginHost::params`].
///
/// The `value` field is a snapshot of the parameter's current value
/// at the time `params` was called; callers that need the live value
/// should use [`PluginHost::get_param`].
#[derive(Clone, Debug, PartialEq)]
pub struct PluginParam {
    /// Plugin-stable parameter id (CLAP `clap_param_info.id`, VST3
    /// `ParameterInfo.id`).
    pub id: u32,
    /// Human-readable name.
    pub name: String,
    /// Minimum plain value.
    pub min: f32,
    /// Maximum plain value.
    pub max: f32,
    /// Default plain value.
    pub default: f32,
    /// Current value snapshot.
    pub value: f32,
    /// Flags describing the parameter.
    pub flags: PluginParamFlags,
}

/// One resolved MIDI -> plugin-parameter mapping entry, used to
/// describe how a plugin receives MIDI continuous controllers, pitch
/// bend, channel pressure, and polyphonic aftertouch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiMappingEntry {
    /// Channel, 0-15.
    pub channel: u8,
    /// Source of the mapping (controller number, pitch bend, channel
    /// pressure, or per-key polyphonic aftertouch).
    pub source: MidiMappingSource,
    /// Plugin-stable parameter id the mapping targets.
    pub param_id: u32,
}
/// Source of a single [`MidiMappingEntry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMappingSource {
    /// MIDI continuous controller number (0..=127).
    Cc(u8),
    /// 14-bit MIDI pitch bend.
    PitchBend,
    /// MIDI channel pressure (channel aftertouch).
    ChannelPressure,
    /// MIDI polyphonic key pressure on the given key (0..=127).
    PolyAftertouch(u8),
}
/// Resolved MIDI -> parameter mapping for a single plugin, returned
/// by [`PluginHost::midi_mapping_summary`]. The list is sorted by
/// `(channel, source)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiMappingSummary {
    /// All resolved mappings.
    pub entries: Vec<MidiMappingEntry>,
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

    /// List the plugin's parameters. Each entry's `value` is a
    /// snapshot at the time of this call. For plugins that do not
    /// expose any parameter introspection extension this returns the
    /// empty vec.
    ///
    /// Not audio-thread safe; allocates.
    fn params(&self) -> Vec<PluginParam>;

    /// Set a parameter by id. The new value is clamped to the
    /// parameter's range and propagated to the plugin so the next
    /// [`process`](PluginHost::process) call observes it.
    ///
    /// Returns an error if the plugin does not expose a parameter
    /// extension or if `id` does not match any of its parameters.
    fn set_param(&mut self, id: u32, value: f32) -> Result<(), PluginHostError>;

    /// Read the current value of a parameter by id. Returns `None`
    /// when the parameter is unknown or the plugin does not expose
    /// parameter introspection.
    fn get_param(&self, id: u32) -> Option<f32>;

    /// Resolve a parameter id from its human-readable name. Returns
    /// `None` when no parameter matches.
    fn lookup_param_id(&self, name: &str) -> Option<u32>;

    /// Plain `(min, max)` range of a parameter. Returns `None` when
    /// the id is unknown.
    ///
    /// The default implementation walks the snapshot returned by
    /// [`params`](PluginHost::params); implementations that maintain
    /// a cached id-to-range index may override this for efficiency.
    /// Not audio-thread safe by default; callers driving the runtime's
    /// parameter-mapping path should call this at session setup and
    /// cache the result.
    fn param_range(&self, id: u32) -> Option<(f32, f32)> {
        self.params()
            .into_iter()
            .find(|p| p.id == id)
            .map(|p| (p.min, p.max))
    }

    /// Plugin display name.
    fn plugin_name(&self) -> &str;

    /// Plugin vendor name.
    fn plugin_vendor(&self) -> &str;

    /// Resolved MIDI -> plugin-parameter mapping for hosts that
    /// expose one (currently the VST3 host via `IMidiMapping`).
    /// Returns `None` when the host does not implement MIDI mapping
    /// or the plugin reports no mappings.
    ///
    /// Not audio-thread safe.
    fn midi_mapping_summary(&self) -> Option<MidiMappingSummary> {
        None
    }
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

    #[test]
    fn pitch_bend_round_trip() {
        let e = PluginEvent::PitchBend { channel: 2, value: -4096, frame: 12 };
        match e {
            PluginEvent::PitchBend { channel, value, frame } => {
                assert_eq!(channel, 2);
                assert_eq!(value, -4096);
                assert_eq!(frame, 12);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn channel_pressure_round_trip() {
        let e = PluginEvent::ChannelPressure { channel: 5, value: 100, frame: 4 };
        match e {
            PluginEvent::ChannelPressure { channel, value, frame } => {
                assert_eq!(channel, 5);
                assert_eq!(value, 100);
                assert_eq!(frame, 4);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn poly_aftertouch_round_trip() {
        let e = PluginEvent::PolyAftertouch { channel: 1, key: 60, value: 90, frame: 8 };
        match e {
            PluginEvent::PolyAftertouch { channel, key, value, frame } => {
                assert_eq!(channel, 1);
                assert_eq!(key, 60);
                assert_eq!(value, 90);
                assert_eq!(frame, 8);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn param_value_round_trip() {
        let e = PluginEvent::ParamValue { id: 0xDEAD_BEEF, value: 0.75, frame: 16 };
        match e {
            PluginEvent::ParamValue { id, value, frame } => {
                assert_eq!(id, 0xDEAD_BEEF);
                assert!((value - 0.75).abs() < 1e-6);
                assert_eq!(frame, 16);
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn plugin_param_flags_default_is_all_false() {
        let f = PluginParamFlags::default();
        assert!(!f.is_automatable);
        assert!(!f.is_stepped);
        assert!(!f.is_hidden);
        assert!(!f.is_readonly);
    }
}
