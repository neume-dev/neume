//! Resolution of profile-owned physical channel bindings against a session.
//!
//! Audio profiles retain persistent hardware roles and typed audio bus names.
//! The session and mixer retain tracks, groups, sends, and master buffers. This
//! module resolves that control-side join and writes the rendered channels
//! into the hardware buffer.

use std::collections::{BTreeMap, HashSet};

use neume_bus::PortKind;
use neume_engine::mix_bus::MixBus;
use neume_rt::{
    AudioBusChannel, AudioChannelMapError, AudioChannelPolarity, AudioDirection,
    HardwareInputChannelMap, HardwareInputChannelRoute, PreparedAudioEndpoint,
};

use crate::routing::MixDown;
use crate::session::Session;
use crate::track::TrackKind;

/// One resolved logical-bus channel routed to one physical output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedHardwareOutputRoute {
    /// Zero-based physical channel.
    pub physical_channel: u16,
    /// Existing mixer owner that supplies the sample.
    pub source: MixBus,
    /// Mono fold-down or stereo side.
    pub bus_channel: AudioBusChannel,
    /// Physical-boundary polarity.
    pub polarity: AudioChannelPolarity,
}

/// Validated physical output map prepared outside the audio callback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedHardwareOutputMap {
    physical_channels: u16,
    routes: Vec<ResolvedHardwareOutputRoute>,
}

impl ResolvedHardwareOutputMap {
    /// Negotiated physical channel count.
    #[must_use]
    pub fn physical_channels(&self) -> u16 {
        self.physical_channels
    }

    /// Canonically ordered routes, one per mapped physical channel.
    #[must_use]
    pub fn routes(&self) -> &[ResolvedHardwareOutputRoute] {
        &self.routes
    }

    /// Write the most recently rendered mixer buses into the physical layout.
    ///
    /// `master_output` is the final stereo signal and may include the click.
    /// Channels without routes are cleared to silence.
    pub fn write_from_mixer(
        &self,
        mixer: &MixDown,
        session: &Session,
        master_output: &[f32],
        frames: u32,
        output: &mut [f32],
    ) {
        let physical_channels = usize::from(self.physical_channels());
        let frames = (frames as usize).min(output.len() / physical_channels);
        output.fill(0.0);
        let any_solo =
            session.tracks.iter().any(|track| track.solo) || session.groups.iter().any(|g| g.solo);
        for route in self.routes() {
            let source = match route.source {
                MixBus::Master => None,
                source => mixer.post_fader_source(session, source, any_solo),
            };
            for frame in 0..frames {
                let (left, right) = if route.source == MixBus::Master {
                    let base = frame * 2;
                    (
                        master_output.get(base).copied().unwrap_or(0.0),
                        master_output.get(base + 1).copied().unwrap_or(0.0),
                    )
                } else if let Some((buffer, left_gain, right_gain)) = source {
                    let base = frame * 2;
                    (
                        buffer.get(base).copied().unwrap_or(0.0) * left_gain,
                        buffer.get(base + 1).copied().unwrap_or(0.0) * right_gain,
                    )
                } else {
                    (0.0, 0.0)
                };
                let sample = match route.bus_channel {
                    AudioBusChannel::Mono => 0.5 * (left + right),
                    AudioBusChannel::Left => left,
                    AudioBusChannel::Right => right,
                };
                output[frame * physical_channels + usize::from(route.physical_channel)] =
                    route.polarity.apply(sample);
            }
        }
    }
}

/// One named input bus inside the mapped logical interleaved block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedHardwareInputBus {
    /// Name after the `input/` prefix.
    pub name: String,
    /// First zero-based channel in the mapped logical block.
    pub first_channel: u16,
    /// Logical width, either one for mono or two for stereo.
    pub channels: u16,
    /// Session audio track that consumes this bus, when assigned.
    pub target_track: Option<usize>,
}

/// Validated named input layout and its bounded hardware copy plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedHardwareInputMap {
    buses: Vec<ResolvedHardwareInputBus>,
    channel_map: HardwareInputChannelMap,
}

impl ResolvedHardwareInputMap {
    /// Named buses in canonical name order.
    #[must_use]
    pub fn buses(&self) -> &[ResolvedHardwareInputBus] {
        &self.buses
    }

    /// Find one named bus and its stable logical channel range.
    #[must_use]
    pub fn bus(&self, name: &str) -> Option<&ResolvedHardwareInputBus> {
        self.buses.iter().find(|bus| bus.name == name)
    }

