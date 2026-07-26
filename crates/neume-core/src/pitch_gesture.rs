//! Target-independent continuous pitch gestures and audited realization.
//!
//! [`PitchGesture`] stores a semitone curve over a musical tick span. It does
//! not store MIDI pitch-bend integers, a synth bend range, or an MPE member
//! channel. Those decisions belong to [`PitchGestureTarget`] and
//! [`PitchGestureApproximation`], which must be supplied explicitly when the
//! gesture is realized.

use serde::{Deserialize, Serialize};

use crate::{CanonicalBytes, IdentityDomain, PitchBendEvent, SemanticId, Ticks};

const GESTURE_ID_DOMAIN: IdentityDomain = IdentityDomain::new("neume.pitch-gesture.v1");
const REALIZATION_ID_DOMAIN: IdentityDomain =
    IdentityDomain::new("neume.pitch-gesture-realization.v1");

/// Validation or realization failure for a continuous pitch gesture.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PitchGestureError {
    /// A gesture must begin on the canonical non-negative timeline.
    #[error("pitch gesture start tick must be non-negative")]
    NegativeStart,
    /// A gesture needs a non-empty span.
    #[error("pitch gesture duration must be positive")]
    NonPositiveDuration,
    /// MIDI channels are limited to `0..=15`.
    #[error("MIDI channel {0} is outside 0..=15")]
    InvalidChannel(u8),
    /// A requested channel is valid MIDI but absent from target capabilities.
    #[error("MIDI channel {0} is not available on this pitch gesture target")]
    ChannelUnavailable(u8),
    /// Ordinary MIDI must acknowledge channel-wide bend semantics.
    #[error("ordinary MIDI pitch gesture target requires an explicit channel scope")]
    MissingMidiScope,
    /// Built-in synth and MPE targets do not use ordinary MIDI scope.
    #[error("ordinary MIDI channel scope is invalid for this pitch gesture target")]
    UnexpectedMidiScope,
    /// A target needs at least one usable channel.
    #[error("pitch gesture target has no channels")]
    EmptyChannels,
    /// A curve needs at least two points, including phases zero and one.
    #[error("pitch gesture curve needs at least two points")]
    TooFewCurvePoints,
    /// Curve phases must be finite and lie in the normalized unit interval.
    #[error("pitch gesture curve phase {0} is outside the finite interval 0..=1")]
    InvalidPhase(f32),
    /// Curve points must advance strictly through normalized time.
    #[error("pitch gesture curve phases must be strictly increasing")]
    NonIncreasingPhases,
    /// Every semitone offset must be finite.
    #[error("pitch gesture semitone offset must be finite")]
    NonFiniteSemitones,
    /// Curves must cover the complete normalized span.
    #[error("pitch gesture curve must begin at phase 0 and end at phase 1")]
    IncompleteCurve,
    /// A pitch-bend range must be finite, positive, and MIDI representable.
    #[error("pitch-bend range {0} must be finite and in 0..=127.99 semitones")]
    InvalidBendRange(f32),
    /// Sampling needs at least two curve observations.
    #[error("pitch gesture approximation needs at least two samples")]
    TooFewSamples,
    /// The requested curve exceeds the declared target range and clipping was
    /// not authorized.
    #[error("pitch gesture needs {requested} semitones but target range is {available} semitones")]
    BendRangeExceeded {
        /// Largest absolute semitone offset in the requested samples.
        requested: f32,
        /// Symmetric range declared by the target.
        available: f32,
    },
}

/// One normalized point on a pitch curve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PitchGesturePoint {
    phase: f32,
    semitones: f32,
}

#[derive(Deserialize)]
struct RawPitchGesturePoint {
    phase: f32,
    semitones: f32,
}

impl TryFrom<RawPitchGesturePoint> for PitchGesturePoint {
    type Error = PitchGestureError;

    fn try_from(raw: RawPitchGesturePoint) -> Result<Self, Self::Error> {
        Self::new(raw.phase, raw.semitones)
    }
}

