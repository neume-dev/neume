//! Match runtime device descriptors to a [`DeviceProfile`].
//!
//! Three signals identify a connected device:
//!
//! 1. OS-reported MIDI port-name string (e.g. `"Digitakt II"`,
//!    `"Launchpad Pro MK3 LPProMK3 DAW Out"`).
//! 2. Optional USB `(vendor_id, product_id)` from the platform
//!    descriptor.
//! 3. Optional Universal Device Inquiry reply bytes from a SysEx
//!    handshake.
//!
//! [`resolve_profile`] consumes all three and returns the
//! fully-flattened ([`DeviceRegistry::compose`]'d) profile whose identity
//! matches best. Resolution order:
//!
//! 1. USB VID/PID exact match (strongest signal).
//! 2. UDI family / family-member match.
//! 3. Port-name substring match against any registered profile's
//!    port roles (case-insensitive).
//! 4. Generic fallback via [`generic_profile`].
//!
//! Resolution is *total*: [`resolve_profile`] always returns a
//! profile and never raises.

use crate::profile::{DeviceProfile, USBIdentity};
use crate::registry::DeviceRegistry;
use crate::udi::{UDIInfo, parse_universal_device_inquiry};

/// Registry name used for the catch-all profile.
pub const GENERIC_PROFILE_NAME: &str = "generic";

/// Return the catch-all profile used when no registered profile
/// matches the runtime descriptors. When `generic` is registered,
/// returns its composed form; otherwise returns an in-memory
/// minimal profile with `name = "generic"` and a `Generic` vendor.
pub fn generic_profile(registry: &DeviceRegistry) -> DeviceProfile {
    if registry.get(GENERIC_PROFILE_NAME).is_some() {
        if let Ok(p) = registry.compose(GENERIC_PROFILE_NAME) {
            return p;
        }
    }
    DeviceProfile {
        name: GENERIC_PROFILE_NAME.to_owned(),
        identity: USBIdentity {
            vendor_name: "Generic".to_owned(),
            ..USBIdentity::default()
        },
        ..DeviceProfile::default()
    }
}

fn match_by_vid_pid(
    registry: &DeviceRegistry,
    vid_pid: Option<(u32, u32)>,
) -> Option<DeviceProfile> {
    let (vid, pid) = vid_pid?;
    for name in registry.names() {
        let Some(composed) = compose_or_skip(registry, &name) else {
            continue;
        };
        if composed.identity.vendor_id == vid && composed.identity.product_ids.contains(&pid) {
            return Some(composed);
        }
    }
    None
}

fn match_by_udi(registry: &DeviceRegistry, udi: Option<&UDIInfo>) -> Option<DeviceProfile> {
    let udi = udi?;
    for name in registry.names() {
        let Some(composed) = compose_or_skip(registry, &name) else {
            continue;
        };
        let family_ok = composed
            .identity
            .udi_family
            .is_some_and(|f| f == u32::from(udi.family));
        let member_ok = composed
            .identity
            .udi_family_member
            .is_some_and(|m| m == u32::from(udi.family_member));
        if family_ok && member_ok {
            return Some(composed);
        }
    }
    None
}

fn match_by_port_name(registry: &DeviceRegistry, port_name: Option<&str>) -> Option<DeviceProfile> {
    let name = port_name?;
    if name.is_empty() {
        return None;
    }
    let name_lower = name.to_lowercase();
    for entry in registry.names() {
        let Some(composed) = compose_or_skip(registry, &entry) else {
            continue;
        };
        for role in &composed.ports.role {
            let glob = role.name_glob.to_lowercase();
            if !glob.is_empty() && name_lower.contains(&glob) {
                return Some(composed);
            }
        }
    }
    None
}

fn compose_or_skip(registry: &DeviceRegistry, name: &str) -> Option<DeviceProfile> {
    registry.compose(name).ok()
}

/// Runtime descriptors carried into [`resolve_profile`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceDescriptors<'a> {
    /// OS-reported MIDI port name.
    pub port_name: Option<&'a str>,
    /// Raw UDI reply bytes (full SysEx packet `F0 7E ... F7`).
    pub udi_reply: Option<&'a [u8]>,
    /// USB `(vendor_id, product_id)` from the platform descriptor.
    pub vid_pid: Option<(u32, u32)>,
}