    /// Find the named input assigned to one session audio track.
    #[must_use]
    pub fn bus_for_track(&self, track: usize) -> Option<&ResolvedHardwareInputBus> {
        self.buses
            .iter()
            .find(|bus| bus.target_track == Some(track))
    }

    /// Build the minimal map for one named bus.
    ///
    /// The returned logical block is mono or stereo and starts at logical
    /// channel zero. This lets the existing single-track loop recorder consume
    /// the selected named input without recording unrelated mapped inputs.
    pub fn channel_map_for_bus(
        &self,
        name: &str,
    ) -> Result<Option<HardwareInputChannelMap>, AudioChannelMapError> {
        let Some(bus) = self.bus(name) else {
            return Ok(None);
        };
        let routes = self
            .channel_map
            .routes()
            .iter()
            .filter(|route| {
                (bus.first_channel..bus.first_channel + bus.channels)
                    .contains(&route.logical_channel)
            })
            .map(|route| HardwareInputChannelRoute {
                hardware_channel: route.hardware_channel,
                logical_channel: route.logical_channel - bus.first_channel,
                polarity: route.polarity,
            })
            .collect();
        HardwareInputChannelMap::new(self.channel_map.hardware_channels(), bus.channels, routes)
            .map(Some)
    }

    /// Bounded physical-to-logical copy plan.
    #[must_use]
    pub fn channel_map(&self) -> &HardwareInputChannelMap {
        &self.channel_map
    }

    /// Consume this resolution and return the runtime-owned copy plan.
    #[must_use]
    pub fn into_channel_map(self) -> HardwareInputChannelMap {
        self.channel_map
    }
}

/// Failure to resolve an explicit profile map against live owners.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HardwareRoutingError {
    /// The resolver was called for the wrong endpoint direction.
    #[error("expected an {expected:?} endpoint, got {actual:?}")]
    WrongDirection {
        /// Required direction.
        expected: AudioDirection,
        /// Actual direction.
        actual: AudioDirection,
    },
    /// The profile bus is not a supported live output owner.
    #[error("unknown physical output bus `{bus}`")]
    UnknownOutputBus {
        /// Authored typed bus name.
        bus: String,
    },
    /// The profile bus names no input role.
    #[error("input bus `{bus}` must use the form `input/NAME`")]
    InvalidInputBus {
        /// Authored typed bus name.
        bus: String,
    },
    /// A named session owner is missing or has the wrong kind.
    #[error("physical output bus `{bus}` does not resolve to a compatible session owner")]
    MissingOutputOwner {
        /// Authored typed bus name.
        bus: String,
    },
    /// A session input assignment names no profile input bus.
    #[error("audio capture route names unmapped input bus `{bus}`")]
    MissingInputBus {
        /// Missing profile bus name.
        bus: String,
    },
    /// A session input assignment names no audio track.
    #[error("audio capture route for `{bus}` names missing or non-audio track `{track}`")]
    MissingAudioTrack {
        /// Profile input bus.
        bus: String,
        /// Invalid target track.
        track: String,
    },
    /// More than one assignment claims a bus or audio track.
    #[error("audio capture route identity `{identity}` is assigned more than once")]
    DuplicateAudioCaptureRoute {
        /// Repeated bus or track identity.
        identity: String,
    },
    /// A physical output is assigned more than once.
    #[error("physical output channel {channel} is mapped more than once")]
    DuplicatePhysicalOutput {
        /// Repeated physical channel.
        channel: u16,
    },
    /// A binding is outside the negotiated physical layout.
    #[error("physical channel {channel} is outside 0..{channels}")]
    PhysicalChannelOutOfRange {
        /// Invalid channel.
        channel: u16,
        /// Negotiated channel count.
        channels: u16,
    },
    /// A named bus is neither exactly mono nor exactly stereo.
    #[error("audio bus `{bus}` must map exactly one mono channel or one left/right pair")]
    InvalidBusLayout {
        /// Invalid bus.
        bus: String,
    },
    /// The lower-level bounded input map is invalid.
    #[error(transparent)]
    ChannelMap(#[from] AudioChannelMapError),
}

/// Whether an endpoint activates its explicit physical map.
#[must_use]
pub fn has_explicit_channel_map(endpoint: &PreparedAudioEndpoint) -> bool {
    endpoint.roles.iter().any(|role| role.binding.is_some())
}

