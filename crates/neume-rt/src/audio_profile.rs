//! Strict audio profiles and deterministic, side-effect-free negotiation.
//!
//! Profiles express persistent intent. Discovery supplies a factual snapshot,
//! and [`resolve_and_negotiate`] turns the two into a typed open plan. The
//! function never opens a host or device, and every departure from authored
//! intent requires a field-specific fallback policy recorded in the report.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use neume_bus::{PortKind, TypedBus};
use serde::{Deserialize, Serialize};

use crate::audio_channel_map::{AudioBusChannel, AudioChannelPolarity};

use crate::audio_catalog::{
    AudioAvailability, AudioBufferRange, AudioDefaultStatus, AudioDeviceCatalog,
    AudioDeviceDescriptor, AudioDirection, AudioIdentityStability, AudioSupportedConfig,
};

/// Current strict audio-profile schema.
pub const AUDIO_PROFILE_SCHEMA_VERSION: u32 = 3;

/// A backend-qualified persistent device identity.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioDeviceIdentity {
    /// CPAL host/backend name.
    pub backend: String,
    /// Persistent device ID reported by that backend.
    pub backend_device_id: String,
}

/// Sample formats Neume can currently open without an adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSampleFormat {
    /// 32-bit floating point.
    F32,
    /// Signed 16-bit integer.
    I16,
    /// Unsigned 16-bit integer.
    U16,
}

impl AudioSampleFormat {
    fn catalog_name(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::I16 => "i16",
            Self::U16 => "u16",
        }
    }

    fn parse_catalog(value: &str) -> Option<Self> {
        match value {
            "f32" => Some(Self::F32),
            "i16" => Some(Self::I16),
            "u16" => Some(Self::U16),
            _ => None,
        }
    }
}

/// Semantic use of one zero-based hardware channel.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioChannelRole {
    /// Zero-based interleaved channel index.
    pub channel: u16,
    /// Tradition-neutral semantic role, such as `front_left` or `cue`.
    pub role: String,
    /// Optional explicit binding between this physical role and a named
    /// logical audio bus. When any channel in one direction has a binding,
    /// the explicit map replaces the default stereo policy for that direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<AudioChannelBinding>,
}

/// Binding from one named logical audio bus channel to one physical role.
///
/// The persisted profile keeps the stable bus name and channel coordinate.
/// [`Self::wiring`] projects it into the existing [`TypedBus`] algebra with an
/// [`PortKind::Audio`] sink, so type validation and endpoint identity use the
/// same abstraction as source bus routing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioChannelBinding {
    /// Stable logical bus name. Live sessions use `track/NAME`, `group/NAME`,
    /// `send/NAME`, and `master`; input roles use `input/NAME`.
    pub bus: String,
    /// Mono fold-down or one side of a stereo bus.
    pub bus_channel: AudioBusChannel,
    /// Physical-boundary polarity.
    #[serde(default)]
    pub polarity: AudioChannelPolarity,
}

impl AudioChannelBinding {
    /// Project this profile binding into the shared typed wiring algebra.
    #[must_use]
    pub fn wiring(&self) -> TypedBus {
        TypedBus::Sink {
            name: self.bus.clone(),
            kind: PortKind::Audio,
        }
    }
}

/// Required roles supplied by source intent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioChannelRoleRequest {
    /// Roles the output request must assign.
    #[serde(default)]
    pub output: Vec<String>,
    /// Roles the input request must assign.
    #[serde(default)]
    pub input: Vec<String>,
}

/// Exact request for one stream direction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioStreamRequest {
    /// Persistable target device.
    pub device: AudioDeviceIdentity,
    /// Exact sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Exact callback-buffer size in frames.
    pub buffer_frames: u32,
    /// Exact hardware sample format.
    pub sample_format: AudioSampleFormat,
    /// Exact interleaved channel count.
    pub channels: u16,
    /// Semantic annotations for selected channels.
    #[serde(default)]
    pub roles: Vec<AudioChannelRole>,
}

/// Device-selection fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioDeviceFallback {
    /// Fail if the persistent identity is unavailable.
    Reject,
    /// Use the backend's current persistent default for that direction.
    BackendDefault,
}

/// Sample-rate fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleRateFallback {
    /// Fail if the exact rate is unavailable.
    Reject,
    /// Use the supported rate with the smallest absolute distance.
    NearestSupported,
}

/// Buffer-size fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BufferSizeFallback {
    /// Fail if the exact buffer size cannot be promised.
    Reject,
    /// Ask the backend to choose its default callback buffer.
    BackendDefault,
}

/// Sample-format fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleFormatFallback {
    /// Fail if the exact format is unavailable.
    Reject,
    /// Select the first supported Neume format in canonical order.
    FirstSupported,
}

/// Channel-count fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelFallback {
    /// Fail if the exact count is unavailable.
    Reject,
    /// Select the smallest supported count that still carries every role.
    SmallestSupportingRoles,
}

/// Optional-input fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioInputFallback {
    /// Fail the entire plan if requested input cannot be prepared.
    Reject,
    /// Omit optional input and record the fallback.
    DisableInput,
}

/// Explicit, independent fallback policy for every negotiable field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioFallbackPolicy {
    /// Device fallback.
    pub device: AudioDeviceFallback,
    /// Sample-rate fallback.
    pub sample_rate: SampleRateFallback,
    /// Buffer-size fallback.
    pub buffer_size: BufferSizeFallback,
    /// Sample-format fallback.
    pub sample_format: SampleFormatFallback,
    /// Channel-count fallback.
    pub channels: ChannelFallback,
    /// Input-stream fallback.
    pub input: AudioInputFallback,
}

/// Declared relationship between the input and output hardware clocks.
///
/// Full-duplex profiles must choose one variant. Equal nominal sample rates
/// never imply a shared clock. Output-only profiles omit this field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AudioDuplexClockPolicy {
    /// Input and output are two directions of one exact device at one rate.
    SharedDevice,
    /// Input crosses an explicitly bounded adapter into the output clock.
    IndependentBounded {
        /// Fixed queue and correction limits.
        #[serde(flatten)]
        tuning: crate::AsyncBridgeTuning,
    },
}

impl AudioDuplexClockPolicy {
    /// Stable profile and diagnostic label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SharedDevice => "shared_device",
            Self::IndependentBounded { .. } => "independent_bounded",
        }
    }

    fn split_policy(self) -> crate::SplitClockPolicy {
        match self {
            Self::SharedDevice => crate::SplitClockPolicy::Reject,
            Self::IndependentBounded { tuning } => {
                crate::SplitClockPolicy::BoundedAdaptation(tuning)
            }
        }
    }
}

/// A canonical, versioned audio profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioProfile {
    /// Profile schema version.
    pub schema_version: u32,
    /// Stable profile identity used in provenance.
    pub id: String,
    /// Required output stream.
    pub output: AudioStreamRequest,
    /// Optional input stream.
    pub input: Option<AudioStreamRequest>,
    /// Required clock declaration when `input` is present.
    pub clock: Option<AudioDuplexClockPolicy>,
    /// Explicit fallback policy.
    pub fallback: AudioFallbackPolicy,
}

impl AudioProfile {
    /// Parse and strictly validate TOML.
    pub fn from_toml(source: &str) -> Result<Self, AudioProfileError> {
        let profile: Self =
            toml::from_str(source).map_err(|error| AudioProfileError::Toml(error.to_string()))?;
        profile.normalize()
    }

    /// Validate, normalize, and serialize canonical TOML.
    pub fn to_canonical_toml(&self) -> Result<String, AudioProfileError> {
        let normalized = self.clone().normalize()?;
        let mut source = toml::to_string_pretty(&normalized)
            .map_err(|error| AudioProfileError::Toml(error.to_string()))?;
        if !source.ends_with('\n') {
            source.push('\n');
        }
        Ok(source)
    }

