//! Pure metadata for discoverable control endpoints.
//!
//! The endpoint namespace is an immutable projection over identities and
//! metadata owned elsewhere. It deliberately has no current value, revision,
//! transport handle, mapping evaluator, device handle, or protocol-specific
//! identity. Protocol and application adapters can validate a transient
//! [`EndpointValue`] against a descriptor, then lower the write to the owning
//! operation.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

use crate::PortKind;

/// A canonical absolute endpoint path.
///
/// Paths are sequences of nonempty owner-derived identity segments. Their
/// string form begins with `/` and percent-encodes every byte outside the URI
/// unreserved set. Uppercase hexadecimal digits make the representation
/// unique, including for Unicode owner identities.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndpointPath {
    segments: Vec<String>,
}

impl EndpointPath {
    /// Build a path from existing owner identity segments.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointPathError`] when there are no segments or a segment
    /// is empty or contains a control character.
    pub fn from_segments<I, S>(segments: I) -> Result<Self, EndpointPathError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let segments = segments.into_iter().map(Into::into).collect::<Vec<_>>();
        if segments.is_empty() {
            return Err(EndpointPathError::EmptyPath);
        }
        for (index, segment) in segments.iter().enumerate() {
            validate_segment(index, segment)?;
        }
        Ok(Self { segments })
    }

    /// Borrow the decoded owner identity segments.
    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// Return a new path with one owner identity segment appended.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointPathError`] when `segment` is empty or contains a
    /// control character.
    pub fn joined(&self, segment: impl Into<String>) -> Result<Self, EndpointPathError> {
        let segment = segment.into();
        validate_segment(self.segments.len(), &segment)?;
        let mut segments = self.segments.clone();
        segments.push(segment);
        Ok(Self { segments })
    }
}

impl fmt::Display for EndpointPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for segment in &self.segments {
            f.write_str("/")?;
            write_segment(f, segment)?;
        }
        Ok(())
    }
}

impl FromStr for EndpointPath {
    type Err = EndpointPathError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        let Some(encoded) = source.strip_prefix('/') else {
            return Err(EndpointPathError::NotAbsolute);
        };
        if encoded.is_empty() {
            return Err(EndpointPathError::EmptyPath);
        }

        let mut segments = Vec::new();
        for (index, segment) in encoded.split('/').enumerate() {
            if segment.is_empty() {
                return Err(EndpointPathError::InvalidSegment {
                    index,
                    reason: "segment is empty",
                });
            }
            let decoded = decode_segment(index, segment)?;
            validate_segment(index, &decoded)?;
            segments.push(decoded);
        }

        let path = Self { segments };
        if path.to_string() != source {
            return Err(EndpointPathError::NonCanonical);
        }
        Ok(path)
    }
}

impl Serialize for EndpointPath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for EndpointPath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let source = String::deserialize(deserializer)?;
        source.parse().map_err(serde::de::Error::custom)
    }
}

/// Invalid endpoint path syntax or identity content.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EndpointPathError {
    /// An endpoint path requires at least one identity segment.
    #[error("endpoint path must contain at least one segment")]
    EmptyPath,
    /// The serialized form did not begin with `/`.
    #[error("endpoint path must be absolute")]
    NotAbsolute,
    /// One decoded identity segment was invalid.
    #[error("endpoint path segment {index} is invalid: {reason}")]
    InvalidSegment {
        /// Zero-based segment position.
        index: usize,
        /// Stable validation reason.
        reason: &'static str,
    },
    /// A percent escape was missing or malformed.
    #[error("endpoint path segment {index} has an invalid percent escape at byte {offset}")]
    InvalidEscape {
        /// Zero-based segment position.
        index: usize,
        /// Byte position inside the encoded segment.
        offset: usize,
    },
    /// A decoded segment was not valid UTF-8.
    #[error("endpoint path segment {index} is not valid UTF-8")]
    InvalidUtf8 {
        /// Zero-based segment position.
        index: usize,
    },
    /// The string was decodable but not the unique canonical representation.
    #[error("endpoint path is not canonically encoded")]
    NonCanonical,
}

/// Scalar shape accepted or reported by an endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EndpointValueKind {
    /// Momentary operation with no payload.
    Trigger,
    /// Boolean value.
    Boolean,
    /// Signed integral value.
    Integer,
    /// Floating-point value.
    Float,
    /// UTF-8 text value.
    Text,
    /// One symbolic value from an ordered, nonempty owner-provided set.
    Enum {
        /// Accepted symbols in owner-defined display order.
        choices: Vec<String>,
    },
}