/// Resolve output bindings against stable session identities.
///
/// `Ok(None)` preserves the ordinary stereo default. Once any binding exists,
/// only mapped physical channels sound and all other channels are silent.
pub fn resolve_hardware_output_map(
    session: &Session,
    endpoint: &PreparedAudioEndpoint,
) -> Result<Option<ResolvedHardwareOutputMap>, HardwareRoutingError> {
    if endpoint.direction != AudioDirection::Output {
        return Err(HardwareRoutingError::WrongDirection {
            expected: AudioDirection::Output,
            actual: endpoint.direction,
        });
    }
    if !has_explicit_channel_map(endpoint) {
        return Ok(None);
    }
    let mut physical_seen = HashSet::new();
    let mut layouts: BTreeMap<String, Vec<AudioBusChannel>> = BTreeMap::new();
    let mut routes = Vec::new();
    for role in &endpoint.roles {
        let Some(binding) = &role.binding else {
            continue;
        };
        if role.channel >= endpoint.channels {
            return Err(HardwareRoutingError::PhysicalChannelOutOfRange {
                channel: role.channel,
                channels: endpoint.channels,
            });
        }
        if !physical_seen.insert(role.channel) {
            return Err(HardwareRoutingError::DuplicatePhysicalOutput {
                channel: role.channel,
            });
        }
        let wiring = binding.wiring();
        wiring
            .type_check()
            .map_err(|_| HardwareRoutingError::UnknownOutputBus {
                bus: binding.bus.clone(),
            })?;
        let Some((bus, PortKind::Audio)) = wiring.terminal_sink() else {
            return Err(HardwareRoutingError::UnknownOutputBus {
                bus: binding.bus.clone(),
            });
        };
        let source = resolve_output_source(session, bus)?;
        layouts
            .entry(bus.to_owned())
            .or_default()
            .push(binding.bus_channel);
        routes.push(ResolvedHardwareOutputRoute {
            physical_channel: role.channel,
            source,
            bus_channel: binding.bus_channel,
            polarity: binding.polarity,
        });
    }
    validate_layouts(layouts)?;
    routes.sort_by_key(|route| route.physical_channel);
    Ok(Some(ResolvedHardwareOutputMap {
        physical_channels: endpoint.channels,
        routes,
    }))
}