impl<'de> Deserialize<'de> for PitchGesturePoint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPitchGesturePoint::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PitchGesturePoint {
    /// Construct one finite curve point in normalized time.
    pub fn new(phase: f32, semitones: f32) -> Result<Self, PitchGestureError> {
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err(PitchGestureError::InvalidPhase(phase));
        }
        if !semitones.is_finite() {
            return Err(PitchGestureError::NonFiniteSemitones);
        }
        Ok(Self { phase, semitones })
    }

    /// Normalized position in the gesture span.
    #[must_use]
    pub const fn phase(self) -> f32 {
        self.phase
    }

    /// Pitch displacement from the host note in semitones.
    #[must_use]
    pub const fn semitones(self) -> f32 {
        self.semitones
    }
}

/// Interpolation between adjacent curve points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PitchCurveInterpolation {
    /// Constant-rate motion.
    Linear,
    /// Cubic smoothstep motion with zero slope at each control point.
    Smooth,
    /// Hold each point until the following point begins.
    Hold,
}

/// A complete, validated semitone curve over normalized time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PitchGestureCurve {
    points: Vec<PitchGesturePoint>,
    interpolation: PitchCurveInterpolation,
}

#[derive(Deserialize)]
struct RawPitchGestureCurve {
    points: Vec<PitchGesturePoint>,
    interpolation: PitchCurveInterpolation,
}

impl TryFrom<RawPitchGestureCurve> for PitchGestureCurve {
    type Error = PitchGestureError;

    fn try_from(raw: RawPitchGestureCurve) -> Result<Self, Self::Error> {
        Self::new(raw.points, raw.interpolation)
    }
}

impl<'de> Deserialize<'de> for PitchGestureCurve {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPitchGestureCurve::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PitchGestureCurve {
    /// Validate a piecewise curve.
    pub fn new(
        points: impl IntoIterator<Item = PitchGesturePoint>,
        interpolation: PitchCurveInterpolation,
    ) -> Result<Self, PitchGestureError> {
        let points = points.into_iter().collect::<Vec<_>>();
        if points.len() < 2 {
            return Err(PitchGestureError::TooFewCurvePoints);
        }
        if points.first().map(|point| point.phase()) != Some(0.0)
            || points.last().map(|point| point.phase()) != Some(1.0)
        {
            return Err(PitchGestureError::IncompleteCurve);
        }
        if points
            .windows(2)
            .any(|pair| pair[0].phase() >= pair[1].phase())
        {
            return Err(PitchGestureError::NonIncreasingPhases);
        }
        Ok(Self {
            points,
            interpolation,
        })
    }

    /// Construct a two-point linear curve.
    pub fn linear(from: f32, to: f32) -> Result<Self, PitchGestureError> {
        Self::new(
            [
                PitchGesturePoint::new(0.0, from)?,
                PitchGesturePoint::new(1.0, to)?,
            ],
            PitchCurveInterpolation::Linear,
        )
    }

    /// Construct a two-point smoothstep curve.
    pub fn smooth(from: f32, to: f32) -> Result<Self, PitchGestureError> {
        Self::new(
            [
                PitchGesturePoint::new(0.0, from)?,
                PitchGesturePoint::new(1.0, to)?,
            ],
            PitchCurveInterpolation::Smooth,
        )
    }

    /// Validated control points in semantic order.
    #[must_use]
    pub fn points(&self) -> &[PitchGesturePoint] {
        &self.points
    }

    /// Curve interpolation rule.
    #[must_use]
    pub const fn interpolation(&self) -> PitchCurveInterpolation {
        self.interpolation
    }

    /// Evaluate the curve at a normalized phase.
    #[must_use]
    pub fn sample(&self, phase: f32) -> f32 {
        let phase = phase.clamp(0.0, 1.0);
        let index = self
            .points
            .partition_point(|point| point.phase() < phase)
            .min(self.points.len() - 1);
        if index == 0 {
            return self.points[0].semitones();
        }
        let left = self.points[index - 1];
        let right = self.points[index];
        if (phase - right.phase()).abs() <= f32::EPSILON {
            return right.semitones();
        }
        let local = (phase - left.phase()) / (right.phase() - left.phase());
        let amount = match self.interpolation {
            PitchCurveInterpolation::Linear => local,
            PitchCurveInterpolation::Smooth => local * local * (3.0 - 2.0 * local),
            PitchCurveInterpolation::Hold => 0.0,
        };
        left.semitones() + (right.semitones() - left.semitones()) * amount
    }