/// One transient value supplied to endpoint write validation.
///
/// Values are intentionally separate from [`EndpointDescriptor`] and
/// [`EndpointNamespace`], which can therefore never become a control-state
/// store.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum EndpointValue {
    /// Fire a momentary operation.
    Trigger,
    /// Boolean value.
    Boolean(bool),
    /// Signed integral value.
    Integer(i64),
    /// Floating-point value.
    Float(f64),
    /// UTF-8 text value.
    Text(String),
    /// Symbolic enum value.
    Enum(String),
}

impl EndpointValue {
    fn kind_name(&self) -> &'static str {
        match self {
            Self::Trigger => "trigger",
            Self::Boolean(_) => "boolean",
            Self::Integer(_) => "integer",
            Self::Float(_) => "float",
            Self::Text(_) => "text",
            Self::Enum(_) => "enum",
        }
    }
}

/// Inclusive numeric bounds and an optional positive step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointRange {
    minimum: f64,
    maximum: f64,
    step: Option<f64>,
}

impl<'de> Deserialize<'de> for EndpointRange {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct WireRange {
            minimum: f64,
            maximum: f64,
            step: Option<f64>,
        }

        let wire = WireRange::deserialize(deserializer)?;
        Self::new(wire.minimum, wire.maximum, wire.step).map_err(serde::de::Error::custom)
    }
}

impl EndpointRange {
    /// Construct finite inclusive bounds.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointMetadataError`] for non-finite or reversed bounds,
    /// or for a non-finite or non-positive step.
    pub fn new(
        minimum: f64,
        maximum: f64,
        step: Option<f64>,
    ) -> Result<Self, EndpointMetadataError> {
        if !minimum.is_finite() || !maximum.is_finite() {
            return Err(EndpointMetadataError::NonFiniteRange);
        }
        if minimum > maximum {
            return Err(EndpointMetadataError::ReversedRange);
        }
        if step.is_some_and(|value| !value.is_finite() || value <= 0.0) {
            return Err(EndpointMetadataError::InvalidStep);
        }
        Ok(Self {
            minimum,
            maximum,
            step,
        })
    }

    /// Inclusive lower bound.
    #[must_use]
    pub const fn minimum(self) -> f64 {
        self.minimum
    }

    /// Inclusive upper bound.
    #[must_use]
    pub const fn maximum(self) -> f64 {
        self.maximum
    }

    /// Positive value step, when the owner declares one.
    #[must_use]
    pub const fn step(self) -> Option<f64> {
        self.step
    }
}

/// Opaque owner-provided unit name.
///
/// The namespace does not maintain a second unit taxonomy. Examples include
/// `bpm`, `dB`, `Hz`, `seconds`, and `quarter_note_beats`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct EndpointUnit(String);

impl EndpointUnit {
    /// Construct a nonempty unit without leading, trailing, or control
    /// whitespace.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointMetadataError::InvalidUnit`] for invalid text.
    pub fn new(unit: impl Into<String>) -> Result<Self, EndpointMetadataError> {
        let unit = unit.into();
        if unit.is_empty() || unit.trim() != unit || unit.chars().any(char::is_control) {
            return Err(EndpointMetadataError::InvalidUnit);
        }
        Ok(Self(unit))
    }

    /// Borrow the owner-provided unit name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for EndpointUnit {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let unit = String::deserialize(deserializer)?;
        Self::new(unit).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for EndpointUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether an endpoint can be read, written, or both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointAccess {
    /// Metadata describes a readable owner value.
    ReadOnly,
    /// Metadata describes a write-only operation or trigger.
    WriteOnly,
    /// Metadata describes an owner value that supports reads and writes.
    ReadWrite,
}

impl EndpointAccess {
    /// Whether the owner supports reading this endpoint.
    #[must_use]
    pub const fn can_read(self) -> bool {
        matches!(self, Self::ReadOnly | Self::ReadWrite)
    }

    /// Whether the owner supports writing this endpoint.
    #[must_use]
    pub const fn can_write(self) -> bool {
        matches!(self, Self::WriteOnly | Self::ReadWrite)
    }
}

/// Immutable metadata projected from one owner-backed control endpoint.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointDescriptor {
    path: EndpointPath,
    label: String,
    port_kind: Option<PortKind>,
    value_kind: EndpointValueKind,
    range: Option<EndpointRange>,
    unit: Option<EndpointUnit>,
    access: EndpointAccess,
}