/// Resolve named input bindings into one canonical logical interleaved block.
///
/// Each `input/NAME` bus becomes one mono channel or one left/right pair.
/// Buses are ordered by name and stereo sides are ordered left then right,
/// independently of physical channel order or TOML declaration order.
pub fn resolve_hardware_input_map(
    session: &Session,
    endpoint: &PreparedAudioEndpoint,
) -> Result<Option<ResolvedHardwareInputMap>, HardwareRoutingError> {
    if endpoint.direction != AudioDirection::Input {
        return Err(HardwareRoutingError::WrongDirection {
            expected: AudioDirection::Input,
            actual: endpoint.direction,
        });
    }
    if !has_explicit_channel_map(endpoint) {
        return Ok(None);
    }
    let mut bindings: BTreeMap<String, Vec<(u16, AudioBusChannel, AudioChannelPolarity)>> =
        BTreeMap::new();
    for role in &endpoint.roles {
        let Some(binding) = &role.binding else {
            continue;
        };
        if role.channel >= endpoint.channels {
            return Err(HardwareRoutingError::PhysicalChannelOutOfRange {
                channel: role.channel,
                channels: endpoint.channels,
            });
        }
        let wiring = binding.wiring();
        let Some((bus, PortKind::Audio)) = wiring.terminal_sink() else {
            return Err(HardwareRoutingError::InvalidInputBus {
                bus: binding.bus.clone(),
            });
        };
        let Some(name) = bus.strip_prefix("input/").filter(|name| !name.is_empty()) else {
            return Err(HardwareRoutingError::InvalidInputBus {
                bus: bus.to_owned(),
            });
        };
        bindings.entry(name.to_owned()).or_default().push((
            role.channel,
            binding.bus_channel,
            binding.polarity,
        ));
    }

    let layouts = bindings
        .iter()
        .map(|(name, channels)| (name.clone(), channels.iter().map(|entry| entry.1).collect()))
        .collect();
    validate_layouts(layouts)?;

    let bound_names = bindings.keys().cloned().collect::<HashSet<_>>();
    let mut target_by_bus = BTreeMap::new();
    let mut targeted_tracks = HashSet::new();
    for assignment in &session.audio_capture_routes {
        if !bound_names.contains(&assignment.input_bus) {
            return Err(HardwareRoutingError::MissingInputBus {
                bus: assignment.input_bus.clone(),
            });
        }
        let Some(track) = session
            .tracks
            .iter()
            .position(|track| track.name == assignment.track && track.kind == TrackKind::Audio)
        else {
            return Err(HardwareRoutingError::MissingAudioTrack {
                bus: assignment.input_bus.clone(),
                track: assignment.track.clone(),
            });
        };
        if target_by_bus
            .insert(assignment.input_bus.clone(), track)
            .is_some()
        {
            return Err(HardwareRoutingError::DuplicateAudioCaptureRoute {
                identity: assignment.input_bus.clone(),
            });
        }
        if !targeted_tracks.insert(track) {
            return Err(HardwareRoutingError::DuplicateAudioCaptureRoute {
                identity: assignment.track.clone(),
            });
        }
    }

    let mut buses = Vec::with_capacity(bindings.len());
    let mut routes = Vec::new();
    let mut next_logical = 0u16;
    for (name, mut channels) in bindings {
        channels.sort_by_key(|entry| entry.1);
        let width = if channels[0].1 == AudioBusChannel::Mono {
            1
        } else {
            2
        };
        buses.push(ResolvedHardwareInputBus {
            target_track: target_by_bus.get(&name).copied(),
            name,
            first_channel: next_logical,
            channels: width,
        });
        for (physical, bus_channel, polarity) in channels {
            let within_bus = match bus_channel {
                AudioBusChannel::Mono | AudioBusChannel::Left => 0,
                AudioBusChannel::Right => 1,
            };
            routes.push(HardwareInputChannelRoute {
                hardware_channel: physical,
                logical_channel: next_logical + within_bus,
                polarity,
            });
        }
        next_logical += width;
    }
    let channel_map = HardwareInputChannelMap::new(endpoint.channels, next_logical, routes)?;
    Ok(Some(ResolvedHardwareInputMap { buses, channel_map }))
}

fn resolve_output_source(session: &Session, bus: &str) -> Result<MixBus, HardwareRoutingError> {
    if bus == "master" {
        return Ok(MixBus::Master);
    }
    if let Some(name) = bus.strip_prefix("track/") {
        return session
            .tracks
            .iter()
            .position(|track| {
                track.name == name && matches!(track.kind, TrackKind::Midi | TrackKind::Audio)
            })
            .map(MixBus::Track)
            .ok_or_else(|| HardwareRoutingError::MissingOutputOwner {
                bus: bus.to_owned(),
            });
    }
    if let Some(name) = bus.strip_prefix("group/") {
        return session
            .groups
            .iter()
            .position(|group| group.name == name && group.submix)
            .map(MixBus::Group)
            .ok_or_else(|| HardwareRoutingError::MissingOutputOwner {
                bus: bus.to_owned(),
            });
    }
    if let Some(name) = bus.strip_prefix("send/") {
        return session
            .tracks
            .iter()
            .position(|track| track.name == name && track.kind == TrackKind::Send)
            .map(MixBus::Send)
            .ok_or_else(|| HardwareRoutingError::MissingOutputOwner {
                bus: bus.to_owned(),
            });
    }
    Err(HardwareRoutingError::UnknownOutputBus {
        bus: bus.to_owned(),
    })
}

