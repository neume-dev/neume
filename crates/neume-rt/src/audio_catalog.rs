//! Factual, control-side discovery of CPAL audio devices and configurations.
//!
//! Discovery is deliberately separate from stream construction. Calling
//! [`enumerate_audio_devices`] may ask operating-system services for device
//! metadata and must therefore never happen on an audio callback.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};

/// Schema revision for [`AudioDeviceCatalog`].
pub const AUDIO_DEVICE_CATALOG_SCHEMA_VERSION: u32 = 1;

/// Audio flow direction exposed by a device or configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioDirection {
    /// Captures samples from hardware or a virtual source.
    Input,
    /// Sends samples to hardware or a virtual destination.
    Output,
    /// Supports both input and output.
    Duplex,
    /// The backend enumerated the device but did not report a direction.
    Unknown,
}

/// How strongly a catalog identifier can be reused after this enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioIdentityStability {
    /// CPAL returned its backend device ID, which CPAL documents as persistent
    /// where the backend supports that guarantee.
    BackendReportedPersistent,
    /// CPAL returned no device ID. The catalog ID only distinguishes rows in
    /// this enumeration and must not be persisted as a device selection.
    EnumerationScoped,
}

/// Whether the backend currently exposes a device as usable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioAvailability {
    /// The device was returned by the backend in this enumeration snapshot.
    Available,
    /// A previously known device is not present in the current snapshot.
    /// Current CPAL enumeration does not synthesize such descriptors.
    Unavailable,
}

/// Whether a device is the backend's current default for one direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioDefaultStatus {
    /// The backend identified this device as its default.
    Default,
    /// The backend identified another device or has no default device.
    NotDefault,
    /// The backend exposed a default device but could not provide a comparable
    /// identity. Neume does not guess from its display name.
    Unknown,
}

/// Supported callback-buffer frame range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AudioBufferRange {
    /// Inclusive backend-reported minimum and maximum frame counts.
    Range {
        /// Minimum frames per callback buffer.
        min_frames: u32,
        /// Maximum frames per callback buffer.
        max_frames: u32,
    },
    /// The backend does not publish a range before stream creation.
    Unknown,
}

/// One supported stream-configuration range.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AudioSupportedConfig {
    /// Input or output configuration.
    pub direction: AudioDirection,
    /// Interleaved channel count.
    pub channels: u16,
    /// CPAL sample-format name, such as `f32`, `i16`, or `i24`.
    pub sample_format: String,
    /// Inclusive minimum sample rate in Hz.
    pub min_sample_rate_hz: u32,
    /// Inclusive maximum sample rate in Hz.
    pub max_sample_rate_hz: u32,
    /// Supported callback-buffer range.
    pub buffer_range: AudioBufferRange,
}

/// One currently enumerated CPAL audio device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceDescriptor {
    /// Duplicate-safe catalog identifier. Its persistence contract is stated
    /// by [`identity_stability`](Self::identity_stability).
    pub catalog_id: String,
    /// Exact CPAL backend device ID when the backend supplied one.
    pub backend_device_id: Option<String>,
    /// Persistence qualification for `catalog_id`.
    pub identity_stability: AudioIdentityStability,
    /// CPAL host/backend name, such as `coreaudio`, `alsa`, or `wasapi`.
    pub backend: String,
    /// Direction derived from factual supported configurations, falling back
    /// to structured backend metadata only when no configurations were read.
    pub direction: AudioDirection,
    /// Human-readable name. This is a convenience label, not an identity.
    pub display_name: String,
    /// Current backend availability.
    pub availability: AudioAvailability,
    /// Default input status.
    pub default_input: AudioDefaultStatus,
    /// Default output status.
    pub default_output: AudioDefaultStatus,
    /// Sorted, duplicate-free supported configuration ranges.
    pub configurations: Vec<AudioSupportedConfig>,
}