impl<'de> Deserialize<'de> for EndpointDescriptor {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct WireDescriptor {
            path: EndpointPath,
            label: String,
            port_kind: Option<PortKind>,
            value_kind: EndpointValueKind,
            range: Option<EndpointRange>,
            unit: Option<EndpointUnit>,
            access: EndpointAccess,
        }

        let wire = WireDescriptor::deserialize(deserializer)?;
        let mut descriptor = Self::new(wire.path, wire.label, wire.value_kind, wire.access)
            .map_err(serde::de::Error::custom)?;
        if let Some(port_kind) = wire.port_kind {
            descriptor = descriptor.with_port_kind(port_kind);
        }
        if let Some(range) = wire.range {
            descriptor = descriptor
                .with_range(range)
                .map_err(serde::de::Error::custom)?;
        }
        if let Some(unit) = wire.unit {
            descriptor = descriptor.with_unit(unit);
        }
        Ok(descriptor)
    }
}

impl EndpointDescriptor {
    /// Construct the required descriptor metadata.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointMetadataError`] for an empty label, duplicate or
    /// empty enum choice, or a trigger endpoint that is not writable.
    pub fn new(
        path: EndpointPath,
        label: impl Into<String>,
        value_kind: EndpointValueKind,
        access: EndpointAccess,
    ) -> Result<Self, EndpointMetadataError> {
        let label = label.into();
        if label.is_empty() || label.trim() != label || label.chars().any(char::is_control) {
            return Err(EndpointMetadataError::InvalidLabel);
        }
        validate_value_kind(&value_kind)?;
        if matches!(value_kind, EndpointValueKind::Trigger) && !access.can_write() {
            return Err(EndpointMetadataError::UnreadableTrigger);
        }
        Ok(Self {
            path,
            label,
            port_kind: None,
            value_kind,
            range: None,
            unit: None,
            access,
        })
    }

    /// Attach the existing typed-port carrier classification.
    #[must_use]
    pub fn with_port_kind(mut self, port_kind: PortKind) -> Self {
        self.port_kind = Some(port_kind);
        self
    }

    /// Attach owner-provided numeric bounds.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointMetadataError::RangeOnNonNumeric`] when the value
    /// kind is not numeric, or [`EndpointMetadataError::FractionalIntegerRange`]
    /// when integer metadata contains fractional bounds or a fractional step.
    pub fn with_range(mut self, range: EndpointRange) -> Result<Self, EndpointMetadataError> {
        match self.value_kind {
            EndpointValueKind::Integer => {
                let integral = range.minimum.fract() == 0.0
                    && range.maximum.fract() == 0.0
                    && range.step.is_none_or(|step| step.fract() == 0.0);
                if !integral {
                    return Err(EndpointMetadataError::FractionalIntegerRange);
                }
            }
            EndpointValueKind::Float => {}
            _ => return Err(EndpointMetadataError::RangeOnNonNumeric),
        }
        self.range = Some(range);
        Ok(self)
    }

    /// Attach an owner-provided unit.
    #[must_use]
    pub fn with_unit(mut self, unit: EndpointUnit) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Canonical owner-derived endpoint path.
    #[must_use]
    pub const fn path(&self) -> &EndpointPath {
        &self.path
    }

    /// Human-readable owner-provided label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Existing typed-port carrier classification, when applicable.
    #[must_use]
    pub const fn port_kind(&self) -> Option<&PortKind> {
        self.port_kind.as_ref()
    }

    /// Scalar shape accepted or reported by the owner.
    #[must_use]
    pub const fn value_kind(&self) -> &EndpointValueKind {
        &self.value_kind
    }

    /// Owner-provided numeric bounds, when applicable.
    #[must_use]
    pub const fn range(&self) -> Option<EndpointRange> {
        self.range
    }

    /// Owner-provided unit, when applicable.
    #[must_use]
    pub const fn unit(&self) -> Option<&EndpointUnit> {
        self.unit.as_ref()
    }

    /// Owner-provided access mode.
    #[must_use]
    pub const fn access(&self) -> EndpointAccess {
        self.access
    }