    fn normalize(mut self) -> Result<Self, AudioProfileError> {
        if self.schema_version != AUDIO_PROFILE_SCHEMA_VERSION {
            return Err(AudioProfileError::Schema {
                expected: AUDIO_PROFILE_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        validate_token("id", &self.id)?;
        normalize_stream("output", &mut self.output)?;
        if let Some(input) = &mut self.input {
            normalize_stream("input", input)?;
        }
        match (&self.input, self.clock) {
            (None, None) => {}
            (None, Some(_)) => {
                return invalid(
                    "clock",
                    "output-only profiles must omit a duplex clock policy",
                );
            }
            (Some(_), None) => {
                return invalid("clock", "full-duplex profiles must declare a clock policy");
            }
            (Some(input), Some(AudioDuplexClockPolicy::SharedDevice)) => {
                if self.output.device != input.device
                    || self.output.sample_rate_hz != input.sample_rate_hz
                {
                    return invalid(
                        "clock",
                        "shared_device requires one exact device identity and sample rate",
                    );
                }
            }
            (Some(input), Some(AudioDuplexClockPolicy::IndependentBounded { tuning })) => {
                tuning
                    .validate()
                    .map_err(|error| AudioProfileError::InvalidField {
                        field: "clock".to_owned(),
                        detail: error.to_string(),
                    })?;
                if self.output.device == input.device {
                    return invalid(
                        "clock",
                        "independent_bounded requires distinct device identities",
                    );
                }
            }
        }
        Ok(self)
    }
}

/// Constraints owned by the source being rendered or captured.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioSourceIntent {
    /// Minimum output channel count.
    pub minimum_output_channels: u16,
    /// Minimum input channel count.
    pub minimum_input_channels: u16,
    /// Whether input is semantically required.
    pub require_input: bool,
    /// Required semantic channel roles.
    pub required_roles: AudioChannelRoleRequest,
}

/// Per-field invocation overrides for one endpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioEndpointOverrides {
    /// Device override.
    pub device: Option<AudioDeviceIdentity>,
    /// Sample-rate override.
    pub sample_rate_hz: Option<u32>,
    /// Buffer-size override.
    pub buffer_frames: Option<u32>,
    /// Sample-format override.
    pub sample_format: Option<AudioSampleFormat>,
    /// Channel-count override.
    pub channels: Option<u16>,
    /// Complete role-map override.
    pub roles: Option<Vec<AudioChannelRole>>,
}

impl AudioEndpointOverrides {
    fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Highest-precedence invocation inputs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioInvocationOverrides {
    /// Output field overrides.
    pub output: AudioEndpointOverrides,
    /// Input field overrides. A complete set can introduce input when the
    /// profile has none.
    pub input: AudioEndpointOverrides,
    /// Explicitly enable or disable input.
    pub input_enabled: Option<bool>,
    /// Complete duplex clock-policy override.
    pub clock: Option<AudioDuplexClockPolicy>,
    /// Complete fallback-policy override.
    pub fallback: Option<AudioFallbackPolicy>,
}

/// Source of one resolved request field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AudioFieldSource {
    /// Source-owned semantic constraint won resolution.
    SourceIntent {
        /// Stable source-intent field path.
        field: String,
    },
    /// Canonical profile field won resolution.
    Profile {
        /// Stable profile identity.
        profile: String,
        /// Stable profile field path.
        field: String,
    },
    /// One invocation override won resolution.
    Invocation {
        /// Stable invocation field path.
        field: String,
    },
}

/// One resolved field and its winning source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedAudioField<T> {
    /// Effective value.
    pub value: T,
    /// Winning source.
    pub source: AudioFieldSource,
}

/// Fully resolved request for one endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedAudioStreamRequest {
    /// Device selection and provenance.
    pub device: ResolvedAudioField<AudioDeviceIdentity>,
    /// Sample rate and provenance.
    pub sample_rate_hz: ResolvedAudioField<u32>,
    /// Buffer size and provenance.
    pub buffer_frames: ResolvedAudioField<u32>,
    /// Sample format and provenance.
    pub sample_format: ResolvedAudioField<AudioSampleFormat>,
    /// Channel count and provenance.
    pub channels: ResolvedAudioField<u16>,
    /// Source-owned lower bound retained independently of the requested
    /// channel count so fallback negotiation cannot erase source intent.
    pub minimum_channels: ResolvedAudioField<u16>,
    /// Role assignments and provenance.
    pub roles: ResolvedAudioField<Vec<AudioChannelRole>>,
}

/// Effective request before hardware negotiation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedAudioRequest {
    /// Required output request.
    pub output: ResolvedAudioStreamRequest,
    /// Optional input request.
    pub input: Option<ResolvedAudioStreamRequest>,
    /// Effective duplex clock policy and provenance.
    pub clock: ResolvedAudioField<Option<AudioDuplexClockPolicy>>,
    /// Effective fallback policy and provenance.
    pub fallback: ResolvedAudioField<AudioFallbackPolicy>,
}

/// A field named by a diagnostic or fallback report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioProfileField {
    /// Device identity.
    Device,
    /// Sample rate.
    SampleRate,
    /// Buffer size.
    BufferSize,
    /// Sample format.
    SampleFormat,
    /// Channel count.
    Channels,
    /// Channel roles.
    Roles,
    /// Input presence.
    Input,
}

/// The exact policy action authorizing one fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioFallbackAction {
    /// Backend-default device.
    BackendDefaultDevice,
    /// Nearest supported rate.
    NearestSupportedRate,
    /// Backend-default buffer.
    BackendDefaultBuffer,
    /// First supported sample format.
    FirstSupportedFormat,
    /// Smallest channel count carrying all roles.
    SmallestSupportingRoles,
    /// Optional input disabled.
    DisableInput,
}

/// Auditable evidence for one authorized fallback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioFallbackApplied {
    /// Affected direction.
    pub direction: AudioDirection,
    /// Affected field.
    pub field: AudioProfileField,
    /// Authored or overridden request.
    pub requested: String,
    /// Actual selection.
    pub negotiated: String,
    /// Exact policy action used.
    pub action: AudioFallbackAction,
}

/// Device and exact stream configuration safe to pass to an opener.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreparedAudioEndpoint {
    /// Stream direction.
    pub direction: AudioDirection,
    /// Persistent selected device.
    pub device: AudioDeviceIdentity,
    /// Sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Fixed callback buffer, or `None` for an explicitly authorized backend
    /// default.
    pub buffer_frames: Option<u32>,
    /// Hardware sample format.
    pub sample_format: AudioSampleFormat,
    /// Interleaved channel count.
    pub channels: u16,
    /// Semantic roles preserved from the request.
    pub roles: Vec<AudioChannelRole>,
}

/// Requested versus selected facts for one endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NegotiatedAudioEndpoint {
    /// Persistent selected device.
    pub device: AudioDeviceIdentity,
    /// Selected sample rate.
    pub sample_rate_hz: u32,
    /// Selected fixed buffer, or backend default.
    pub buffer_frames: Option<u32>,
    /// Selected sample format.
    pub sample_format: AudioSampleFormat,
    /// Selected channel count.
    pub channels: u16,
    /// Preserved semantic roles.
    pub roles: Vec<AudioChannelRole>,
}

impl From<&PreparedAudioEndpoint> for NegotiatedAudioEndpoint {
    fn from(value: &PreparedAudioEndpoint) -> Self {
        Self {
            device: value.device.clone(),
            sample_rate_hz: value.sample_rate_hz,
            buffer_frames: value.buffer_frames,
            sample_format: value.sample_format,
            channels: value.channels,
            roles: value.roles.clone(),
        }
    }
}

/// Negotiated output and optional input facts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NegotiatedAudioConfiguration {
    /// Output selection.
    pub output: NegotiatedAudioEndpoint,
    /// Input selection when enabled.
    pub input: Option<NegotiatedAudioEndpoint>,
}

/// Immutable, all-or-nothing plan for physical opening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioOpenPlan {
    /// Resolved request with per-field provenance.
    pub requested: ResolvedAudioRequest,
    /// Prepared output.
    pub output: PreparedAudioEndpoint,
    /// Prepared input when enabled.
    pub input: Option<PreparedAudioEndpoint>,
    /// Every explicit fallback used.
    pub fallbacks: Vec<AudioFallbackApplied>,
}

impl AudioOpenPlan {
    /// Resolve the declared clock relationship against negotiated endpoint
    /// identities and rates.
    pub fn clock_plan(&self) -> Result<crate::DuplexClockPlan, crate::DuplexClockError> {
        let policy = self.requested.clock.value.map_or(
            crate::SplitClockPolicy::Reject,
            AudioDuplexClockPolicy::split_policy,
        );
        let plan = crate::DuplexClockPlan::resolve(&self.output, self.input.as_ref(), policy)?;
        match (self.input.as_ref(), self.requested.clock.value, plan.mode) {
            (None, _, crate::DuplexClockMode::OutputOnly)
            | (
                Some(_),
                Some(AudioDuplexClockPolicy::SharedDevice),
                crate::DuplexClockMode::SharedDevice,
            )
            | (
                Some(_),
                Some(AudioDuplexClockPolicy::IndependentBounded { .. }),
                crate::DuplexClockMode::IndependentDevices,
            ) => Ok(plan),
            (_, declared, actual) => Err(crate::DuplexClockError::DeclaredModeMismatch {
                declared: declared.map_or("none", AudioDuplexClockPolicy::as_str),
                actual,
            }),
        }
    }

