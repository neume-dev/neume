//! Theory-neutral values and public extension dispatch.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use neume_cat::registration::StableKey;
use serde::{Deserialize, Serialize};

/// Portable value exchanged across package extension boundaries.
///
/// This deliberately excludes floating point values so equality and canonical
/// projections do not inherit NaN or platform-rounding ambiguity. Numeric
/// domains can use scaled integers or text encodings with an explicit sort.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum PackageValue {
    /// No payload.
    Unit,
    /// Boolean payload.
    Bool(bool),
    /// Signed integral payload.
    Integer(i64),
    /// UTF-8 text payload.
    Text(String),
    /// Ordered heterogeneous sequence.
    List(Vec<Self>),
    /// Canonically keyed record.
    Record(BTreeMap<StableKey, Self>),
    /// Tagged payload.
    Variant {
        /// Stable variant tag.
        tag: StableKey,
        /// Variant body.
        value: Box<Self>,
    },
}

/// One invocation of a package-provided component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentRequest {
    /// Primary input value.
    pub input: PackageValue,
    /// Stable named parameters.
    pub parameters: BTreeMap<StableKey, PackageValue>,
}

impl ComponentRequest {
    /// Construct a request without parameters.
    #[must_use]
    pub fn new(input: PackageValue) -> Self {
        Self {
            input,
            parameters: BTreeMap::new(),
        }
    }

    /// Replace the request parameters.
    #[must_use]
    pub fn with_parameters(
        mut self,
        parameters: impl Into<BTreeMap<StableKey, PackageValue>>,
    ) -> Self {
        self.parameters = parameters.into();
        self
    }
}

/// Package-provided runtime implementation.
///
/// The registry pairs this implementation with a structural
/// [`crate::ComponentContract`]. Implementations identify themselves only by
/// stable key; no central enum or match arm is involved.
pub trait ComponentImplementation: Send + Sync + 'static {
    /// Stable component key matching its contract.
    fn key(&self) -> StableKey;

    /// Execute the extension.
    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError>;
}

/// Typed component invocation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentError {
    /// Stable machine-readable diagnostic key.
    pub key: StableKey,
    /// Human-readable detail.
    pub detail: String,
}

impl ComponentError {
    /// Construct an invocation error.
    #[must_use]
    pub fn new(key: StableKey, detail: impl Into<String>) -> Self {
        Self {
            key,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for ComponentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.key, self.detail)
    }
}

impl Error for ComponentError {}

/// Theory-neutral event emitted by a package realizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealizedEvent {
    /// Integer onset in the declared package time unit.
    pub onset: i64,
    /// Positive duration in the same unit.
    pub duration: u64,
    /// Realized payload.
    pub payload: PackageValue,
}

/// Theory-neutral package diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageDiagnostic {
    /// Stable diagnostic code.
    pub code: StableKey,
    /// Human-readable message.
    pub message: String,
    /// Optional structured evidence.
    pub evidence: Option<PackageValue>,
}