    /// Validate a transient write without storing it.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointWriteError`] when the endpoint is not writable, the
    /// value shape differs, or a numeric or enum constraint is violated.
    pub fn validate_write(&self, value: &EndpointValue) -> Result<(), EndpointWriteError> {
        if !self.access.can_write() {
            return Err(EndpointWriteError::ReadOnly);
        }

        match (&self.value_kind, value) {
            (EndpointValueKind::Trigger, EndpointValue::Trigger)
            | (EndpointValueKind::Boolean, EndpointValue::Boolean(_))
            | (EndpointValueKind::Text, EndpointValue::Text(_)) => Ok(()),
            (EndpointValueKind::Integer, EndpointValue::Integer(value)) => {
                self.validate_numeric(*value as f64)
            }
            (EndpointValueKind::Float, EndpointValue::Float(value)) => {
                if !value.is_finite() {
                    return Err(EndpointWriteError::NonFinite);
                }
                self.validate_numeric(*value)
            }
            (EndpointValueKind::Enum { choices }, EndpointValue::Enum(value)) => {
                if choices.iter().any(|choice| choice == value) {
                    Ok(())
                } else {
                    Err(EndpointWriteError::UnknownChoice(value.clone()))
                }
            }
            _ => Err(EndpointWriteError::WrongKind {
                expected: value_kind_name(&self.value_kind),
                actual: value.kind_name(),
            }),
        }
    }

    fn validate_numeric(&self, value: f64) -> Result<(), EndpointWriteError> {
        let Some(range) = self.range else {
            return Ok(());
        };
        if value < range.minimum || value > range.maximum {
            return Err(EndpointWriteError::OutOfRange {
                minimum: range.minimum,
                maximum: range.maximum,
                actual: value,
            });
        }
        if let Some(step) = range.step {
            let steps = (value - range.minimum) / step;
            let tolerance = f64::EPSILON * steps.abs().max(1.0) * 8.0;
            if (steps - steps.round()).abs() > tolerance {
                return Err(EndpointWriteError::OffStep {
                    step,
                    actual: value,
                });
            }
        }
        Ok(())
    }
}

/// Invalid static endpoint metadata.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum EndpointMetadataError {
    /// The label was empty, padded, or contained a control character.
    #[error("endpoint label must be nonempty, trimmed, and free of control characters")]
    InvalidLabel,
    /// An enum did not contain at least one unique, nonempty choice.
    #[error("endpoint enum choices must be nonempty and unique")]
    InvalidEnumChoices,
    /// A trigger was marked read-only.
    #[error("trigger endpoints must be writable")]
    UnreadableTrigger,
    /// A numeric bound was NaN or infinite.
    #[error("endpoint range bounds must be finite")]
    NonFiniteRange,
    /// The lower numeric bound exceeded the upper bound.
    #[error("endpoint range minimum exceeds maximum")]
    ReversedRange,
    /// A step was NaN, infinite, zero, or negative.
    #[error("endpoint range step must be finite and positive")]
    InvalidStep,
    /// Numeric bounds were attached to a nonnumeric endpoint.
    #[error("endpoint ranges are valid only for integer and float endpoints")]
    RangeOnNonNumeric,
    /// Integer metadata contained a fractional bound or step.
    #[error("integer endpoint bounds and step must be integral")]
    FractionalIntegerRange,
    /// A unit was empty, padded, or contained a control character.
    #[error("endpoint unit must be nonempty, trimmed, and free of control characters")]
    InvalidUnit,
}

/// Failure to validate a transient endpoint write.
#[derive(Clone, Debug, Error, PartialEq)]
pub enum EndpointWriteError {
    /// The endpoint does not permit writes.
    #[error("endpoint is read-only")]
    ReadOnly,
    /// The transient value had the wrong scalar shape.
    #[error("endpoint expects {expected}, received {actual}")]
    WrongKind {
        /// Descriptor scalar kind.
        expected: &'static str,
        /// Supplied scalar kind.
        actual: &'static str,
    },
    /// A floating-point write was NaN or infinite.
    #[error("endpoint float write must be finite")]
    NonFinite,
    /// A numeric write was outside the inclusive owner-provided range.
    #[error("endpoint value {actual} is outside [{minimum}, {maximum}]")]
    OutOfRange {
        /// Inclusive lower bound.
        minimum: f64,
        /// Inclusive upper bound.
        maximum: f64,
        /// Supplied value.
        actual: f64,
    },
    /// A numeric write was not aligned to the owner-provided step.
    #[error("endpoint value {actual} is not aligned to step {step}")]
    OffStep {
        /// Positive declared step.
        step: f64,
        /// Supplied value.
        actual: f64,
    },
    /// A symbolic write was not one of the owner-provided choices.
    #[error("unknown endpoint enum choice `{0}`")]
    UnknownChoice(String),
}

