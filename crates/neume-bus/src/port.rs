//! Typed ports for wiring-diagram buses.

use serde::{Deserialize, Serialize};

macro_rules! define_port_kinds {
    (
        $(
            $(#[$variant_doc:meta])*
            $variant:ident => ($name:literal, $vertex:literal),
        )+
    ) => {
        /// The kind of event a port carries.
        ///
        /// Exhaustively enumerated for the well-known kinds; `Custom`
        /// admits user-defined kinds such as `"sysex"` and `"mpe"` as
        /// opaque tags.
        #[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum PortKind {
            $(
                $(#[$variant_doc])*
                $variant,
            )+
            /// User-defined kind with an opaque tag.
            Custom(String),
        }

        /// Stable schema names for every [`PortKind`] variant.
        ///
        /// The enum and schema table expand from the same declaration,
        /// so their variant sets cannot drift independently.
        pub const PORT_KIND_VARIANTS: [(&str, &str); define_port_kinds!(@count $($variant)+) + 1] = [
            $(($name, $vertex),)+
            ("custom", "port_kind.custom"),
        ];
    };
    (@count $($variant:ident)+) => {
        <[()]>::len(&[$(define_port_kinds!(@unit $variant)),+])
    };
    (@unit $variant:ident) => { () };
}

define_port_kinds! {
    /// MIDI 1.0 channel-voice messages.
    Midi => ("midi", "port_kind.midi"),
    /// Open Sound Control.
    Osc => ("osc", "port_kind.osc"),
    /// Control voltage (analog).
    Cv => ("cv", "port_kind.cv"),
    /// PCM audio.
    Audio => ("audio", "port_kind.audio"),
    /// Built-in software synth (the default sound source).
    Synth => ("synth", "port_kind.synth"),
    /// Hardware device by configuration profile.
    Device => ("device", "port_kind.device"),
    /// VST3 plugin instrument.
    Vst3 => ("vst3", "port_kind.vst3"),
    /// CLAP plugin instrument.
    Clap => ("clap", "port_kind.clap"),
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

    /// Whether values carried by this upstream kind can flow into a
    /// downstream port kind.
    ///
    /// In addition to identical carrier kinds, MIDI events can feed
    /// the runtime adapters that host synths, external device
    /// profiles, plugins, and OSC destinations.
    #[must_use]
    pub fn can_flow_to(&self, downstream: &Self) -> bool {
        self.compatible_with(downstream)
            || matches!(
                (self, downstream),
                (
                    Self::Midi,
                    Self::Synth | Self::Device | Self::Vst3 | Self::Clap | Self::Osc
                )
            )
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

    #[test]
    fn midi_flows_to_runtime_instrument_adapters_but_not_audio() {
        for downstream in [
            PortKind::Synth,
            PortKind::Device,
            PortKind::Vst3,
            PortKind::Clap,
            PortKind::Osc,
        ] {
            assert!(PortKind::Midi.can_flow_to(&downstream));
        }
        assert!(!PortKind::Midi.can_flow_to(&PortKind::Audio));
    }
}