/// Resolve runtime descriptors to a [`DeviceProfile`].
///
/// Always returns a profile: when no signal matches a registered
/// entry, [`generic_profile`] is returned. A malformed UDI reply is
/// treated as no information.
pub fn resolve_profile(
    registry: &DeviceRegistry,
    descriptors: &DeviceDescriptors<'_>,
) -> DeviceProfile {
    let udi = descriptors
        .udi_reply
        .and_then(|bytes| parse_universal_device_inquiry(bytes).ok());

    if let Some(p) = match_by_vid_pid(registry, descriptors.vid_pid) {
        return p;
    }
    if let Some(p) = match_by_udi(registry, udi.as_ref()) {
        return p;
    }
    if let Some(p) = match_by_port_name(registry, descriptors.port_name) {
        return p;
    }
    generic_profile(registry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{PortRole, PortRoles};
    use crate::registry::DeviceRegistry;

    fn populated_registry() -> DeviceRegistry {
        let mut registry = DeviceRegistry::new();
        registry.register(DeviceProfile {
            name: "generic".into(),
            identity: USBIdentity {
                vendor_name: "Generic".into(),
                ..USBIdentity::default()
            },
            ..DeviceProfile::default()
        });
        registry.register(DeviceProfile {
            name: "elektron/digitakt_ii".into(),
            identity: USBIdentity {
                vendor_name: "Elektron".into(),
                model_name: "Digitakt II".into(),
                vendor_id: 0x1935,
                product_ids: vec![0x2F],
                udi_family: Some(12),
                udi_family_member: Some(26),
            },
            ports: PortRoles {
                role: vec![PortRole {
                    kind: "din".into(),
                    name_glob: "Digitakt II".into(),
                    direction: "duplex".into(),
                }],
            },
            ..DeviceProfile::default()
        });
        registry
    }

    #[test]
    fn vid_pid_exact_match_wins() {
        let registry = populated_registry();
        let p = resolve_profile(
            &registry,
            &DeviceDescriptors {
                vid_pid: Some((0x1935, 0x2F)),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(p.name, "elektron/digitakt_ii");
    }

    #[test]
    fn port_name_substring_match_falls_through_to_correct_profile() {
        let registry = populated_registry();
        let p = resolve_profile(
            &registry,
            &DeviceDescriptors {
                port_name: Some("Digitakt II MIDI Port 1"),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(p.name, "elektron/digitakt_ii");
    }

    #[test]
    fn unknown_signals_resolve_to_generic_profile() {
        let registry = populated_registry();
        let p = resolve_profile(
            &registry,
            &DeviceDescriptors {
                port_name: Some("Some Random Device"),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(p.name, "generic");
    }

    #[test]
    fn malformed_udi_reply_does_not_panic_and_falls_through() {
        let registry = populated_registry();
        let p = resolve_profile(
            &registry,
            &DeviceDescriptors {
                udi_reply: Some(&[0x00, 0x01, 0x02]),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(p.name, "generic");
    }

    #[test]
    fn udi_family_member_match_resolves_when_no_vid_pid() {
        let registry = populated_registry();
        // Construct a valid UDI reply with family=12, member=26 in
        // the LSB-first 14-bit encoding: lo=12 hi=0, lo=26 hi=0.
        let reply = [
            0xF0, 0x7E, 0x00, 0x06, 0x02, 0x00, 0x20, 0x3C, 0x0C, 0x00, 0x1A, 0x00, 0x01, 0x00,
            0x00, 0x00, 0xF7,
        ];
        let p = resolve_profile(
            &registry,
            &DeviceDescriptors {
                udi_reply: Some(&reply),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(p.name, "elektron/digitakt_ii");
    }

    #[test]
    fn empty_registry_returns_in_memory_generic_profile() {
        let registry = DeviceRegistry::new();
        let p = resolve_profile(&registry, &DeviceDescriptors::default());
        assert_eq!(p.name, "generic");
        assert_eq!(p.identity.vendor_name, "Generic");
    }

    #[test]
    fn resolve_skips_broken_profile() {
        let mut registry = populated_registry();
        registry.register(DeviceProfile {
            name: "aaa_broken".into(),
            refines: vec!["missing_parent".into()],
            ports: PortRoles {
                role: vec![PortRole {
                    kind: "midi".into(),
                    name_glob: "unrelated".into(),
                    direction: "duplex".into(),
                }],
            },
            ..DeviceProfile::default()
        });

        let profile = resolve_profile(
            &registry,
            &DeviceDescriptors {
                port_name: Some("Digitakt II MIDI Port 1"),
                ..DeviceDescriptors::default()
            },
        );
        assert_eq!(profile.name, "elektron/digitakt_ii");
    }
}