    /// Largest absolute control-point displacement.
    #[must_use]
    pub fn peak_semitones(&self) -> f32 {
        self.points
            .iter()
            .map(|point| point.semitones().abs())
            .fold(0.0, f32::max)
    }
}

/// A target-independent continuous pitch gesture.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PitchGesture {
    start_tick: Ticks,
    duration_ticks: Ticks,
    source_channel: u8,
    source_pitch: u8,
    curve: PitchGestureCurve,
}

#[derive(Deserialize)]
struct RawPitchGesture {
    start_tick: Ticks,
    duration_ticks: Ticks,
    source_channel: u8,
    source_pitch: u8,
    curve: PitchGestureCurve,
}

impl TryFrom<RawPitchGesture> for PitchGesture {
    type Error = PitchGestureError;

    fn try_from(raw: RawPitchGesture) -> Result<Self, Self::Error> {
        Self::new(
            raw.start_tick,
            raw.duration_ticks,
            raw.source_channel,
            raw.source_pitch,
            raw.curve,
        )
    }
}

impl<'de> Deserialize<'de> for PitchGesture {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPitchGesture::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PitchGesture {
    /// Construct a validated gesture.
    pub fn new(
        start_tick: Ticks,
        duration_ticks: Ticks,
        source_channel: u8,
        source_pitch: u8,
        curve: PitchGestureCurve,
    ) -> Result<Self, PitchGestureError> {
        if start_tick < 0 {
            return Err(PitchGestureError::NegativeStart);
        }
        if duration_ticks <= 0 {
            return Err(PitchGestureError::NonPositiveDuration);
        }
        if source_channel > 15 {
            return Err(PitchGestureError::InvalidChannel(source_channel));
        }
        Ok(Self {
            start_tick,
            duration_ticks,
            source_channel,
            source_pitch,
            curve,
        })
    }

    /// Stable identity derived only from semantic gesture content.
    #[must_use]
    pub fn id(&self) -> SemanticId {
        let mut bytes = CanonicalBytes::new();
        bytes.push_i64("start_tick", self.start_tick);
        bytes.push_i64("duration_ticks", self.duration_ticks);
        bytes.push_u64("source_channel", u64::from(self.source_channel));
        bytes.push_u64("source_pitch", u64::from(self.source_pitch));
        bytes.push_u64(
            "interpolation",
            match self.curve.interpolation {
                PitchCurveInterpolation::Linear => 0,
                PitchCurveInterpolation::Smooth => 1,
                PitchCurveInterpolation::Hold => 2,
            },
        );
        for point in &self.curve.points {
            bytes.push_u64("phase", u64::from(point.phase().to_bits()));
            bytes.push_u64("semitones", u64::from(point.semitones().to_bits()));
        }
        SemanticId::from_content(GESTURE_ID_DOMAIN, &bytes)
    }

    /// Absolute start tick.
    #[must_use]
    pub const fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    /// Positive gesture duration.
    #[must_use]
    pub const fn duration_ticks(&self) -> Ticks {
        self.duration_ticks
    }

    /// Source voice channel before target-specific allocation.
    #[must_use]
    pub const fn source_channel(&self) -> u8 {
        self.source_channel
    }

    /// Source host pitch before target-specific channel allocation.
    #[must_use]
    pub const fn source_pitch(&self) -> u8 {
        self.source_pitch
    }

    /// Continuous semitone curve.
    #[must_use]
    pub const fn curve(&self) -> &PitchGestureCurve {
        &self.curve
    }