/// Canonically ordered, duplicate-free endpoint metadata.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EndpointNamespace {
    endpoints: Vec<EndpointDescriptor>,
}

impl<'de> Deserialize<'de> for EndpointNamespace {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct WireNamespace {
            endpoints: Vec<EndpointDescriptor>,
        }

        let wire = WireNamespace::deserialize(deserializer)?;
        Self::new(wire.endpoints).map_err(serde::de::Error::custom)
    }
}

impl EndpointNamespace {
    /// Normalize descriptors by path and reject ambiguous owner identities.
    ///
    /// # Errors
    ///
    /// Returns [`EndpointNamespaceError::DuplicatePath`] if two projected
    /// owners produce the same path.
    pub fn new(mut endpoints: Vec<EndpointDescriptor>) -> Result<Self, EndpointNamespaceError> {
        endpoints.sort_by(|left, right| left.path.cmp(&right.path));
        for pair in endpoints.windows(2) {
            if pair[0].path == pair[1].path {
                return Err(EndpointNamespaceError::DuplicatePath(pair[0].path.clone()));
            }
        }
        Ok(Self { endpoints })
    }

    /// Borrow descriptors in canonical path order.
    #[must_use]
    pub fn endpoints(&self) -> &[EndpointDescriptor] {
        &self.endpoints
    }

    /// Find the unique descriptor at `path`.
    #[must_use]
    pub fn get(&self, path: &EndpointPath) -> Option<&EndpointDescriptor> {
        self.endpoints
            .binary_search_by(|descriptor| descriptor.path.cmp(path))
            .ok()
            .map(|index| &self.endpoints[index])
    }

    /// Number of projected endpoints.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.endpoints.len()
    }

    /// Whether the projection contains no endpoints.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.endpoints.is_empty()
    }
}

/// Failure to construct an unambiguous namespace.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EndpointNamespaceError {
    /// Two projected owners produced the same path.
    #[error("duplicate endpoint path `{0}`")]
    DuplicatePath(EndpointPath),
}

fn validate_segment(index: usize, segment: &str) -> Result<(), EndpointPathError> {
    if segment.is_empty() {
        return Err(EndpointPathError::InvalidSegment {
            index,
            reason: "segment is empty",
        });
    }
    if segment.chars().any(char::is_control) {
        return Err(EndpointPathError::InvalidSegment {
            index,
            reason: "segment contains a control character",
        });
    }
    Ok(())
}

fn write_segment(f: &mut fmt::Formatter<'_>, segment: &str) -> fmt::Result {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in segment.bytes() {
        if is_unreserved(byte) {
            f.write_str(char::from(byte).encode_utf8(&mut [0; 4]))?;
        } else {
            let encoded = [b'%', HEX[(byte >> 4) as usize], HEX[(byte & 0x0F) as usize]];
            let encoded = std::str::from_utf8(&encoded).map_err(|_| fmt::Error)?;
            f.write_str(encoded)?;
        }
    }
    Ok(())
}

const fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

fn decode_segment(index: usize, encoded: &str) -> Result<String, EndpointPathError> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    while offset < bytes.len() {
        if bytes[offset] == b'%' {
            if offset + 2 >= bytes.len() {
                return Err(EndpointPathError::InvalidEscape { index, offset });
            }
            let Some(high) = decode_hex(bytes[offset + 1]) else {
                return Err(EndpointPathError::InvalidEscape { index, offset });
            };
            let Some(low) = decode_hex(bytes[offset + 2]) else {
                return Err(EndpointPathError::InvalidEscape { index, offset });
            };
            decoded.push((high << 4) | low);
            offset += 3;
        } else {
            decoded.push(bytes[offset]);
            offset += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| EndpointPathError::InvalidUtf8 { index })
}

const fn decode_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn validate_value_kind(value_kind: &EndpointValueKind) -> Result<(), EndpointMetadataError> {
    let EndpointValueKind::Enum { choices } = value_kind else {
        return Ok(());
    };
    if choices.is_empty()
        || choices
            .iter()
            .any(|choice| choice.is_empty() || choice.chars().any(char::is_control))
    {
        return Err(EndpointMetadataError::InvalidEnumChoices);
    }
    let mut canonical = choices.clone();
    canonical.sort();
    canonical.dedup();
    if canonical.len() != choices.len() {
        return Err(EndpointMetadataError::InvalidEnumChoices);
    }
    Ok(())
}

