//! Device profiles: identity, port roles, channel layout, CC tables,
//! capability projection.
//!
//! A [`DeviceProfile`] is the data record for one piece of external
//! hardware (Digitakt II, ES-9, Launchpad Pro MK3, ...). It carries
//! enough information for neume to resolve a runtime-detected MIDI
//! port + USB descriptor + UDI reply into a fully-typed binding
//! without the user writing a single port string or channel map.
//!
//! Profiles compose by **refines** via [`compose_profiles`], the
//! exact same colimit-pushout mechanism `neume_genres::compose_genres`
//! uses. A leaf profile's overrides take precedence under the
//! right-takes-precedence pushout rule.
//!
//! Profiles can be loaded from TOML strings via [`profile_from_toml`].
//! The TOML format encodes one device profile per file.

#![doc(html_root_url = "https://docs.rs/neume-devices/0.0.0")]

pub mod profile;
pub mod registry;
pub mod resolve;
pub mod resolver;
pub mod udi;

pub use crate::profile::{
    CCMapping, CapabilitySet, ChannelAssignment, ChannelLayout, CvPairing, DeviceProfile,
    LedPalette, PortRole, PortRoles, ProfileError, USBIdentity, compose_profiles,
    profile_from_toml,
};
pub use crate::registry::{
    RegistryError, clear_registry, compose_profile, device, list_devices, load_profiles_from_dir,
    profile_name_from_path, register_device, test_lock,
};
pub use crate::resolve::{Firmware, resolve_capabilities};
pub use crate::resolver::{
    DeviceDescriptors, GENERIC_PROFILE_NAME, generic_profile, resolve_profile,
};
pub use crate::udi::{
    ManufacturerId, UDIInfo, UdiError, parse_universal_device_inquiry,
    universal_device_inquiry_request,
};
