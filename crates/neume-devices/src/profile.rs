//! [`DeviceProfile`] and its constituent records.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use neume_genres::{ComposeError, pushout};

/// USB and display identity for one device family member.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct USBIdentity {
    /// Human-readable vendor name (`Elektron`, `Novation`, ...).
    #[serde(default)]
    pub vendor_name: String,
    /// Human-readable model name (`Digitakt II`, ...).
    #[serde(default)]
    pub model_name: String,
    /// 16-bit USB vendor id; `0` if unknown.
    #[serde(default)]
    pub vendor_id: u32,
    /// 16-bit USB product ids this profile applies to.
    #[serde(default)]
    pub product_ids: Vec<u32>,
    /// 14-bit family code from the device's UDI reply.
    #[serde(default)]
    pub udi_family: Option<u32>,
    /// 14-bit family-member code from UDI reply.
    #[serde(default)]
    pub udi_family_member: Option<u32>,
}

/// One MIDI port presented by a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortRole {
    /// Port kind: `daw`, `midi`, `din`, `control_surface`, ...
    pub kind: String,
    /// Substring (case-insensitive) the OS port name must contain.
    pub name_glob: String,
    /// `in`, `out`, or `duplex` (default).
    #[serde(default = "default_duplex")]
    pub direction: String,
}

fn default_duplex() -> String {
    "duplex".into()
}

/// Container for the device's port roles.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortRoles {
    /// Roles in source order.
    #[serde(default)]
    pub role: Vec<PortRole>,
}

/// Single `track -> MIDI channel` mapping.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelAssignment {
    /// 1-indexed device-side track.
    pub track: u32,
    /// 0-indexed MIDI channel.
    pub channel: u8,
}

/// Per-track MIDI channel map for a multi-track device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelLayout {
    /// Default `auto channel` value when the device has one.
    #[serde(default)]
    pub auto_channel_default: Option<u8>,
    /// One entry per device track.
    #[serde(default)]
    pub per_track: Vec<ChannelAssignment>,
}

/// One `parameter -> CC / NRPN` binding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CCMapping {
    /// Symbolic parameter name.
    pub param: String,
    /// 7-bit CC number (`0..127`); `None` for NRPN-only.
    #[serde(default)]
    pub cc: Option<u8>,
    /// NRPN MSB.
    #[serde(default)]
    pub nrpn_msb: Option<u8>,
    /// NRPN LSB.
    #[serde(default)]
    pub nrpn_lsb: Option<u8>,
    /// Inclusive `(low, high)` value range.
    #[serde(default = "default_value_range")]
    pub value_range: [i32; 2],
}

fn default_value_range() -> [i32; 2] {
    [0, 127]
}

/// A 4-tuple firmware version `(major, minor, patch, build)`.
pub type FirmwareTuple = [u32; 4];

/// Firmware-version-bounded capability block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySet {
    /// Inclusive lower bound.
    #[serde(default = "default_firmware_min")]
    pub firmware_min: FirmwareTuple,
    /// Inclusive upper bound; `None` for unbounded.
    #[serde(default)]
    pub firmware_max: Option<FirmwareTuple>,
    /// CC / NRPN bindings on this firmware band.
    #[serde(default)]
    pub cc: Vec<CCMapping>,
}

impl Default for CapabilitySet {
    fn default() -> Self {
        Self {
            firmware_min: default_firmware_min(),
            firmware_max: None,
            cc: Vec::new(),
        }
    }
}

fn default_firmware_min() -> FirmwareTuple {
    [0, 0, 0, 0]
}

/// Pad-grid + colour-palette description.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedPalette {
    /// Number of pads in the X direction.
    #[serde(default)]
    pub grid_width: u32,
    /// Number of pads in the Y direction.
    #[serde(default)]
    pub grid_height: u32,
    /// Vendor SysEx header bytes.
    #[serde(default)]
    pub sysex_header: Vec<u8>,
    /// Indexed-palette size; `0` for true-RGB.
    #[serde(default)]
    pub palette_size: u32,
}

/// One paired gate + pitch CV channel pair.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CvPairing {
    /// 0-indexed voice number.
    pub pair_index: u32,
    /// 0-indexed audio channel carrying the gate.
    pub gate_channel: u32,
    /// 0-indexed audio channel carrying the pitch CV.
    pub pitch_channel: u32,
    /// Optional 0-indexed audio channel for velocity CV.
    #[serde(default)]
    pub velocity_channel: Option<u32>,
}

/// One external device's profile, as data.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceProfile {
    /// Registry key, slash-separated.
    #[serde(default)]
    pub name: String,
    /// Free-form notes.
    #[serde(default)]
    pub description: String,
    /// USB + display identity.
    #[serde(default)]
    pub identity: USBIdentity,
    /// MIDI port roles.
    #[serde(default)]
    pub ports: PortRoles,
    /// Per-track MIDI channel map.
    #[serde(default)]
    pub channel_layout: Option<ChannelLayout>,
    /// Firmware-bounded capability tables.
    #[serde(default)]
    pub capabilities: Vec<CapabilitySet>,
    /// Grid + palette description for grid controllers.
    #[serde(default)]
    pub led_palette: Option<LedPalette>,
    /// Paired gate/pitch CV outputs.
    #[serde(default)]
    pub cv_pairings: Vec<CvPairing>,
    /// Names of profiles this one refines.
    #[serde(default)]
    pub refines: Vec<String>,
    /// Vendor-specific scalars.
    #[serde(default)]
    pub parameters: std::collections::BTreeMap<String, serde_json::Value>,
    /// Bibliographic / manual references.
    #[serde(default)]
    pub references: Vec<String>,
}

/// Errors raised while loading or composing a [`DeviceProfile`].
#[derive(Debug, Error)]
pub enum ProfileError {
    /// TOML deserialisation failure.
    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),
    /// Pushout error during compose_profiles.
    #[error("profile compose error: {0}")]
    Compose(#[from] ComposeError),
}

/// Load a single [`DeviceProfile`] from a TOML source. The `name`
/// argument fills the profile's registry key (TOML files don't
/// usually carry their own name; the registry uses the file path).
pub fn profile_from_toml(name: &str, source: &str) -> Result<DeviceProfile, ProfileError> {
    let mut profile: DeviceProfile = toml::from_str(source)?;
    if profile.name.is_empty() {
        name.clone_into(&mut profile.name);
    }
    Ok(profile)
}

/// Pushout two device profiles into one with the right-takes-
/// precedence rule. Reuses the [`pushout`](neume_genres::pushout)
/// adapter so the semantics match `compose_genres` exactly.
pub fn compose_profiles(
    left: &DeviceProfile,
    right: &DeviceProfile,
    name: &str,
    policy: Option<&str>,
) -> Result<DeviceProfile, ProfileError> {
    let mut composed = pushout(left, right, policy)?;
    name.clone_into(&mut composed.name);
    composed.refines = Vec::new();
    Ok(composed)
}