/// A recoverable discovery problem retained alongside a partial catalog.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AudioCatalogIssue {
    /// Backend on which the problem occurred.
    pub backend: String,
    /// Device ID when it was available.
    pub backend_device_id: Option<String>,
    /// Discovery operation, such as `enumerate_devices` or `input_configs`.
    pub operation: String,
    /// Backend diagnostic.
    pub message: String,
}

/// Deterministically ordered snapshot of currently available audio hardware.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceCatalog {
    /// Catalog schema revision.
    pub schema_version: u32,
    /// Devices sorted by backend, name, direction, capabilities, and identity.
    pub devices: Vec<AudioDeviceDescriptor>,
    /// Recoverable discovery problems sorted independently of enumeration
    /// order.
    pub issues: Vec<AudioCatalogIssue>,
}

impl AudioDeviceCatalog {
    fn normalized(
        mut devices: Vec<AudioDeviceDescriptor>,
        mut issues: Vec<AudioCatalogIssue>,
    ) -> Self {
        for device in &mut devices {
            device.configurations.sort();
            device.configurations.dedup();
        }
        devices.sort_by(compare_devices);
        assign_duplicate_safe_catalog_ids(&mut devices);
        issues.sort();
        issues.dedup();
        Self {
            schema_version: AUDIO_DEVICE_CATALOG_SCHEMA_VERSION,
            devices,
            issues,
        }
    }
}

/// Enumerate every currently available CPAL host and normalize its devices.
///
/// Host and device failures are returned as [`AudioCatalogIssue`] values so a
/// caller can still inspect working backends. This function performs operating
/// system I/O and must be called from a control thread.
#[must_use]
pub fn enumerate_audio_devices() -> AudioDeviceCatalog {
    let mut devices = Vec::new();
    let mut issues = Vec::new();
    let mut hosts = cpal::available_hosts();
    hosts.sort_by_key(ToString::to_string);

    for host_id in hosts {
        let backend = host_id.to_string();
        let host = match cpal::host_from_id(host_id) {
            Ok(host) => host,
            Err(error) => {
                issues.push(issue(&backend, None, "open_host", error));
                continue;
            }
        };
        let default_input = default_probe(host.default_input_device(), &backend, &mut issues);
        let default_output = default_probe(host.default_output_device(), &backend, &mut issues);
        let host_devices = match host.devices() {
            Ok(host_devices) => host_devices,
            Err(error) => {
                issues.push(issue(&backend, None, "enumerate_devices", error));
                continue;
            }
        };

        for device in host_devices {
            devices.push(describe_device(
                &backend,
                &device,
                &default_input,
                &default_output,
                &mut issues,
            ));
        }
    }

    AudioDeviceCatalog::normalized(devices, issues)
}

/// Case-insensitive display-name substring matching for interactive device
/// selection. Display names are explicitly not stable identities.
#[must_use]
pub fn display_name_matches(display_name: &str, query: &str) -> bool {
    display_name
        .to_ascii_lowercase()
        .contains(&query.to_ascii_lowercase())
}

#[derive(Clone, Debug)]
enum DefaultProbe {
    None,
    Identified(String),
    Unknown,
}

fn default_probe(
    device: Option<cpal::Device>,
    backend: &str,
    issues: &mut Vec<AudioCatalogIssue>,
) -> DefaultProbe {
    let Some(device) = device else {
        return DefaultProbe::None;
    };
    match device.id() {
        Ok(id) => DefaultProbe::Identified(id.to_string()),
        Err(error) => {
            issues.push(issue(backend, None, "default_device_identity", error));
            DefaultProbe::Unknown
        }
    }
}