fn validate_layouts(
    layouts: BTreeMap<String, Vec<AudioBusChannel>>,
) -> Result<(), HardwareRoutingError> {
    for (bus, mut channels) in layouts {
        channels.sort_unstable();
        if channels != [AudioBusChannel::Mono]
            && channels != [AudioBusChannel::Left, AudioBusChannel::Right]
        {
            return Err(HardwareRoutingError::InvalidBusLayout { bus });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use neume_rt::{AudioChannelBinding, AudioChannelRole, AudioDeviceIdentity, AudioSampleFormat};

    use super::*;
    use crate::session::Group;
    use crate::{Session, Track};

    fn endpoint(direction: AudioDirection, roles: Vec<AudioChannelRole>) -> PreparedAudioEndpoint {
        PreparedAudioEndpoint {
            direction,
            device: AudioDeviceIdentity {
                backend: "virtual".to_owned(),
                backend_device_id: "eight-by-eight".to_owned(),
            },
            sample_rate_hz: 48_000,
            buffer_frames: Some(64),
            sample_format: AudioSampleFormat::F32,
            channels: 8,
            roles,
        }
    }

    fn role(
        physical: u16,
        name: &str,
        bus: &str,
        bus_channel: AudioBusChannel,
        polarity: AudioChannelPolarity,
    ) -> AudioChannelRole {
        AudioChannelRole {
            channel: physical,
            role: name.to_owned(),
            binding: Some(AudioChannelBinding {
                bus: bus.to_owned(),
                bus_channel,
                polarity,
            }),
        }
    }

    #[test]
    fn output_resolves_every_existing_mixer_owner_without_a_second_graph() {
        let mut session = Session::new("mapped");
        session.add_track(Track::midi("kick", 0));
        session.add_track(Track::send_return("verb"));
        session
            .groups
            .push(Group::submix("band", vec!["kick".to_owned()]));
        let endpoint = endpoint(
            AudioDirection::Output,
            vec![
                role(
                    0,
                    "kick_mono",
                    "track/kick",
                    AudioBusChannel::Mono,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    1,
                    "band_left",
                    "group/band",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    2,
                    "band_right",
                    "group/band",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    3,
                    "verb_left",
                    "send/verb",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    4,
                    "verb_right",
                    "send/verb",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    5,
                    "master_left",
                    "master",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    6,
                    "master_right",
                    "master",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
            ],
        );
        let map = resolve_hardware_output_map(&session, &endpoint)
            .unwrap()
            .unwrap();
        assert_eq!(map.physical_channels(), 8);
        assert_eq!(map.routes().len(), 7);
        assert!(matches!(map.routes()[0].source, MixBus::Track(0)));
        assert!(matches!(map.routes()[1].source, MixBus::Group(0)));
        assert!(matches!(map.routes()[3].source, MixBus::Send(1)));
        assert!(matches!(map.routes()[5].source, MixBus::Master));
    }

    #[test]
    fn input_order_is_named_then_left_right_not_physical_order() {
        let endpoint = endpoint(
            AudioDirection::Input,
            vec![
                role(
                    7,
                    "vocal_right",
                    "input/vocal",
                    AudioBusChannel::Right,
                    AudioChannelPolarity::Normal,
                ),
                role(
                    2,
                    "vocal_left",
                    "input/vocal",
                    AudioBusChannel::Left,
                    AudioChannelPolarity::Inverted,
                ),
                role(
                    5,
                    "guitar",
                    "input/guitar",
                    AudioBusChannel::Mono,
                    AudioChannelPolarity::Normal,
                ),
            ],
        );
        let mut session = Session::new("inputs");
        let track = session.add_track(Track::audio("vocal_take", 0));
        session
            .audio_capture_routes
            .push(crate::AudioCaptureRoute::new("vocal", "vocal_take"));
        let map = resolve_hardware_input_map(&session, &endpoint)
            .unwrap()
            .unwrap();
        assert_eq!(map.buses()[0].name, "guitar");
        assert_eq!(map.buses()[0].first_channel, 0);
        assert_eq!(map.buses()[1].name, "vocal");
        assert_eq!(map.buses()[1].first_channel, 1);
        assert_eq!(map.bus_for_track(track).unwrap().name, "vocal");
        let mut logical = [0.0; 3];
        map.channel_map()
            .map_block(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], &mut logical);
        assert!(
            logical
                .iter()
                .zip([5.0, -2.0, 7.0])
                .all(|(actual, expected)| (*actual - expected).abs() < f32::EPSILON)
        );
        let vocal = map.channel_map_for_bus("vocal").unwrap().unwrap();
        let mut vocal_logical = [0.0; 2];
        vocal.map_block(
            &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            &mut vocal_logical,
        );
        assert!(
            vocal_logical
                .iter()
                .zip([-2.0, 7.0])
                .all(|(actual, expected)| (*actual - expected).abs() < f32::EPSILON)
        );
    }

    #[test]
    fn no_binding_preserves_the_stereo_default() {
        let endpoint = endpoint(
            AudioDirection::Output,
            vec![AudioChannelRole {
                channel: 0,
                role: "left".to_owned(),
                binding: None,
            }],
        );
        assert!(!has_explicit_channel_map(&endpoint));
        assert!(
            resolve_hardware_output_map(&Session::new("default"), &endpoint)
                .unwrap()
                .is_none()
        );
    }
}
