//! Declarative tempo scaling paired with density transformations.

use serde::{Deserialize, Serialize};

use crate::Ease;

/// A multiplicative change to the active tempo map.
///
/// The scheduler retains these directives beside automation data so realtime
/// and offline renderers can interpret the same tempo-density decision.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoDirective {
    /// Positive multiplier applied to the active BPM.
    pub factor: f64,
    /// Interpolation used when entering the new level.
    pub curve: Ease,
}

impl TempoDirective {
    /// Construct a validated tempo directive.
    ///
    /// Returns `None` for a non-finite or non-positive factor.
    #[must_use]
    pub fn new(factor: f64, curve: Ease) -> Option<Self> {
        (factor.is_finite() && factor > 0.0).then_some(Self { factor, curve })
    }
}