    /// Realize this intent against explicit capabilities and policy.
    pub fn realize(
        &self,
        target: &PitchGestureTarget,
        approximation: PitchGestureApproximation,
    ) -> Result<PitchGestureRealization, PitchGestureError> {
        let samples = approximation.samples;
        let requested_peak = self.curve.peak_semitones();
        let range = target.bend_range.semitones();
        if requested_peak > range && approximation.overflow == PitchRangeOverflow::Reject {
            return Err(PitchGestureError::BendRangeExceeded {
                requested: requested_peak,
                available: range,
            });
        }

        let channel = target.channel();
        let mut bends = Vec::with_capacity(usize::from(samples) + 1);
        let mut maximum_error = 0.0_f32;
        let mut clipped = false;
        for index in 0..samples {
            let phase = f32::from(index) / f32::from(samples - 1);
            let requested = self.curve.sample(phase);
            let bounded = requested.clamp(-range, range);
            clipped |= (requested - bounded).abs() > f32::EPSILON;
            let tick_offset = if index + 1 == samples {
                self.duration_ticks.saturating_sub(1)
            } else {
                self.duration_ticks * Ticks::from(index) / Ticks::from(samples - 1)
            };
            let bend = PitchBendEvent::from_semitones(
                self.start_tick + tick_offset,
                0,
                bounded,
                range,
                channel,
            );
            maximum_error = maximum_error.max((requested - bend.to_semitones(range)).abs());
            bends.push(bend);
        }
        bends.push(PitchBendEvent::neutral(
            self.start_tick.saturating_add(self.duration_ticks),
            channel,
        ));

        let evidence = PitchGestureEvidence::new(
            self.id(),
            target,
            approximation,
            requested_peak,
            clipped,
            maximum_error,
            bends.len(),
        );
        Ok(PitchGestureRealization { bends, evidence })
    }
}

/// A validated symmetric pitch-bend range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PitchBendRange(f32);

impl PitchBendRange {
    /// Validate a MIDI-representable pitch-bend range.
    pub fn new(semitones: f32) -> Result<Self, PitchGestureError> {
        if !semitones.is_finite() || semitones <= 0.0 || semitones > 127.99 {
            return Err(PitchGestureError::InvalidBendRange(semitones));
        }
        Ok(Self(semitones))
    }

    /// Symmetric range in semitones.
    #[must_use]
    pub const fn semitones(self) -> f32 {
        self.0
    }
}

impl<'de> Deserialize<'de> for PitchBendRange {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = f32::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

/// How ordinary MIDI channel-wide pitch bend may affect other notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MidiPitchScope {
    /// The caller guarantees that no other sounding note shares the channel.
    IsolatedChannel,
    /// The caller intentionally accepts channel-wide bending.
    ChannelWide,
}

/// Kind of target receiving a pitch gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PitchGestureTargetKind {
    /// Neume's built-in synth.
    BuiltInSynth,
    /// Conventional channel-wide MIDI.
    Midi,
    /// Per-note MPE member channel.
    Mpe,
}

/// Validated capabilities of one concrete pitch target.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PitchGestureTarget {
    kind: PitchGestureTargetKind,
    bend_range: PitchBendRange,
    channels: Vec<u8>,
    midi_scope: Option<MidiPitchScope>,
}

#[derive(Deserialize)]
struct RawPitchGestureTarget {
    kind: PitchGestureTargetKind,
    bend_range: PitchBendRange,
    channels: Vec<u8>,
    midi_scope: Option<MidiPitchScope>,
}

impl TryFrom<RawPitchGestureTarget> for PitchGestureTarget {
    type Error = PitchGestureError;

    fn try_from(raw: RawPitchGestureTarget) -> Result<Self, Self::Error> {
        if raw.kind == PitchGestureTargetKind::Midi && raw.midi_scope.is_none() {
            return Err(PitchGestureError::MissingMidiScope);
        }
        if raw.kind != PitchGestureTargetKind::Midi && raw.midi_scope.is_some() {
            return Err(PitchGestureError::UnexpectedMidiScope);
        }
        Self::new(raw.kind, raw.bend_range, raw.channels, raw.midi_scope)
    }
}

impl<'de> Deserialize<'de> for PitchGestureTarget {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPitchGestureTarget::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PitchGestureTarget {
    /// Declare built-in synth pitch capability for one channel.
    pub fn built_in_synth(
        channel: u8,
        bend_range: PitchBendRange,
    ) -> Result<Self, PitchGestureError> {
        Self::new(
            PitchGestureTargetKind::BuiltInSynth,
            bend_range,
            [channel],
            None,
        )
    }