fn describe_device(
    backend: &str,
    device: &cpal::Device,
    default_input: &DefaultProbe,
    default_output: &DefaultProbe,
    issues: &mut Vec<AudioCatalogIssue>,
) -> AudioDeviceDescriptor {
    let backend_device_id = match device.id() {
        Ok(id) => Some(id.to_string()),
        Err(error) => {
            issues.push(issue(backend, None, "device_identity", error));
            None
        }
    };
    let description = match device.description() {
        Ok(description) => Some(description),
        Err(error) => {
            issues.push(issue(
                backend,
                backend_device_id.clone(),
                "device_description",
                error,
            ));
            None
        }
    };
    let display_name = description.as_ref().map_or_else(
        || "<unavailable>".to_owned(),
        |value| value.name().to_owned(),
    );

    let mut configurations = Vec::new();
    match device.supported_input_configs() {
        Ok(configs) => {
            configurations
                .extend(configs.map(|config| supported_config(AudioDirection::Input, config)));
        }
        Err(error) => issues.push(issue(
            backend,
            backend_device_id.clone(),
            "input_configs",
            error,
        )),
    }
    match device.supported_output_configs() {
        Ok(configs) => {
            configurations
                .extend(configs.map(|config| supported_config(AudioDirection::Output, config)));
        }
        Err(error) => issues.push(issue(
            backend,
            backend_device_id.clone(),
            "output_configs",
            error,
        )),
    }
    configurations.sort();
    configurations.dedup();

    let direction = direction_from_configs(&configurations).unwrap_or_else(|| {
        description
            .as_ref()
            .map_or(AudioDirection::Unknown, |value| {
                description_direction(value.direction())
            })
    });
    let identity_stability = if backend_device_id.is_some() {
        AudioIdentityStability::BackendReportedPersistent
    } else {
        AudioIdentityStability::EnumerationScoped
    };
    let default_input = default_status(default_input, backend_device_id.as_deref());
    let default_output = default_status(default_output, backend_device_id.as_deref());

    AudioDeviceDescriptor {
        catalog_id: String::new(),
        backend_device_id,
        identity_stability,
        backend: backend.to_owned(),
        direction,
        display_name,
        availability: AudioAvailability::Available,
        default_input,
        default_output,
        configurations,
    }
}

fn supported_config(
    direction: AudioDirection,
    config: cpal::SupportedStreamConfigRange,
) -> AudioSupportedConfig {
    AudioSupportedConfig {
        direction,
        channels: config.channels(),
        sample_format: config.sample_format().to_string(),
        min_sample_rate_hz: config.min_sample_rate(),
        max_sample_rate_hz: config.max_sample_rate(),
        buffer_range: match *config.buffer_size() {
            cpal::SupportedBufferSize::Range { min, max } => AudioBufferRange::Range {
                min_frames: min,
                max_frames: max,
            },
            cpal::SupportedBufferSize::Unknown => AudioBufferRange::Unknown,
        },
    }
}

fn direction_from_configs(configurations: &[AudioSupportedConfig]) -> Option<AudioDirection> {
    let input = configurations
        .iter()
        .any(|config| config.direction == AudioDirection::Input);
    let output = configurations
        .iter()
        .any(|config| config.direction == AudioDirection::Output);
    match (input, output) {
        (true, true) => Some(AudioDirection::Duplex),
        (true, false) => Some(AudioDirection::Input),
        (false, true) => Some(AudioDirection::Output),
        (false, false) => None,
    }
}

fn description_direction(direction: cpal::DeviceDirection) -> AudioDirection {
    match direction {
        cpal::DeviceDirection::Input => AudioDirection::Input,
        cpal::DeviceDirection::Output => AudioDirection::Output,
        cpal::DeviceDirection::Duplex => AudioDirection::Duplex,
        _ => AudioDirection::Unknown,
    }
}

fn default_status(probe: &DefaultProbe, device_id: Option<&str>) -> AudioDefaultStatus {
    match probe {
        DefaultProbe::None => AudioDefaultStatus::NotDefault,
        DefaultProbe::Identified(default_id) => {
            device_id.map_or(AudioDefaultStatus::Unknown, |id| {
                if id == default_id {
                    AudioDefaultStatus::Default
                } else {
                    AudioDefaultStatus::NotDefault
                }
            })
        }
        DefaultProbe::Unknown => AudioDefaultStatus::Unknown,
    }
}

