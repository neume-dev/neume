//! Typed ports for wiring-diagram buses.

use serde::{Deserialize, Serialize};

/// The kind of event a port carries.
///
/// Exhaustively enumerated for the well-known kinds; `Custom` admits
/// user-defined kinds (e.g. `"sysex"`, `"mpe"`) as opaque tags.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortKind {
    /// MIDI 1.0 channel-voice messages.
    Midi,
    /// Open Sound Control.
    Osc,
    /// Control voltage (analog).
    Cv,
    /// PCM audio.
    Audio,
    /// Built-in software synth (the default sound source).
    Synth,
    /// Hardware device by configuration profile.
    Device,
    /// VST3 plugin instrument.
    Vst3,
    /// CLAP plugin instrument.
    Clap,
    /// User-defined kind with an opaque tag.
    Custom(String),
}

impl PortKind {
    /// True if two `PortKind`s are pair-compatible for direct connection.
    /// Two `Midi` ports are compatible; `Midi` and `Osc` are not; two
    /// identical `Custom(tag)` are compatible; mixed `Custom` tags are not.
    #[must_use]
    pub fn compatible_with(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Midi, Self::Midi)
            | (Self::Osc, Self::Osc)
            | (Self::Cv, Self::Cv)
            | (Self::Audio, Self::Audio)
            | (Self::Synth, Self::Synth)
            | (Self::Device, Self::Device)
            | (Self::Vst3, Self::Vst3)
            | (Self::Clap, Self::Clap) => true,
            (Self::Custom(a), Self::Custom(b)) => a == b,
            _ => false,
        }
    }
}

/// A named port with a [`PortKind`] annotation.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Port {
    /// Port name (e.g. `"in"`, `"out"`, `"sidechain"`).
    pub name: String,
    /// Event kind carried on this port.
    pub kind: PortKind,
}

impl Port {
    /// Construct a port.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: PortKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_pair_compatible() {
        assert!(PortKind::Midi.compatible_with(&PortKind::Midi));
    }

    #[test]
    fn cross_kinds_incompatible() {
        assert!(!PortKind::Midi.compatible_with(&PortKind::Audio));
        assert!(!PortKind::Cv.compatible_with(&PortKind::Osc));
    }

    #[test]
    fn matching_custom_tags_compatible() {
        let mpe1 = PortKind::Custom("mpe".into());
        let mpe2 = PortKind::Custom("mpe".into());
        assert!(mpe1.compatible_with(&mpe2));
    }

    #[test]
    fn mismatching_custom_tags_incompatible() {
        let mpe = PortKind::Custom("mpe".into());
        let sysex = PortKind::Custom("sysex".into());
        assert!(!mpe.compatible_with(&sysex));
    }
}