    /// Declare ordinary MIDI pitch capability.
    ///
    /// `scope` is mandatory so channel-wide fallback is never implicit.
    pub fn midi(
        channel: u8,
        bend_range: PitchBendRange,
        scope: MidiPitchScope,
    ) -> Result<Self, PitchGestureError> {
        Self::new(
            PitchGestureTargetKind::Midi,
            bend_range,
            [channel],
            Some(scope),
        )
    }

    /// Declare MPE member channels available for per-note allocation.
    pub fn mpe(
        channels: impl IntoIterator<Item = u8>,
        bend_range: PitchBendRange,
    ) -> Result<Self, PitchGestureError> {
        Self::new(PitchGestureTargetKind::Mpe, bend_range, channels, None)
    }

    fn new(
        kind: PitchGestureTargetKind,
        bend_range: PitchBendRange,
        channels: impl IntoIterator<Item = u8>,
        midi_scope: Option<MidiPitchScope>,
    ) -> Result<Self, PitchGestureError> {
        let mut unique = Vec::new();
        for channel in channels {
            if !unique.contains(&channel) {
                unique.push(channel);
            }
        }
        let channels = unique;
        if channels.is_empty() {
            return Err(PitchGestureError::EmptyChannels);
        }
        for &channel in &channels {
            if channel > 15 {
                return Err(PitchGestureError::InvalidChannel(channel));
            }
        }
        Ok(Self {
            kind,
            bend_range,
            channels,
            midi_scope,
        })
    }

    /// Target family.
    #[must_use]
    pub const fn kind(&self) -> PitchGestureTargetKind {
        self.kind
    }

    /// Declared symmetric bend range.
    #[must_use]
    pub const fn bend_range(&self) -> PitchBendRange {
        self.bend_range
    }

    /// Validated target channels.
    #[must_use]
    pub fn channels(&self) -> &[u8] {
        &self.channels
    }

    /// Explicit ordinary MIDI sharing decision, when applicable.
    #[must_use]
    pub const fn midi_scope(&self) -> Option<MidiPitchScope> {
        self.midi_scope
    }

    /// Select one concrete channel from these capabilities.
    pub fn assigned_channel(&self, channel: u8) -> Result<Self, PitchGestureError> {
        if !self.channels.contains(&channel) {
            return Err(PitchGestureError::ChannelUnavailable(channel));
        }
        Ok(Self {
            kind: self.kind,
            bend_range: self.bend_range,
            channels: vec![channel],
            midi_scope: self.midi_scope,
        })
    }

    fn channel(&self) -> u8 {
        self.channels[0]
    }
}

/// Behavior when a curve exceeds target pitch-bend range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PitchRangeOverflow {
    /// Refuse the realization.
    Reject,
    /// Clip explicitly and record the loss in evidence.
    Clamp,
}

/// Explicit finite approximation of a continuous curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct PitchGestureApproximation {
    samples: u16,
    overflow: PitchRangeOverflow,
}

#[derive(Deserialize)]
struct RawPitchGestureApproximation {
    samples: u16,
    overflow: PitchRangeOverflow,
}

impl TryFrom<RawPitchGestureApproximation> for PitchGestureApproximation {
    type Error = PitchGestureError;

    fn try_from(raw: RawPitchGestureApproximation) -> Result<Self, Self::Error> {
        Self::new(raw.samples, raw.overflow)
    }
}

impl<'de> Deserialize<'de> for PitchGestureApproximation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPitchGestureApproximation::deserialize(deserializer)?;
        Self::try_from(raw).map_err(serde::de::Error::custom)
    }
}

impl PitchGestureApproximation {
    /// Validate a sampling and range policy.
    pub fn new(samples: u16, overflow: PitchRangeOverflow) -> Result<Self, PitchGestureError> {
        if samples < 2 {
            return Err(PitchGestureError::TooFewSamples);
        }
        Ok(Self { samples, overflow })
    }

    /// Number of curve observations before the final neutral reset.
    #[must_use]
    pub const fn samples(self) -> u16 {
        self.samples
    }

    /// Range overflow behavior.
    #[must_use]
    pub const fn overflow(self) -> PitchRangeOverflow {
        self.overflow
    }
}