const fn value_kind_name(value_kind: &EndpointValueKind) -> &'static str {
    match value_kind {
        EndpointValueKind::Trigger => "trigger",
        EndpointValueKind::Boolean => "boolean",
        EndpointValueKind::Integer => "integer",
        EndpointValueKind::Float => "float",
        EndpointValueKind::Text => "text",
        EndpointValueKind::Enum { .. } => "enum",
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::Value;

    use super::*;

    fn path(segments: &[&str]) -> EndpointPath {
        EndpointPath::from_segments(segments.iter().copied()).unwrap()
    }

    fn float_descriptor(path: EndpointPath, label: &str) -> EndpointDescriptor {
        EndpointDescriptor::new(
            path,
            label,
            EndpointValueKind::Float,
            EndpointAccess::ReadWrite,
        )
        .unwrap()
        .with_range(EndpointRange::new(-1.0, 1.0, None).unwrap())
        .unwrap()
    }

    #[test]
    fn path_round_trip_uses_one_canonical_encoding() {
        let original = EndpointPath::from_segments([
            "tracks".to_owned(),
            "pad / α%".to_owned(),
            "volume_db".to_owned(),
        ])
        .unwrap();
        let encoded = original.to_string();
        assert_eq!(encoded, "/tracks/pad%20%2F%20%CE%B1%25/volume_db");
        assert_eq!(encoded.parse::<EndpointPath>().unwrap(), original);

        for noncanonical in [
            "tracks/pad",
            "/tracks//pad",
            "/tracks/%70ad",
            "/tracks/pad%2falpha",
        ] {
            assert!(noncanonical.parse::<EndpointPath>().is_err());
        }
    }

    #[test]
    fn namespace_normalizes_order_and_rejects_duplicate_owner_paths() {
        let alpha = float_descriptor(path(&["tracks", "alpha", "pan"]), "Alpha pan");
        let beta = float_descriptor(path(&["tracks", "beta", "pan"]), "Beta pan");
        let namespace = EndpointNamespace::new(vec![beta.clone(), alpha.clone()]).unwrap();
        assert_eq!(namespace.endpoints(), &[alpha.clone(), beta]);
        assert_eq!(namespace.get(alpha.path()), Some(&alpha));

        assert_eq!(
            EndpointNamespace::new(vec![alpha.clone(), alpha]).unwrap_err(),
            EndpointNamespaceError::DuplicatePath(path(&["tracks", "alpha", "pan"]))
        );
    }

    #[test]
    fn descriptor_validates_type_range_step_enum_and_access() {
        let stepped = EndpointDescriptor::new(
            path(&["devices", "grid", "program"]),
            "Program",
            EndpointValueKind::Integer,
            EndpointAccess::ReadWrite,
        )
        .unwrap()
        .with_range(EndpointRange::new(0.0, 127.0, Some(1.0)).unwrap())
        .unwrap();
        assert_eq!(stepped.validate_write(&EndpointValue::Integer(42)), Ok(()));
        assert!(matches!(
            stepped.validate_write(&EndpointValue::Integer(128)),
            Err(EndpointWriteError::OutOfRange { .. })
        ));
        assert!(matches!(
            stepped.validate_write(&EndpointValue::Float(42.0)),
            Err(EndpointWriteError::WrongKind { .. })
        ));

        let authority = EndpointDescriptor::new(
            path(&["transport", "clock", "authority"]),
            "Clock authority",
            EndpointValueKind::Enum {
                choices: vec!["internal".into(), "midi_clock".into(), "link".into()],
            },
            EndpointAccess::ReadWrite,
        )
        .unwrap();
        assert_eq!(
            authority.validate_write(&EndpointValue::Enum("link".into())),
            Ok(())
        );
        assert_eq!(
            authority.validate_write(&EndpointValue::Enum("endpoint-local".into())),
            Err(EndpointWriteError::UnknownChoice("endpoint-local".into()))
        );

        let read_only = EndpointDescriptor::new(
            path(&["adapters", "audio", "coreaudio%id"]),
            "CoreAudio device",
            EndpointValueKind::Text,
            EndpointAccess::ReadOnly,
        )
        .unwrap();
        assert_eq!(
            read_only.validate_write(&EndpointValue::Text("other".into())),
            Err(EndpointWriteError::ReadOnly)
        );
    }

    #[test]
    fn namespace_json_contains_metadata_but_no_control_state() {
        let descriptor = float_descriptor(path(&["plugins", "bass", "parameters", "7"]), "Cutoff")
            .with_port_kind(PortKind::Clap)
            .with_unit(EndpointUnit::new("Hz").unwrap());
        let namespace = EndpointNamespace::new(vec![descriptor]).unwrap();
        let json = serde_json::to_value(&namespace).unwrap();
        let decoded: EndpointNamespace = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(decoded, namespace);

        let object = json.as_object().unwrap();
        assert_eq!(
            object.keys().map(String::as_str).collect::<Vec<_>>(),
            ["endpoints"]
        );
        let endpoint = object["endpoints"].as_array().unwrap()[0]
            .as_object()
            .unwrap();
        for forbidden in [
            "value",
            "current_value",
            "state",
            "revision",
            "command",
            "transport",
            "mapping",
            "device_handle",
        ] {
            assert!(!endpoint.contains_key(forbidden));
        }
        assert_eq!(
            endpoint["path"],
            Value::String("/plugins/bass/parameters/7".into())
        );
    }

    #[test]
    fn invalid_static_metadata_is_rejected() {
        assert_eq!(
            EndpointRange::new(f64::NAN, 1.0, None),
            Err(EndpointMetadataError::NonFiniteRange)
        );
        assert_eq!(
            EndpointRange::new(2.0, 1.0, None),
            Err(EndpointMetadataError::ReversedRange)
        );
        assert_eq!(
            EndpointDescriptor::new(
                path(&["transport", "play"]),
                "Play",
                EndpointValueKind::Trigger,
                EndpointAccess::ReadOnly,
            ),
            Err(EndpointMetadataError::UnreadableTrigger)
        );
        assert_eq!(
            EndpointDescriptor::new(
                path(&["transport", "clock", "authority"]),
                "Authority",
                EndpointValueKind::Enum {
                    choices: vec!["internal".into(), "internal".into()],
                },
                EndpointAccess::ReadWrite,
            ),
            Err(EndpointMetadataError::InvalidEnumChoices)
        );
    }

    #[test]
    fn serde_cannot_bypass_metadata_or_namespace_invariants() {
        let reversed_range = r#"{"minimum":2.0,"maximum":1.0,"step":null}"#;
        assert!(serde_json::from_str::<EndpointRange>(reversed_range).is_err());
        assert!(serde_json::from_str::<EndpointUnit>(r#"" padded ""#).is_err());

        let read_only_trigger = r#"{
            "path":"/transport/play",
            "label":"Play",
            "port_kind":null,
            "value_kind":{"kind":"trigger"},
            "range":null,
            "unit":null,
            "access":"read_only"
        }"#;
        assert!(serde_json::from_str::<EndpointDescriptor>(read_only_trigger).is_err());

        let descriptor = EndpointDescriptor::new(
            path(&["transport", "play"]),
            "Play",
            EndpointValueKind::Trigger,
            EndpointAccess::WriteOnly,
        )
        .unwrap();
        let duplicate = serde_json::json!({
            "endpoints": [descriptor.clone(), descriptor],
        });
        assert!(serde_json::from_value::<EndpointNamespace>(duplicate).is_err());
    }

    proptest! {
        #[test]
        fn arbitrary_owner_segments_round_trip(
            segments in prop::collection::vec("[^\\p{Cc}]+", 1..8)
        ) {
            let original = EndpointPath::from_segments(segments).unwrap();
            let encoded = original.to_string();
            prop_assert_eq!(encoded.parse::<EndpointPath>().unwrap(), original);
        }

        #[test]
        fn namespace_order_is_independent_of_projection_order(
            names in prop::collection::btree_set("[a-z][a-z0-9_]{0,12}", 0..32)
        ) {
            let forward = names
                .iter()
                .map(|name| float_descriptor(
                    EndpointPath::from_segments(["tracks", name, "pan"]).unwrap(),
                    name,
                ))
                .collect::<Vec<_>>();
            let reverse = forward.iter().cloned().rev().collect::<Vec<_>>();
            prop_assert_eq!(
                EndpointNamespace::new(forward).unwrap(),
                EndpointNamespace::new(reverse).unwrap()
            );
        }
    }
}