fn compare_devices(left: &AudioDeviceDescriptor, right: &AudioDeviceDescriptor) -> Ordering {
    let left_folded_name = left.display_name.to_ascii_lowercase();
    let right_folded_name = right.display_name.to_ascii_lowercase();
    left.backend
        .cmp(&right.backend)
        .then_with(|| left_folded_name.cmp(&right_folded_name))
        .then_with(|| left.display_name.cmp(&right.display_name))
        .then_with(|| left.backend_device_id.cmp(&right.backend_device_id))
        .then_with(|| left.identity_stability.cmp(&right.identity_stability))
        .then_with(|| left.direction.cmp(&right.direction))
        .then_with(|| left.availability.cmp(&right.availability))
        .then_with(|| left.default_input.cmp(&right.default_input))
        .then_with(|| left.default_output.cmp(&right.default_output))
        .then_with(|| left.configurations.cmp(&right.configurations))
}

fn assign_duplicate_safe_catalog_ids(devices: &mut [AudioDeviceDescriptor]) {
    let mut occurrences = BTreeMap::<String, usize>::new();
    for device in devices {
        let base = device.backend_device_id.clone().unwrap_or_else(|| {
            format!(
                "{}:enumerated:{}",
                device.backend,
                identifier_fragment(&device.display_name)
            )
        });
        let occurrence = occurrences.entry(base.clone()).or_default();
        *occurrence += 1;
        device.catalog_id = if *occurrence == 1 {
            base
        } else {
            format!("{base}#{}", *occurrence)
        };
    }
}

fn identifier_fragment(name: &str) -> String {
    let fragment: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let fragment = fragment.trim_matches('_');
    if fragment.is_empty() {
        "unnamed".to_owned()
    } else {
        fragment.to_owned()
    }
}