/// Stable, inspectable proof of one target-specific realization decision.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PitchGestureEvidence {
    realization_id: SemanticId,
    gesture_id: SemanticId,
    target_kind: PitchGestureTargetKind,
    channel: u8,
    bend_range: PitchBendRange,
    midi_scope: Option<MidiPitchScope>,
    approximation: PitchGestureApproximation,
    requested_peak_semitones: f32,
    clipped: bool,
    maximum_error_semitones: f32,
    emitted_events: usize,
}

impl PitchGestureEvidence {
    fn new(
        gesture_id: SemanticId,
        target: &PitchGestureTarget,
        approximation: PitchGestureApproximation,
        requested_peak_semitones: f32,
        clipped: bool,
        maximum_error_semitones: f32,
        emitted_events: usize,
    ) -> Self {
        let mut bytes = CanonicalBytes::new();
        bytes.push_id("gesture_id", gesture_id);
        bytes.push_u64("target_kind", target.kind as u64);
        bytes.push_u64("channel", u64::from(target.channel()));
        bytes.push_u64(
            "bend_range",
            u64::from(target.bend_range.semitones().to_bits()),
        );
        bytes.push_u64("samples", u64::from(approximation.samples));
        bytes.push_u64("overflow", approximation.overflow as u64);
        bytes.push_u64(
            "midi_scope",
            match target.midi_scope {
                None => 0,
                Some(MidiPitchScope::IsolatedChannel) => 1,
                Some(MidiPitchScope::ChannelWide) => 2,
            },
        );
        bytes.push_bool("clipped", clipped);
        let realization_id = SemanticId::from_content(REALIZATION_ID_DOMAIN, &bytes);
        Self {
            realization_id,
            gesture_id,
            target_kind: target.kind,
            channel: target.channel(),
            bend_range: target.bend_range,
            midi_scope: target.midi_scope,
            approximation,
            requested_peak_semitones,
            clipped,
            maximum_error_semitones,
            emitted_events,
        }
    }

    /// Stable identity of this realization decision.
    #[must_use]
    pub const fn realization_id(&self) -> SemanticId {
        self.realization_id
    }

    /// Stable identity of the source gesture.
    #[must_use]
    pub const fn gesture_id(&self) -> SemanticId {
        self.gesture_id
    }

    /// Target family.
    #[must_use]
    pub const fn target_kind(&self) -> PitchGestureTargetKind {
        self.target_kind
    }

    /// Assigned MIDI-shaped channel.
    #[must_use]
    pub const fn channel(&self) -> u8 {
        self.channel
    }

    /// Declared target range.
    #[must_use]
    pub const fn bend_range(&self) -> PitchBendRange {
        self.bend_range
    }

    /// Explicit ordinary MIDI sharing policy.
    #[must_use]
    pub const fn midi_scope(&self) -> Option<MidiPitchScope> {
        self.midi_scope
    }

    /// Sampling and overflow policy.
    #[must_use]
    pub const fn approximation(&self) -> PitchGestureApproximation {
        self.approximation
    }

    /// Largest requested displacement.
    #[must_use]
    pub const fn requested_peak_semitones(&self) -> f32 {
        self.requested_peak_semitones
    }

    /// Whether explicit clamping changed the requested curve.
    #[must_use]
    pub const fn clipped(&self) -> bool {
        self.clipped
    }

    /// Largest observed clipping plus MIDI quantization error.
    #[must_use]
    pub const fn maximum_error_semitones(&self) -> f32 {
        self.maximum_error_semitones
    }

    /// Number of emitted low-level bend events, including neutral reset.
    #[must_use]
    pub const fn emitted_events(&self) -> usize {
        self.emitted_events
    }
}

/// Low-level bend stream plus the evidence that explains it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PitchGestureRealization {
    bends: Vec<PitchBendEvent>,
    evidence: PitchGestureEvidence,
}

impl PitchGestureRealization {
    /// Target-specific pitch-bend updates.
    #[must_use]
    pub fn bends(&self) -> &[PitchBendEvent] {
        &self.bends
    }