    /// Revalidate every endpoint against a fresh catalog before opening any
    /// stream. Any drift rejects the whole plan.
    pub fn revalidate(&self, catalog: &AudioDeviceCatalog) -> Result<(), AudioProfileError> {
        revalidate_endpoint(&self.output, catalog)?;
        if let Some(input) = &self.input {
            revalidate_endpoint(input, catalog)?;
        }
        Ok(())
    }

    /// Requested and negotiated facts suitable for user-facing reporting.
    #[must_use]
    pub fn report(&self) -> AudioNegotiationReport {
        AudioNegotiationReport {
            requested: self.requested.clone(),
            negotiated: NegotiatedAudioConfiguration {
                output: (&self.output).into(),
                input: self.input.as_ref().map(Into::into),
            },
            fallbacks: self.fallbacks.clone(),
        }
    }
}

/// Stable requested-versus-negotiated report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioNegotiationReport {
    /// Resolved authored request.
    pub requested: ResolvedAudioRequest,
    /// Actual selected configuration.
    pub negotiated: NegotiatedAudioConfiguration,
    /// Explicit fallbacks applied.
    pub fallbacks: Vec<AudioFallbackApplied>,
}

/// Physical preparation or transactional start failure for an audio plan.
#[derive(Debug, thiserror::Error)]
pub enum AudioPlanOpenError {
    /// The catalog changed before physical preparation.
    #[error(transparent)]
    Revalidation(#[from] AudioProfileError),
    /// Output preparation or start failed.
    #[error("audio output: {0}")]
    Output(#[source] crate::AudioError),
    /// Input preparation or start failed.
    #[error("audio input: {0}")]
    Input(#[source] crate::AudioInError),
    /// The resolved input and output clocks contradicted the authored policy.
    #[error("audio clock: {0}")]
    Clock(#[from] crate::DuplexClockError),
}

/// Input and output streams built from one plan but not yet playing.
///
/// If either preparation fails, the other prepared stream is dropped while
/// still paused. [`start`](Self::start) starts the optional input first and
/// rolls it back if output start fails, so transport-facing callbacks never
/// survive a partial transaction.
pub struct PreparedAudioIo {
    output: crate::AudioSink,
    input: Option<crate::AudioInput>,
    input_consumer: Option<crate::RingConsumer>,
    clock_plan: crate::DuplexClockPlan,
    report: AudioNegotiationReport,
}

impl PreparedAudioIo {
    /// Build every stream in a plan while leaving each paused.
    pub fn prepare(
        plan: &AudioOpenPlan,
        transport: &neume_engine::Transport,
        block_fn: crate::BlockFn,
        telemetry: crate::AudioTelemetry,
        input_ring_frames: usize,
    ) -> Result<Self, AudioPlanOpenError> {
        let fresh_catalog = crate::enumerate_audio_devices();
        plan.revalidate(&fresh_catalog)?;
        Self::prepare_negotiated(plan, transport, block_fn, telemetry, input_ring_frames)
    }

    /// Build every stream from a plan negotiated against the caller's single
    /// catalog snapshot, while leaving each stream paused.
    ///
    /// Physical device IDs and configurations are still revalidated directly
    /// through CPAL by each endpoint builder. This variant avoids a second
    /// catalog enumeration when the caller has just produced `plan` with
    /// [`resolve_and_negotiate`].
    pub fn prepare_negotiated(
        plan: &AudioOpenPlan,
        transport: &neume_engine::Transport,
        block_fn: crate::BlockFn,
        telemetry: crate::AudioTelemetry,
        input_ring_frames: usize,
    ) -> Result<Self, AudioPlanOpenError> {
        Self::prepare_negotiated_with_channel_maps(
            plan,
            transport,
            block_fn,
            telemetry,
            input_ring_frames,
            false,
            None,
            None,
        )
    }

    /// Build negotiated streams with optional explicit physical channel maps.
    ///
    /// The live owner resolves named output buses before selecting
    /// `mapped_output`, and resolves its named input capture route into
    /// `input_map`. An independent-clock plan also supplies the producer half
    /// of its bounded bridge. Stream construction and transactional start
    /// remain owned by this existing duplex abstraction.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_negotiated_with_channel_maps(
        plan: &AudioOpenPlan,
        transport: &neume_engine::Transport,
        block_fn: crate::BlockFn,
        telemetry: crate::AudioTelemetry,
        input_ring_frames: usize,
        mapped_output: bool,
        input_map: Option<crate::HardwareInputChannelMap>,
        input_bridge: Option<crate::AsyncBridgeProducer>,
    ) -> Result<Self, AudioPlanOpenError> {
        let clock_plan = plan.clock_plan()?;
        let output = if mapped_output {
            crate::AudioSink::prepare_mapped_from_plan(&plan.output, transport, block_fn, telemetry)
        } else {
            crate::AudioSink::prepare_from_plan(&plan.output, transport, block_fn, telemetry)
        }
        .map_err(AudioPlanOpenError::Output)?;
        let (input, input_consumer) = if let Some(endpoint) = &plan.input {
            if let Some(producer) = input_bridge {
                let input = crate::AudioInput::prepare_clock_bridged_from_plan(
                    endpoint, input_map, producer,
                )
                .map_err(AudioPlanOpenError::Input)?;
                (Some(input), None)
            } else {
                let prepared = if let Some(channel_map) = input_map {
                    crate::AudioInput::prepare_mapped_from_plan(
                        endpoint,
                        input_ring_frames,
                        channel_map,
                    )
                } else {
                    crate::AudioInput::prepare_from_plan(endpoint, input_ring_frames)
                };
                let (input, consumer) = prepared.map_err(AudioPlanOpenError::Input)?;
                (Some(input), Some(consumer))
            }
        } else {
            if input_map.is_some() {
                return Err(AudioPlanOpenError::Input(crate::AudioInError::NoConfig(
                    "an input channel map requires a negotiated input endpoint".to_owned(),
                )));
            }
            if input_bridge.is_some() {
                return Err(AudioPlanOpenError::Input(crate::AudioInError::NoConfig(
                    "an input clock bridge requires a negotiated input endpoint".to_owned(),
                )));
            }
            (None, None)
        };
        if clock_plan.bridge_tuning.is_some() != input_consumer.is_none() && plan.input.is_some() {
            return Err(AudioPlanOpenError::Input(crate::AudioInError::NoConfig(
                "independent audio clocks require exactly one bounded input bridge".to_owned(),
            )));
        }
        Ok(Self {
            output,
            input,
            input_consumer,
            clock_plan,
            report: plan.report(),
        })
    }

    /// Start all prepared peers transactionally.
    pub fn start(mut self) -> Result<ActiveAudioIo, AudioPlanOpenError> {
        start_transaction(self.input.as_mut(), &mut self.output)?;
        Ok(ActiveAudioIo {
            output: self.output,
            input: self.input,
            input_consumer: self.input_consumer,
            clock_plan: self.clock_plan,
            report: self.report,
        })
    }
}

/// Successfully started audio input and output from one immutable plan.
pub struct ActiveAudioIo {
    /// Active output stream.
    pub output: crate::AudioSink,
    /// Active input stream when requested.
    pub input: Option<crate::AudioInput>,
    /// Input ring consumer paired with `input`.
    pub input_consumer: Option<crate::RingConsumer>,
    /// Validated physical clock relationship used by these streams.
    pub clock_plan: crate::DuplexClockPlan,
    /// Requested-versus-negotiated facts used to open these streams.
    pub report: AudioNegotiationReport,
}

trait TransactionalStart {
    fn transactional_start(&mut self) -> Result<(), AudioPlanOpenError>;
    fn transactional_pause(&mut self);
}

impl TransactionalStart for crate::AudioInput {
    fn transactional_start(&mut self) -> Result<(), AudioPlanOpenError> {
        self.start().map_err(AudioPlanOpenError::Input)
    }

    fn transactional_pause(&mut self) {
        let _ = self.pause();
    }
}

impl TransactionalStart for crate::AudioSink {
    fn transactional_start(&mut self) -> Result<(), AudioPlanOpenError> {
        self.start().map_err(AudioPlanOpenError::Output)
    }

    fn transactional_pause(&mut self) {
        let _ = self.pause();
    }
}

fn start_transaction<I: TransactionalStart, O: TransactionalStart>(
    mut input: Option<&mut I>,
    output: &mut O,
) -> Result<(), AudioPlanOpenError> {
    if let Some(input) = &mut input {
        input.transactional_start()?;
    }
    if let Err(error) = output.transactional_start() {
        if let Some(input) = input {
            input.transactional_pause();
        }
        return Err(error);
    }
    Ok(())
}

/// Strict profile, resolution, negotiation, or revalidation failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AudioProfileError {
    /// TOML parse or serialization failure.
    #[error("audio profile TOML error: {0}")]
    Toml(String),
    /// Unsupported schema.
    #[error("audio profile schema mismatch: expected {expected}, got {actual}")]
    Schema {
        /// Schema supported by this build.
        expected: u32,
        /// Schema carried by the document.
        actual: u32,
    },
    /// Invalid authored field.
    #[error("invalid audio profile field `{field}`: {detail}")]
    InvalidField {
        /// Stable field path.
        field: String,
        /// Validation detail.
        detail: String,
    },
    /// Input was required but no complete request exists.
    #[error("audio input is required but no complete input request was resolved")]
    RequiredInputMissing,
    /// A partial invocation attempted to introduce input.
    #[error("invocation input override is incomplete; missing `{field:?}`")]
    IncompleteInputOverride {
        /// First required field not supplied.
        field: AudioProfileField,
    },
    /// Catalog identity was explicitly unsuitable for persistence.
    #[error("{direction:?} device identity `{backend}:{backend_device_id}` is not persistent")]
    UnstableIdentity {
        /// Requested direction.
        direction: AudioDirection,
        /// Requested backend.
        backend: String,
        /// Requested backend device ID.
        backend_device_id: String,
    },
    /// No device could be selected under the device policy.
    #[error("no {direction:?} device satisfies `{backend}:{backend_device_id}`")]
    DeviceUnavailable {
        /// Requested direction.
        direction: AudioDirection,
        /// Requested backend.
        backend: String,
        /// Requested backend device ID.
        backend_device_id: String,
    },
    /// One requested field cannot be met under its policy.
    #[error("no {direction:?} configuration satisfies {field:?} `{requested}`")]
    UnsupportedField {
        /// Requested direction.
        direction: AudioDirection,
        /// Field that could not be satisfied.
        field: AudioProfileField,
        /// Stable display of the requested value.
        requested: String,
    },
    /// Prepared facts changed before open.
    #[error("prepared {direction:?} plan drifted at {field:?}")]
    PlanDrift {
        /// Prepared direction.
        direction: AudioDirection,
        /// First fact that no longer matches.
        field: AudioProfileField,
    },
}

/// Resolve precedence and negotiate a catalog without side effects.
pub fn resolve_and_negotiate(
    intent: &AudioSourceIntent,
    profile: &AudioProfile,
    overrides: &AudioInvocationOverrides,
    catalog: &AudioDeviceCatalog,
) -> Result<AudioOpenPlan, AudioProfileError> {
    let profile = profile.clone().normalize()?;
    let output = resolve_stream(
        "output",
        &profile.id,
        Some(&profile.output),
        &overrides.output,
        intent.minimum_output_channels,
        &intent.required_roles.output,
    )?
    .expect("output profile is always present");

    let input_enabled = overrides
        .input_enabled
        .unwrap_or(profile.input.is_some() || intent.require_input || !overrides.input.is_empty());
    let input = if input_enabled {
        resolve_stream(
            "input",
            &profile.id,
            profile.input.as_ref(),
            &overrides.input,
            intent.minimum_input_channels,
            &intent.required_roles.input,
        )?
    } else {
        None
    };
    if intent.require_input && input.is_none() {
        return Err(AudioProfileError::RequiredInputMissing);
    }

    let fallback = if let Some(value) = &overrides.fallback {
        invocation(value.clone(), "fallback")
    } else {
        profile_field(profile.fallback.clone(), &profile.id, "fallback")
    };
    let clock = if input.is_none() {
        if overrides.clock.is_some() {
            return invalid(
                "clock",
                "disabled input cannot have a duplex clock override",
            );
        }
        if overrides.input_enabled == Some(false) {
            invocation(None, "input_enabled")
        } else {
            profile_field(None, &profile.id, "clock")
        }
    } else if let Some(value) = overrides.clock {
        invocation(Some(value), "clock")
    } else {
        profile_field(profile.clock, &profile.id, "clock")
    };
    if let (true, None) = (input.is_some(), clock.value) {
        return invalid(
            "clock",
            "enabled input requires an explicit duplex clock policy",
        );
    }
    let requested = ResolvedAudioRequest {
        output,
        input,
        clock,
        fallback,
    };
    let mut fallbacks = Vec::new();
    let output = negotiate_endpoint(
        AudioDirection::Output,
        &requested.output,
        &requested.fallback.value,
        catalog,
        &mut fallbacks,
    )?;
    let input = if let Some(input_request) = &requested.input {
        match negotiate_endpoint(
            AudioDirection::Input,
            input_request,
            &requested.fallback.value,
            catalog,
            &mut fallbacks,
        ) {
            Ok(input) => Some(input),
            Err(error)
                if requested.fallback.value.input == AudioInputFallback::DisableInput
                    && !intent.require_input =>
            {
                fallbacks.push(AudioFallbackApplied {
                    direction: AudioDirection::Input,
                    field: AudioProfileField::Input,
                    requested: "enabled".to_owned(),
                    negotiated: "disabled".to_owned(),
                    action: AudioFallbackAction::DisableInput,
                });
                let _ = error;
                None
            }
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    Ok(AudioOpenPlan {
        requested,
        output,
        input,
        fallbacks,
    })
}

fn resolve_stream(
    name: &str,
    profile_id: &str,
    base: Option<&AudioStreamRequest>,
    overrides: &AudioEndpointOverrides,
    minimum_channels: u16,
    required_roles: &[String],
) -> Result<Option<ResolvedAudioStreamRequest>, AudioProfileError> {
    let Some(base) = base else {
        if overrides.is_empty() {
            return Ok(None);
        }
        let field = if overrides.device.is_none() {
            AudioProfileField::Device
        } else if overrides.sample_rate_hz.is_none() {
            AudioProfileField::SampleRate
        } else if overrides.buffer_frames.is_none() {
            AudioProfileField::BufferSize
        } else if overrides.sample_format.is_none() {
            AudioProfileField::SampleFormat
        } else if overrides.channels.is_none() {
            AudioProfileField::Channels
        } else {
            AudioProfileField::Roles
        };
        if field != AudioProfileField::Roles || overrides.roles.is_none() {
            return Err(AudioProfileError::IncompleteInputOverride { field });
        }
        let introduced = AudioStreamRequest {
            device: overrides.device.clone().expect("checked"),
            sample_rate_hz: overrides.sample_rate_hz.expect("checked"),
            buffer_frames: overrides.buffer_frames.expect("checked"),
            sample_format: overrides.sample_format.expect("checked"),
            channels: overrides.channels.expect("checked"),
            roles: overrides.roles.clone().expect("checked"),
        };
        return resolve_stream(
            name,
            profile_id,
            Some(&introduced),
            overrides,
            minimum_channels,
            required_roles,
        );
    };

    let mut channels = choose(
        &base.channels,
        overrides.channels.as_ref(),
        profile_id,
        name,
        "channels",
    );
    if minimum_channels > channels.value {
        channels = ResolvedAudioField {
            value: minimum_channels,
            source: AudioFieldSource::SourceIntent {
                field: format!("minimum_{name}_channels"),
            },
        };
    }
    let roles = choose(
        &base.roles,
        overrides.roles.as_ref(),
        profile_id,
        name,
        "roles",
    );
    for role in required_roles {
        if !roles.value.iter().any(|entry| &entry.role == role) {
            return Err(AudioProfileError::InvalidField {
                field: format!("source.required_roles.{name}"),
                detail: format!("required role `{role}` is not assigned"),
            });
        }
    }
    let resolved = ResolvedAudioStreamRequest {
        device: choose(
            &base.device,
            overrides.device.as_ref(),
            profile_id,
            name,
            "device",
        ),
        sample_rate_hz: choose(
            &base.sample_rate_hz,
            overrides.sample_rate_hz.as_ref(),
            profile_id,
            name,
            "sample_rate_hz",
        ),
        buffer_frames: choose(
            &base.buffer_frames,
            overrides.buffer_frames.as_ref(),
            profile_id,
            name,
            "buffer_frames",
        ),
        sample_format: choose(
            &base.sample_format,
            overrides.sample_format.as_ref(),
            profile_id,
            name,
            "sample_format",
        ),
        channels,
        minimum_channels: ResolvedAudioField {
            value: minimum_channels,
            source: AudioFieldSource::SourceIntent {
                field: format!("minimum_{name}_channels"),
            },
        },
        roles,
    };
    validate_resolved_stream(name, &resolved)?;
    Ok(Some(resolved))
}

fn choose<T: Clone>(
    profile_value: &T,
    override_value: Option<&T>,
    profile_id: &str,
    endpoint: &str,
    field: &str,
) -> ResolvedAudioField<T> {
    if let Some(value) = override_value {
        invocation(value.clone(), format!("{endpoint}.{field}"))
    } else {
        profile_field(
            profile_value.clone(),
            profile_id,
            format!("{endpoint}.{field}"),
        )
    }
}

fn profile_field<T>(value: T, profile: &str, field: impl Into<String>) -> ResolvedAudioField<T> {
    ResolvedAudioField {
        value,
        source: AudioFieldSource::Profile {
            profile: profile.to_owned(),
            field: field.into(),
        },
    }
}

fn invocation<T>(value: T, field: impl Into<String>) -> ResolvedAudioField<T> {
    ResolvedAudioField {
        value,
        source: AudioFieldSource::Invocation {
            field: field.into(),
        },
    }
}

#[derive(Clone)]
struct Candidate {
    format: AudioSampleFormat,
    channels: u16,
    rate: u32,
    rate_distance: u32,
    buffer: Option<u32>,
    format_changed: bool,
    channels_changed: bool,
    rate_changed: bool,
    buffer_changed: bool,
}

fn negotiate_endpoint(
    direction: AudioDirection,
    request: &ResolvedAudioStreamRequest,
    policy: &AudioFallbackPolicy,
    catalog: &AudioDeviceCatalog,
    fallbacks: &mut Vec<AudioFallbackApplied>,
) -> Result<PreparedAudioEndpoint, AudioProfileError> {
    let (device, device_changed) =
        select_device(direction, &request.device.value, policy, catalog)?;
    if device_changed {
        fallbacks.push(AudioFallbackApplied {
            direction,
            field: AudioProfileField::Device,
            requested: identity_string(&request.device.value),
            negotiated: identity_string(&descriptor_identity(device)),
            action: AudioFallbackAction::BackendDefaultDevice,
        });
    }
    let required_channels = request
        .roles
        .value
        .iter()
        .map(|role| role.channel.saturating_add(1))
        .max()
        .unwrap_or(0)
        .max(request.minimum_channels.value);
    let mut candidates = device
        .configurations
        .iter()
        .filter(|config| direction_matches(config.direction, direction))
        .filter_map(|config| candidate(config, request, required_channels, policy))
        .collect::<Vec<_>>();
    candidates.sort_by(compare_candidates);
    let Some(selected) = candidates.into_iter().next() else {
        return Err(unsupported_diagnostic(direction, request, device, policy));
    };

    if selected.format_changed {
        fallbacks.push(AudioFallbackApplied {
            direction,
            field: AudioProfileField::SampleFormat,
            requested: request.sample_format.value.catalog_name().to_owned(),
            negotiated: selected.format.catalog_name().to_owned(),
            action: AudioFallbackAction::FirstSupportedFormat,
        });
    }
    if selected.channels_changed {
        fallbacks.push(AudioFallbackApplied {
            direction,
            field: AudioProfileField::Channels,
            requested: request.channels.value.to_string(),
            negotiated: selected.channels.to_string(),
            action: AudioFallbackAction::SmallestSupportingRoles,
        });
    }
    if selected.rate_changed {
        fallbacks.push(AudioFallbackApplied {
            direction,
            field: AudioProfileField::SampleRate,
            requested: request.sample_rate_hz.value.to_string(),
            negotiated: selected.rate.to_string(),
            action: AudioFallbackAction::NearestSupportedRate,
        });
    }
    if selected.buffer_changed {
        fallbacks.push(AudioFallbackApplied {
            direction,
            field: AudioProfileField::BufferSize,
            requested: request.buffer_frames.value.to_string(),
            negotiated: "backend_default".to_owned(),
            action: AudioFallbackAction::BackendDefaultBuffer,
        });
    }

    Ok(PreparedAudioEndpoint {
        direction,
        device: descriptor_identity(device),
        sample_rate_hz: selected.rate,
        buffer_frames: selected.buffer,
        sample_format: selected.format,
        channels: selected.channels,
        roles: request.roles.value.clone(),
    })
}

fn select_device<'a>(
    direction: AudioDirection,
    identity: &AudioDeviceIdentity,
    policy: &AudioFallbackPolicy,
    catalog: &'a AudioDeviceCatalog,
) -> Result<(&'a AudioDeviceDescriptor, bool), AudioProfileError> {
    let exact = catalog.devices.iter().find(|device| {
        device.backend == identity.backend
            && device.backend_device_id.as_deref() == Some(identity.backend_device_id.as_str())
            && direction_matches(device.direction, direction)
    });
    if let Some(device) = exact {
        if device.identity_stability != AudioIdentityStability::BackendReportedPersistent {
            return Err(AudioProfileError::UnstableIdentity {
                direction,
                backend: identity.backend.clone(),
                backend_device_id: identity.backend_device_id.clone(),
            });
        }
        if device.availability == AudioAvailability::Available {
            return Ok((device, false));
        }
    }
    if policy.device == AudioDeviceFallback::BackendDefault {
        let mut defaults = catalog
            .devices
            .iter()
            .filter(|device| {
                device.backend == identity.backend
                    && device.availability == AudioAvailability::Available
                    && device.identity_stability
                        == AudioIdentityStability::BackendReportedPersistent
                    && device.backend_device_id.is_some()
                    && direction_matches(device.direction, direction)
                    && match direction {
                        AudioDirection::Output => {
                            device.default_output == AudioDefaultStatus::Default
                        }
                        AudioDirection::Input => {
                            device.default_input == AudioDefaultStatus::Default
                        }
                        _ => false,
                    }
            })
            .collect::<Vec<_>>();
        defaults.sort_by_key(|device| {
            (
                device.backend.as_str(),
                device.backend_device_id.as_deref().unwrap_or_default(),
                device.display_name.as_str(),
            )
        });
        if let Some(device) = defaults.first() {
            return Ok((*device, true));
        }
    }
    Err(AudioProfileError::DeviceUnavailable {
        direction,
        backend: identity.backend.clone(),
        backend_device_id: identity.backend_device_id.clone(),
    })
}

fn candidate(
    config: &AudioSupportedConfig,
    request: &ResolvedAudioStreamRequest,
    required_channels: u16,
    policy: &AudioFallbackPolicy,
) -> Option<Candidate> {
    let format = AudioSampleFormat::parse_catalog(&config.sample_format)?;
    let format_changed = format != request.sample_format.value;
    if format_changed && policy.sample_format != SampleFormatFallback::FirstSupported {
        return None;
    }
    let channels_changed = config.channels != request.channels.value;
    if channels_changed
        && (policy.channels != ChannelFallback::SmallestSupportingRoles
            || config.channels < required_channels)
    {
        return None;
    }
    if config.channels < required_channels {
        return None;
    }
    let rate = request
        .sample_rate_hz
        .value
        .clamp(config.min_sample_rate_hz, config.max_sample_rate_hz);
    let rate_changed = rate != request.sample_rate_hz.value;
    if rate_changed && policy.sample_rate != SampleRateFallback::NearestSupported {
        return None;
    }
    let exact_buffer = match config.buffer_range {
        AudioBufferRange::Range {
            min_frames,
            max_frames,
        } => (min_frames..=max_frames).contains(&request.buffer_frames.value),
        AudioBufferRange::Unknown => false,
    };
    let buffer_changed = !exact_buffer;
    if buffer_changed && policy.buffer_size != BufferSizeFallback::BackendDefault {
        return None;
    }
    Some(Candidate {
        format,
        channels: config.channels,
        rate,
        rate_distance: rate.abs_diff(request.sample_rate_hz.value),
        buffer: exact_buffer.then_some(request.buffer_frames.value),
        format_changed,
        channels_changed,
        rate_changed,
        buffer_changed,
    })
}

fn compare_candidates(left: &Candidate, right: &Candidate) -> Ordering {
    (
        left.format_changed,
        left.channels_changed,
        left.channels,
        left.rate_changed,
        left.rate_distance,
        left.rate,
        left.buffer_changed,
        left.format,
    )
        .cmp(&(
            right.format_changed,
            right.channels_changed,
            right.channels,
            right.rate_changed,
            right.rate_distance,
            right.rate,
            right.buffer_changed,
            right.format,
        ))
}

fn unsupported_diagnostic(
    direction: AudioDirection,
    request: &ResolvedAudioStreamRequest,
    device: &AudioDeviceDescriptor,
    policy: &AudioFallbackPolicy,
) -> AudioProfileError {
    let configs = device
        .configurations
        .iter()
        .filter(|config| direction_matches(config.direction, direction))
        .collect::<Vec<_>>();
    let required_channels = request
        .roles
        .value
        .iter()
        .map(|role| role.channel.saturating_add(1))
        .max()
        .unwrap_or(0)
        .max(request.minimum_channels.value);
    let (field, requested) = if !configs.iter().any(|config| {
        config.sample_format == request.sample_format.value.catalog_name()
            || policy.sample_format == SampleFormatFallback::FirstSupported
    }) {
        (
            AudioProfileField::SampleFormat,
            request.sample_format.value.catalog_name().to_owned(),
        )
    } else if !configs.iter().any(|config| {
        config.channels == request.channels.value
            || (policy.channels == ChannelFallback::SmallestSupportingRoles
                && config.channels >= required_channels)
    }) {
        (
            AudioProfileField::Channels,
            request.channels.value.to_string(),
        )
    } else if !configs.iter().any(|config| {
        (config.min_sample_rate_hz..=config.max_sample_rate_hz)
            .contains(&request.sample_rate_hz.value)
            || policy.sample_rate == SampleRateFallback::NearestSupported
    }) {
        (
            AudioProfileField::SampleRate,
            request.sample_rate_hz.value.to_string(),
        )
    } else {
        (
            AudioProfileField::BufferSize,
            request.buffer_frames.value.to_string(),
        )
    };
    AudioProfileError::UnsupportedField {
        direction,
        field,
        requested,
    }
}

fn revalidate_endpoint(
    endpoint: &PreparedAudioEndpoint,
    catalog: &AudioDeviceCatalog,
) -> Result<(), AudioProfileError> {
    let device = catalog.devices.iter().find(|device| {
        device.backend == endpoint.device.backend
            && device.backend_device_id.as_deref()
                == Some(endpoint.device.backend_device_id.as_str())
            && direction_matches(device.direction, endpoint.direction)
    });
    let Some(device) = device else {
        return Err(AudioProfileError::PlanDrift {
            direction: endpoint.direction,
            field: AudioProfileField::Device,
        });
    };
    if device.identity_stability != AudioIdentityStability::BackendReportedPersistent
        || device.availability != AudioAvailability::Available
    {
        return Err(AudioProfileError::PlanDrift {
            direction: endpoint.direction,
            field: AudioProfileField::Device,
        });
    }
    let supports = device.configurations.iter().any(|config| {
        direction_matches(config.direction, endpoint.direction)
            && config.channels == endpoint.channels
            && config.sample_format == endpoint.sample_format.catalog_name()
            && (config.min_sample_rate_hz..=config.max_sample_rate_hz)
                .contains(&endpoint.sample_rate_hz)
            && endpoint
                .buffer_frames
                .is_none_or(|buffer| match config.buffer_range {
                    AudioBufferRange::Range {
                        min_frames,
                        max_frames,
                    } => (min_frames..=max_frames).contains(&buffer),
                    AudioBufferRange::Unknown => false,
                })
    });
    if supports {
        Ok(())
    } else {
        Err(AudioProfileError::PlanDrift {
            direction: endpoint.direction,
            field: AudioProfileField::SampleRate,
        })
    }
}

fn descriptor_identity(device: &AudioDeviceDescriptor) -> AudioDeviceIdentity {
    AudioDeviceIdentity {
        backend: device.backend.clone(),
        backend_device_id: device
            .backend_device_id
            .clone()
            .expect("selected devices require persistent IDs"),
    }
}

fn identity_string(identity: &AudioDeviceIdentity) -> String {
    format!("{}:{}", identity.backend, identity.backend_device_id)
}

fn direction_matches(actual: AudioDirection, requested: AudioDirection) -> bool {
    actual == requested || actual == AudioDirection::Duplex
}

fn normalize_stream(field: &str, stream: &mut AudioStreamRequest) -> Result<(), AudioProfileError> {
    validate_token(&format!("{field}.device.backend"), &stream.device.backend)?;
    validate_non_empty(
        &format!("{field}.device.backend_device_id"),
        &stream.device.backend_device_id,
    )?;
    if stream.sample_rate_hz == 0 {
        return invalid(field, "sample rate must be greater than zero");
    }
    if stream.buffer_frames == 0 {
        return invalid(field, "buffer size must be greater than zero");
    }
    if stream.channels == 0 {
        return invalid(field, "channel count must be greater than zero");
    }
    stream.roles.sort();
    let mut channels = HashSet::new();
    let mut roles = HashSet::new();
    let mut bus_channels: BTreeMap<&str, Vec<AudioBusChannel>> = BTreeMap::new();
    for role in &stream.roles {
        validate_token(&format!("{field}.roles.role"), &role.role)?;
        if role.channel >= stream.channels {
            return invalid(field, "role channel is outside the requested channel count");
        }
        if !channels.insert(role.channel) {
            return invalid(field, "a channel has more than one role");
        }
        if !roles.insert(role.role.as_str()) {
            return invalid(field, "a semantic role is assigned more than once");
        }
        if let Some(binding) = &role.binding {
            validate_token(&format!("{field}.roles.binding.bus"), &binding.bus)?;
            let wiring = binding.wiring();
            wiring
                .type_check()
                .map_err(|error| AudioProfileError::InvalidField {
                    field: format!("{field}.roles.binding.bus"),
                    detail: error.to_string(),
                })?;
            if wiring.output_kind() != &PortKind::Audio {
                return invalid(field, "a physical channel binding must terminate in audio");
            }
            bus_channels
                .entry(binding.bus.as_str())
                .or_default()
                .push(binding.bus_channel);
        }
    }
    for (bus, mut mapped) in bus_channels {
        mapped.sort_unstable();
        let valid = mapped == [AudioBusChannel::Mono]
            || mapped == [AudioBusChannel::Left, AudioBusChannel::Right];
        if !valid {
            return invalid(
                field,
                &format!(
                    "audio bus `{bus}` must map exactly one mono channel or one left/right pair"
                ),
            );
        }
    }
    Ok(())
}

fn validate_resolved_stream(
    field: &str,
    stream: &ResolvedAudioStreamRequest,
) -> Result<(), AudioProfileError> {
    if stream.minimum_channels.value > stream.channels.value {
        return invalid(
            &format!("{field}.minimum_channels"),
            "source minimum exceeds the resolved channel count",
        );
    }
    let mut raw = AudioStreamRequest {
        device: stream.device.value.clone(),
        sample_rate_hz: stream.sample_rate_hz.value,
        buffer_frames: stream.buffer_frames.value,
        sample_format: stream.sample_format.value,
        channels: stream.channels.value,
        roles: stream.roles.value.clone(),
    };
    normalize_stream(field, &mut raw)
}

fn validate_token(field: &str, value: &str) -> Result<(), AudioProfileError> {
    validate_non_empty(field, value)?;
    if value.len() > 128
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-/".contains(character))
    {
        return Err(AudioProfileError::InvalidField {
            field: field.to_owned(),
            detail: format!("invalid identifier `{value}`"),
        });
    }
    Ok(())
}

fn validate_non_empty(field: &str, value: &str) -> Result<(), AudioProfileError> {
    if value.trim().is_empty() {
        invalid(field, "value must not be empty")
    } else {
        Ok(())
    }
}

fn invalid<T>(field: &str, detail: &str) -> Result<T, AudioProfileError> {
    Err(AudioProfileError::InvalidField {
        field: field.to_owned(),
        detail: detail.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strict_policy() -> AudioFallbackPolicy {
        AudioFallbackPolicy {
            device: AudioDeviceFallback::Reject,
            sample_rate: SampleRateFallback::Reject,
            buffer_size: BufferSizeFallback::Reject,
            sample_format: SampleFormatFallback::Reject,
            channels: ChannelFallback::Reject,
            input: AudioInputFallback::Reject,
        }
    }

    fn request(id: &str) -> AudioStreamRequest {
        AudioStreamRequest {
            device: AudioDeviceIdentity {
                backend: "test".to_owned(),
                backend_device_id: id.to_owned(),
            },
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            sample_format: AudioSampleFormat::F32,
            channels: 2,
            roles: vec![
                AudioChannelRole {
                    channel: 0,
                    role: "left".to_owned(),
                    binding: None,
                },
                AudioChannelRole {
                    channel: 1,
                    role: "right".to_owned(),
                    binding: None,
                },
            ],
        }
    }

    fn profile() -> AudioProfile {
        AudioProfile {
            schema_version: AUDIO_PROFILE_SCHEMA_VERSION,
            id: "studio".to_owned(),
            output: request("main"),
            input: None,
            clock: None,
            fallback: strict_policy(),
        }
    }

    fn config(format: &str, channels: u16, min_rate: u32, max_rate: u32) -> AudioSupportedConfig {
        AudioSupportedConfig {
            direction: AudioDirection::Output,
            channels,
            sample_format: format.to_owned(),
            min_sample_rate_hz: min_rate,
            max_sample_rate_hz: max_rate,
            buffer_range: AudioBufferRange::Range {
                min_frames: 128,
                max_frames: 512,
            },
        }
    }

    fn device(
        id: &str,
        default: bool,
        configurations: Vec<AudioSupportedConfig>,
    ) -> AudioDeviceDescriptor {
        AudioDeviceDescriptor {
            catalog_id: id.to_owned(),
            backend_device_id: Some(id.to_owned()),
            identity_stability: AudioIdentityStability::BackendReportedPersistent,
            backend: "test".to_owned(),
            direction: AudioDirection::Output,
            display_name: id.to_owned(),
            availability: AudioAvailability::Available,
            default_input: AudioDefaultStatus::NotDefault,
            default_output: if default {
                AudioDefaultStatus::Default
            } else {
                AudioDefaultStatus::NotDefault
            },
            configurations,
        }
    }

    fn catalog(devices: Vec<AudioDeviceDescriptor>) -> AudioDeviceCatalog {
        AudioDeviceCatalog {
            schema_version: 1,
            devices,
            issues: Vec::new(),
        }
    }

    #[derive(Default)]
    struct MockStartable {
        fail: bool,
        started: bool,
        starts: usize,
        pauses: usize,
    }

    impl TransactionalStart for MockStartable {
        fn transactional_start(&mut self) -> Result<(), AudioPlanOpenError> {
            self.starts += 1;
            if self.fail {
                Err(AudioPlanOpenError::Revalidation(
                    AudioProfileError::PlanDrift {
                        direction: AudioDirection::Output,
                        field: AudioProfileField::Device,
                    },
                ))
            } else {
                self.started = true;
                Ok(())
            }
        }

        fn transactional_pause(&mut self) {
            self.started = false;
            self.pauses += 1;
        }
    }

    #[test]
    fn canonical_round_trip_and_unknown_fields_are_strict() {
        let source = profile().to_canonical_toml().unwrap();
        assert_eq!(AudioProfile::from_toml(&source).unwrap(), profile());
        let bad = source.replace("schema_version = 3", "schema_version = 3\nunknown = true");
        assert!(matches!(
            AudioProfile::from_toml(&bad),
            Err(AudioProfileError::Toml(_))
        ));
    }

    #[test]
    fn documented_audio_profile_example_parses_and_round_trips() {
        let source = include_str!("../../../examples/audio/studio.example.toml");
        let profile = AudioProfile::from_toml(source).unwrap();
        let canonical = profile.to_canonical_toml().unwrap();
        assert_eq!(AudioProfile::from_toml(&canonical).unwrap(), profile);
    }

    #[test]
    fn documented_virtual_eight_by_eight_map_parses_and_round_trips() {
        let source = include_str!("../../../examples/audio/virtual-8x8.example.toml");
        let profile = AudioProfile::from_toml(source).unwrap();
        assert_eq!(profile.output.channels, 8);
        assert_eq!(
            profile
                .output
                .roles
                .iter()
                .filter(|role| role.binding.is_some())
                .count(),
            7
        );
        let canonical = profile.to_canonical_toml().unwrap();
        assert_eq!(AudioProfile::from_toml(&canonical).unwrap(), profile);
    }

    #[test]
    fn documented_split_clock_profile_parses_and_round_trips() {
        let source = include_str!("../../../examples/audio/split-clock.example.toml");
        let profile = AudioProfile::from_toml(source).unwrap();
        assert!(matches!(
            profile.clock,
            Some(AudioDuplexClockPolicy::IndependentBounded { .. })
        ));
        let canonical = profile.to_canonical_toml().unwrap();
        assert_eq!(AudioProfile::from_toml(&canonical).unwrap(), profile);
    }

    #[test]
    fn bus_binding_projects_to_the_existing_typed_audio_sink() {
        let binding = AudioChannelBinding {
            bus: "group/ensemble".to_owned(),
            bus_channel: AudioBusChannel::Left,
            polarity: AudioChannelPolarity::Normal,
        };
        let wiring = binding.wiring();
        assert_eq!(wiring.output_kind(), &PortKind::Audio);
        assert_eq!(
            wiring.terminal_sink(),
            Some(("group/ensemble", &PortKind::Audio))
        );
        assert_eq!(wiring.type_check(), Ok(()));
    }

    #[test]
    fn incomplete_stereo_binding_is_rejected() {
        let mut profile = profile();
        profile.output.roles[0].binding = Some(AudioChannelBinding {
            bus: "master".to_owned(),
            bus_channel: AudioBusChannel::Left,
            polarity: AudioChannelPolarity::Normal,
        });
        let error = profile.to_canonical_toml().unwrap_err();
        assert!(matches!(error, AudioProfileError::InvalidField { .. }));
    }

    #[test]
    fn prerelease_schema_one_is_rejected_without_a_compatibility_path() {
        let source = profile().to_canonical_toml().unwrap();
        let old = source.replace("schema_version = 3", "schema_version = 2");
        assert!(matches!(
            AudioProfile::from_toml(&old),
            Err(AudioProfileError::Schema {
                expected: 3,
                actual: 2
            })
        ));
    }

    #[test]
    fn exact_selection_is_deterministic_and_does_not_mutate_profile() {
        let profile = profile();
        let before = profile.clone();
        let a = device("main", false, vec![config("f32", 2, 48_000, 96_000)]);
        let c1 = catalog(vec![a.clone()]);
        let c2 = catalog(vec![a]);
        let first = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile,
            &AudioInvocationOverrides::default(),
            &c1,
        )
        .unwrap();
        let second = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile,
            &AudioInvocationOverrides::default(),
            &c2,
        )
        .unwrap();
        assert_eq!(first, second);
        assert!(first.fallbacks.is_empty());
        assert_eq!(profile, before);
    }

    #[test]
    fn precedence_records_source_profile_and_invocation_winners() {
        let profile = profile();
        let intent = AudioSourceIntent {
            minimum_output_channels: 4,
            ..AudioSourceIntent::default()
        };
        let overrides = AudioInvocationOverrides {
            output: AudioEndpointOverrides {
                sample_rate_hz: Some(44_100),
                channels: Some(3),
                ..AudioEndpointOverrides::default()
            },
            ..AudioInvocationOverrides::default()
        };
        let c = catalog(vec![device(
            "main",
            false,
            vec![config("f32", 4, 44_100, 44_100)],
        )]);
        let plan = resolve_and_negotiate(&intent, &profile, &overrides, &c).unwrap();
        assert!(matches!(
            plan.requested.output.channels.source,
            AudioFieldSource::SourceIntent { .. }
        ));
        assert!(matches!(
            plan.requested.output.sample_rate_hz.source,
            AudioFieldSource::Invocation { .. }
        ));
        assert!(matches!(
            plan.requested.output.device.source,
            AudioFieldSource::Profile { .. }
        ));
    }

    #[test]
    fn unstable_identity_is_rejected() {
        let mut unstable = device("main", false, vec![config("f32", 2, 48_000, 48_000)]);
        unstable.identity_stability = AudioIdentityStability::EnumerationScoped;
        let error = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile(),
            &AudioInvocationOverrides::default(),
            &catalog(vec![unstable]),
        )
        .unwrap_err();
        assert!(matches!(error, AudioProfileError::UnstableIdentity { .. }));
    }

    #[test]
    fn every_field_fallback_is_explicit_and_reported() {
        let mut profile = profile();
        profile.output.device.backend_device_id = "gone".to_owned();
        profile.fallback = AudioFallbackPolicy {
            device: AudioDeviceFallback::BackendDefault,
            sample_rate: SampleRateFallback::NearestSupported,
            buffer_size: BufferSizeFallback::BackendDefault,
            sample_format: SampleFormatFallback::FirstSupported,
            channels: ChannelFallback::SmallestSupportingRoles,
            input: AudioInputFallback::Reject,
        };
        let mut fallback_device = device("fallback", true, vec![config("i16", 4, 44_100, 44_100)]);
        fallback_device.configurations[0].buffer_range = AudioBufferRange::Unknown;
        let plan = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile,
            &AudioInvocationOverrides::default(),
            &catalog(vec![fallback_device]),
        )
        .unwrap();
        let actions = plan
            .fallbacks
            .iter()
            .map(|item| item.action)
            .collect::<Vec<_>>();
        assert_eq!(
            actions,
            vec![
                AudioFallbackAction::BackendDefaultDevice,
                AudioFallbackAction::FirstSupportedFormat,
                AudioFallbackAction::SmallestSupportingRoles,
                AudioFallbackAction::NearestSupportedRate,
                AudioFallbackAction::BackendDefaultBuffer
            ]
        );
    }

    #[test]
    fn output_channel_fallback_preserves_source_minimum_without_roles() {
        let mut profile = profile();
        profile.output.channels = 8;
        profile.output.roles.clear();
        profile.fallback.channels = ChannelFallback::SmallestSupportingRoles;
        let intent = AudioSourceIntent {
            minimum_output_channels: 2,
            ..AudioSourceIntent::default()
        };
        let plan = resolve_and_negotiate(
            &intent,
            &profile,
            &AudioInvocationOverrides::default(),
            &catalog(vec![device(
                "main",
                false,
                vec![
                    config("f32", 1, 48_000, 48_000),
                    config("f32", 2, 48_000, 48_000),
                ],
            )]),
        )
        .unwrap();
        assert_eq!(plan.requested.output.minimum_channels.value, 2);
        assert_eq!(plan.output.channels, 2);
    }

    #[test]
    fn input_channel_fallback_preserves_source_minimum_without_roles() {
        let mut profile = profile();
        profile.input = Some(request("capture"));
        profile.clock = Some(AudioDuplexClockPolicy::IndependentBounded {
            tuning: crate::AsyncBridgeTuning::default(),
        });
        let input_request = profile.input.as_mut().unwrap();
        input_request.channels = 8;
        input_request.roles.clear();
        profile.fallback.channels = ChannelFallback::SmallestSupportingRoles;

        let output = device("main", false, vec![config("f32", 2, 48_000, 48_000)]);
        let mut input = device(
            "capture",
            false,
            vec![
                config("f32", 1, 48_000, 48_000),
                config("f32", 2, 48_000, 48_000),
            ],
        );
        input.direction = AudioDirection::Input;
        for configuration in &mut input.configurations {
            configuration.direction = AudioDirection::Input;
        }
        let intent = AudioSourceIntent {
            minimum_input_channels: 2,
            ..AudioSourceIntent::default()
        };
        let plan = resolve_and_negotiate(
            &intent,
            &profile,
            &AudioInvocationOverrides::default(),
            &catalog(vec![output, input]),
        )
        .unwrap();
        assert_eq!(
            plan.requested
                .input
                .as_ref()
                .unwrap()
                .minimum_channels
                .value,
            2
        );
        assert_eq!(plan.input.as_ref().unwrap().channels, 2);
    }

    #[test]
    fn no_field_falls_back_silently() {
        let c = catalog(vec![device(
            "main",
            false,
            vec![config("i16", 2, 48_000, 48_000)],
        )]);
        let error = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile(),
            &AudioInvocationOverrides::default(),
            &c,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            AudioProfileError::UnsupportedField {
                field: AudioProfileField::SampleFormat,
                ..
            }
        ));
    }

    #[test]
    fn optional_input_disable_is_explicit_but_required_input_rejects() {
        let mut profile = profile();
        profile.input = Some(request("missing-input"));
        profile.clock = Some(AudioDuplexClockPolicy::IndependentBounded {
            tuning: crate::AsyncBridgeTuning::default(),
        });
        profile.fallback.input = AudioInputFallback::DisableInput;
        let c = catalog(vec![device(
            "main",
            false,
            vec![config("f32", 2, 48_000, 48_000)],
        )]);
        let plan = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile,
            &AudioInvocationOverrides::default(),
            &c,
        )
        .unwrap();
        assert!(plan.input.is_none());
        assert_eq!(
            plan.fallbacks.last().unwrap().action,
            AudioFallbackAction::DisableInput
        );
        let required = AudioSourceIntent {
            require_input: true,
            ..AudioSourceIntent::default()
        };
        assert!(
            resolve_and_negotiate(
                &required,
                &profile,
                &AudioInvocationOverrides::default(),
                &c
            )
            .is_err()
        );
    }

    #[test]
    fn output_only_request_rejects_a_duplex_clock_override() {
        let overrides = AudioInvocationOverrides {
            clock: Some(AudioDuplexClockPolicy::SharedDevice),
            ..AudioInvocationOverrides::default()
        };
        let error = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile(),
            &overrides,
            &catalog(vec![device(
                "main",
                false,
                vec![config("f32", 2, 48_000, 48_000)],
            )]),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            AudioProfileError::InvalidField { ref field, .. } if field == "clock"
        ));
    }

    #[test]
    fn role_bounds_are_enforced_after_precedence() {
        let overrides = AudioInvocationOverrides {
            output: AudioEndpointOverrides {
                channels: Some(1),
                ..AudioEndpointOverrides::default()
            },
            ..AudioInvocationOverrides::default()
        };
        let error = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile(),
            &overrides,
            &catalog(Vec::new()),
        )
        .unwrap_err();
        assert!(matches!(error, AudioProfileError::InvalidField { .. }));
    }

    #[test]
    fn fresh_catalog_revalidation_is_all_or_nothing() {
        let output = device("main", false, vec![config("f32", 2, 48_000, 48_000)]);
        let c = catalog(vec![output.clone()]);
        let plan = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile(),
            &AudioInvocationOverrides::default(),
            &c,
        )
        .unwrap();
        assert_eq!(plan.revalidate(&c), Ok(()));
        let mut drifted = output;
        drifted.configurations[0].max_sample_rate_hz = 44_100;
        assert!(matches!(
            plan.revalidate(&catalog(vec![drifted])),
            Err(AudioProfileError::PlanDrift { .. })
        ));
    }

    #[test]
    fn input_drift_rejects_the_complete_duplex_plan() {
        let output = device("main", false, vec![config("f32", 2, 48_000, 48_000)]);
        let mut input = device("capture", false, vec![config("f32", 2, 48_000, 48_000)]);
        input.direction = AudioDirection::Input;
        input.configurations[0].direction = AudioDirection::Input;
        let mut duplex_profile = profile();
        duplex_profile.input = Some(request("capture"));
        duplex_profile.clock = Some(AudioDuplexClockPolicy::IndependentBounded {
            tuning: crate::AsyncBridgeTuning::default(),
        });
        let initial_catalog = catalog(vec![output.clone(), input.clone()]);
        let plan = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &duplex_profile,
            &AudioInvocationOverrides::default(),
            &initial_catalog,
        )
        .unwrap();
        assert!(plan.input.is_some());

        input.configurations.clear();
        assert!(matches!(
            plan.revalidate(&catalog(vec![output, input])),
            Err(AudioProfileError::PlanDrift {
                direction: AudioDirection::Input,
                ..
            })
        ));
    }

    #[test]
    fn nearest_rate_uses_distance_not_numeric_order() {
        let mut profile = profile();
        profile.output.sample_rate_hz = 44_100;
        profile.fallback.sample_rate = SampleRateFallback::NearestSupported;
        let catalog = catalog(vec![device(
            "main",
            false,
            vec![
                config("f32", 2, 32_000, 32_000),
                config("f32", 2, 48_000, 48_000),
            ],
        )]);
        let plan = resolve_and_negotiate(
            &AudioSourceIntent::default(),
            &profile,
            &AudioInvocationOverrides::default(),
            &catalog,
        )
        .unwrap();
        assert_eq!(plan.output.sample_rate_hz, 48_000);
    }

    #[test]
    fn duplex_start_rolls_back_first_peer_when_second_fails() {
        let mut input = MockStartable::default();
        let mut output = MockStartable {
            fail: true,
            ..MockStartable::default()
        };
        assert!(start_transaction(Some(&mut input), &mut output).is_err());
        assert!(!input.started);
        assert_eq!(input.pauses, 1);
        assert_eq!(output.starts, 1);

        let mut failed_input = MockStartable {
            fail: true,
            ..MockStartable::default()
        };
        let mut untouched_output = MockStartable::default();
        assert!(start_transaction(Some(&mut failed_input), &mut untouched_output).is_err());
        assert_eq!(untouched_output.starts, 0);
    }
}