fn issue(
    backend: &str,
    backend_device_id: Option<String>,
    operation: &str,
    error: impl std::fmt::Display,
) -> AudioCatalogIssue {
    AudioCatalogIssue {
        backend: backend.to_owned(),
        backend_device_id,
        operation: operation.to_owned(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(
        direction: AudioDirection,
        channels: u16,
        sample_format: &str,
    ) -> AudioSupportedConfig {
        AudioSupportedConfig {
            direction,
            channels,
            sample_format: sample_format.to_owned(),
            min_sample_rate_hz: 44_100,
            max_sample_rate_hz: 96_000,
            buffer_range: AudioBufferRange::Range {
                min_frames: 64,
                max_frames: 1024,
            },
        }
    }

    fn synthetic_device(
        backend: &str,
        backend_device_id: Option<&str>,
        name: &str,
        configurations: Vec<AudioSupportedConfig>,
    ) -> AudioDeviceDescriptor {
        let direction = direction_from_configs(&configurations).unwrap_or(AudioDirection::Unknown);
        AudioDeviceDescriptor {
            catalog_id: String::new(),
            backend_device_id: backend_device_id.map(str::to_owned),
            identity_stability: if backend_device_id.is_some() {
                AudioIdentityStability::BackendReportedPersistent
            } else {
                AudioIdentityStability::EnumerationScoped
            },
            backend: backend.to_owned(),
            direction,
            display_name: name.to_owned(),
            availability: AudioAvailability::Available,
            default_input: AudioDefaultStatus::NotDefault,
            default_output: AudioDefaultStatus::NotDefault,
            configurations,
        }
    }

    #[test]
    fn normalization_is_deterministic_and_deduplicates_configurations() {
        let duplicate = config(AudioDirection::Output, 2, "f32");
        let first = synthetic_device(
            "zeta",
            Some("zeta:2"),
            "Speakers",
            vec![duplicate.clone(), duplicate],
        );
        let second = synthetic_device(
            "alpha",
            Some("alpha:1"),
            "Interface",
            vec![config(AudioDirection::Input, 1, "i16")],
        );

        let forward = AudioDeviceCatalog::normalized(vec![first.clone(), second.clone()], vec![]);
        let reverse = AudioDeviceCatalog::normalized(vec![second, first], vec![]);

        assert_eq!(forward, reverse);
        assert_eq!(forward.devices[0].backend, "alpha");
        assert_eq!(forward.devices[1].configurations.len(), 1);
    }

    #[test]
    fn backend_identity_breaks_otherwise_equal_enumeration_ties() {
        let configuration = vec![config(AudioDirection::Output, 2, "f32")];
        let later = synthetic_device(
            "coreaudio",
            Some("coreaudio:z-device"),
            "USB Audio",
            configuration.clone(),
        );
        let earlier = synthetic_device(
            "coreaudio",
            Some("coreaudio:a-device"),
            "USB Audio",
            configuration,
        );

        let forward =
            AudioDeviceCatalog::normalized(vec![later.clone(), earlier.clone()], Vec::new());
        let reverse = AudioDeviceCatalog::normalized(vec![earlier, later], Vec::new());

        assert_eq!(forward, reverse);
        assert_eq!(forward.devices[0].catalog_id, "coreaudio:a-device");
        assert_eq!(forward.devices[1].catalog_id, "coreaudio:z-device");
    }

    #[test]
    fn duplicate_display_names_remain_distinguishable_without_inventing_stability() {
        let left = synthetic_device(
            "coreaudio",
            None,
            "USB Audio",
            vec![config(AudioDirection::Input, 2, "f32")],
        );
        let right = synthetic_device(
            "coreaudio",
            None,
            "USB Audio",
            vec![config(AudioDirection::Output, 2, "f32")],
        );

        let catalog = AudioDeviceCatalog::normalized(vec![right, left], vec![]);
        assert_eq!(catalog.devices.len(), 2);
        assert_ne!(catalog.devices[0].catalog_id, catalog.devices[1].catalog_id);
        assert!(catalog.devices.iter().all(|device| {
            device.identity_stability == AudioIdentityStability::EnumerationScoped
                && device.backend_device_id.is_none()
        }));
    }

    #[test]
    fn backend_ids_survive_as_qualified_catalog_identity() {
        let device = synthetic_device(
            "wasapi",
            Some("wasapi:endpoint-123"),
            "Monitor",
            vec![config(AudioDirection::Output, 2, "f32")],
        );
        let catalog = AudioDeviceCatalog::normalized(vec![device], vec![]);
        assert_eq!(catalog.devices[0].catalog_id, "wasapi:endpoint-123");
        assert_eq!(
            catalog.devices[0].identity_stability,
            AudioIdentityStability::BackendReportedPersistent
        );
    }

    #[test]
    fn catalog_json_preserves_ranges_and_identity_qualification() {
        let device = synthetic_device(
            "alsa",
            Some("alsa:hw:1"),
            "Interface",
            vec![config(AudioDirection::Duplex, 8, "i24")],
        );
        let catalog = AudioDeviceCatalog::normalized(vec![device], vec![]);
        let encoded = serde_json::to_string(&catalog).unwrap();
        let decoded: AudioDeviceCatalog = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, catalog);
    }

    #[test]
    fn current_host_enumeration_is_well_formed_without_requiring_hardware() {
        let catalog = enumerate_audio_devices();
        assert_eq!(catalog.schema_version, AUDIO_DEVICE_CATALOG_SCHEMA_VERSION);
        let mut ids = catalog
            .devices
            .iter()
            .map(|device| device.catalog_id.as_str())
            .collect::<Vec<_>>();
        let before = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), before);
        assert!(catalog.devices.iter().all(|device| {
            device
                .configurations
                .windows(2)
                .all(|pair| pair[0] < pair[1])
        }));
    }

    #[test]
    fn display_name_matching_is_only_case_insensitive_convenience() {
        assert!(display_name_matches("Studio USB Audio", "usb audio"));
        assert!(!display_name_matches("Studio USB Audio", "wasapi:endpoint"));
    }
}