    /// Stable realization evidence.
    #[must_use]
    pub const fn evidence(&self) -> &PitchGestureEvidence {
        &self.evidence
    }

    /// Consume the result into its bend stream and evidence.
    #[must_use]
    pub fn into_parts(self) -> (Vec<PitchBendEvent>, PitchGestureEvidence) {
        (self.bends, self.evidence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glide() -> PitchGesture {
        PitchGesture::new(
            120,
            480,
            3,
            60,
            PitchGestureCurve::smooth(0.0, 1.0).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn curves_validate_complete_strictly_ordered_time() {
        let incomplete = PitchGestureCurve::new(
            [
                PitchGesturePoint::new(0.1, 0.0).unwrap(),
                PitchGesturePoint::new(1.0, 1.0).unwrap(),
            ],
            PitchCurveInterpolation::Linear,
        );
        assert_eq!(incomplete.unwrap_err(), PitchGestureError::IncompleteCurve);

        let reversed = PitchGestureCurve::new(
            [
                PitchGesturePoint::new(0.0, 0.0).unwrap(),
                PitchGesturePoint::new(0.8, 1.0).unwrap(),
                PitchGesturePoint::new(0.7, 0.5).unwrap(),
                PitchGesturePoint::new(1.0, 0.0).unwrap(),
            ],
            PitchCurveInterpolation::Linear,
        );
        assert_eq!(
            reversed.unwrap_err(),
            PitchGestureError::NonIncreasingPhases
        );
    }

    #[test]
    fn semantic_identity_is_stable_and_content_sensitive() {
        let left = glide();
        let right = glide();
        assert_eq!(left.id(), right.id());
        let changed = PitchGesture::new(
            121,
            480,
            3,
            60,
            PitchGestureCurve::smooth(0.0, 1.0).unwrap(),
        )
        .unwrap();
        assert_ne!(left.id(), changed.id());
    }

    #[test]
    fn unsupported_range_is_rejected_without_silent_clipping() {
        let gesture =
            PitchGesture::new(0, 480, 0, 60, PitchGestureCurve::linear(0.0, 3.0).unwrap()).unwrap();
        let target =
            PitchGestureTarget::built_in_synth(0, PitchBendRange::new(2.0).unwrap()).unwrap();
        let error = gesture
            .realize(
                &target,
                PitchGestureApproximation::new(8, PitchRangeOverflow::Reject).unwrap(),
            )
            .unwrap_err();
        assert!(matches!(error, PitchGestureError::BendRangeExceeded { .. }));
    }

    #[test]
    fn explicit_clamping_is_visible_in_evidence() {
        let gesture =
            PitchGesture::new(0, 480, 0, 60, PitchGestureCurve::linear(0.0, 3.0).unwrap()).unwrap();
        let target = PitchGestureTarget::midi(
            4,
            PitchBendRange::new(2.0).unwrap(),
            MidiPitchScope::ChannelWide,
        )
        .unwrap();
        let realized = gesture
            .realize(
                &target,
                PitchGestureApproximation::new(8, PitchRangeOverflow::Clamp).unwrap(),
            )
            .unwrap();
        assert!(realized.evidence().clipped());
        assert_eq!(
            realized.evidence().midi_scope(),
            Some(MidiPitchScope::ChannelWide)
        );
        assert_eq!(realized.bends().last().unwrap().value(), 0);
    }

    #[test]
    fn deserialization_cannot_bypass_curve_validation() {
        let invalid = r#"{
            "start_tick": 0,
            "duration_ticks": 480,
            "source_channel": 0,
            "source_pitch": 60,
            "curve": {
                "points": [
                    {"phase": 0.2, "semitones": 0.0},
                    {"phase": 1.0, "semitones": 1.0}
                ],
                "interpolation": "Linear"
            }
        }"#;
        assert!(serde_json::from_str::<PitchGesture>(invalid).is_err());
    }

    #[test]
    fn deserialization_cannot_invent_ordinary_midi_scope() {
        let invalid = r#"{
            "kind": "Midi",
            "bend_range": 2.0,
            "channels": [0],
            "midi_scope": null
        }"#;
        assert!(serde_json::from_str::<PitchGestureTarget>(invalid).is_err());
    }
}
