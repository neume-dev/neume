//! Serializable constraint data and diagnostics.

use std::fmt;

use neume_core::Ticks;
use neume_features::{Metric, PitchAlignment};
use serde::{Deserialize, Serialize};

/// Current serialized rule-set schema version.
///
/// Callers that persist rule sets can carry this value in their containing
/// document. The rule data itself stays compatible with the concise
/// `RuleSet { name, rules }` shape used by registries.
pub const RULE_SET_SCHEMA_VERSION: u16 = 1;

/// Stable identifier for one scheduled voice.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VoiceId(pub String);

impl VoiceId {
    /// Construct a voice identifier.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Borrow the source voice name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for VoiceId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for VoiceId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for VoiceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Sounding notes at one onset from the union of all voice onsets.
///
/// Notes are ordered by [`VoiceId`] and then pitch. A voice can occur more
/// than once when its pattern contains a chord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Simultaneity {
    /// Absolute onset tick.
    pub tick: Ticks,
    /// Sounding `(voice, MIDI pitch)` pairs, including sustained carryover.
    pub notes: Vec<(VoiceId, u8)>,
}

/// One finite relation checked over simultaneity windows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Rule {
    /// Reject consecutive parallel instances of a pitch-class interval.
    ForbidParallel {
        /// Ascending pitch-class interval.
        interval_pc: u8,
    },
    /// Reject similar motion into an exposed interval.
    ForbidHidden {
        /// Ascending pitch-class interval.
        interval_pc: u8,
    },
    /// Bound a melodic leap, optionally allowing it only with contrary
    /// stepwise resolution.
    MaxLeap {
        /// Largest leap allowed without special resolution.
        semitones: u8,
        /// Whether a larger leap is allowed when the next motion is a
        /// contrary step of at most two semitones.
        then_contrary: bool,
    },
    /// Restrict one voice to an inclusive MIDI range.
    VoiceRange {
        /// Voice being restricted.
        voice: VoiceId,
        /// Inclusive lower MIDI pitch.
        lo: u8,
        /// Inclusive upper MIDI pitch.
        hi: u8,
    },
    /// Bound the gap between adjacent sounding pitches.
    MaxSpacing {
        /// Largest allowed adjacent gap.
        semitones: u8,
    },
    /// Bound whole-sonority displacement under an existing feature metric.
    MaxDisplacement {
        /// Metric descriptor reused from `neume-features`.
        metric: Metric,
        /// Inclusive upper distance bound.
        bound: f64,
    },
    /// Reject reversal of the voices' initial vertical order.
    ForbidCrossing,
    /// Reject coincident attacks by a named voice pair.
    ForbidSimultaneousOnsets {
        /// Voice pair whose attacks must interlock.
        voices: (VoiceId, VoiceId),
    },
    /// Require a dissonance to retain at least one prepared pitch from a
    /// preceding simultaneity within a finite window.
    DissonancePreparation {
        /// Number of preceding simultaneities searched for preparation.
        window: u8,
    },
}

/// A named finite collection of constraint relations.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleSet {
    /// Registry-facing name.
    pub name: String,
    /// Rules evaluated in declaration order.
    pub rules: Vec<Rule>,
}

#[derive(Serialize, Deserialize)]
struct RuleSetWire {
    #[serde(default = "current_rule_set_schema_version")]
    schema_version: u16,
    name: String,
    rules: Vec<Rule>,
}

const fn current_rule_set_schema_version() -> u16 {
    RULE_SET_SCHEMA_VERSION
}

impl Serialize for RuleSet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        RuleSetWire {
            schema_version: RULE_SET_SCHEMA_VERSION,
            name: self.name.clone(),
            rules: self.rules.clone(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for RuleSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = RuleSetWire::deserialize(deserializer)?;
        if wire.schema_version != RULE_SET_SCHEMA_VERSION {
            return Err(serde::de::Error::custom(format!(
                "unsupported rule-set schema version {}",
                wire.schema_version
            )));
        }
        Ok(Self {
            name: wire.name,
            rules: wire.rules,
        })
    }
}

impl RuleSet {
    /// Construct a rule set.
    #[must_use]
    pub fn new(name: impl Into<String>, rules: impl IntoIterator<Item = Rule>) -> Self {
        Self {
            name: name.into(),
            rules: rules.into_iter().collect(),
        }
    }

    /// Serialized schema version for this rule-set shape.
    #[must_use]
    pub const fn schema_version(&self) -> u16 {
        RULE_SET_SCHEMA_VERSION
    }
}

/// Typed reason a rule failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ViolationKind {
    /// Parallel motion retained a forbidden vertical interval.
    Parallel {
        /// Forbidden interval.
        interval_pc: u8,
        /// Classified motion adapter.
        motion: PitchAlignment,
    },
    /// Similar motion exposed a forbidden target interval.
    Hidden {
        /// Forbidden interval.
        interval_pc: u8,
        /// Classified motion adapter.
        motion: PitchAlignment,
    },
    /// A melodic leap exceeded the configured bound.
    Leap {
        /// Signed melodic motion.
        semitones: i16,
        /// Whether contrary-step resolution was required.
        resolution_required: bool,
    },
    /// A pitch fell outside a voice's inclusive range.
    Range {
        /// Observed pitch.
        pitch: u8,
        /// Inclusive lower bound.
        lo: u8,
        /// Inclusive upper bound.
        hi: u8,
    },
    /// Adjacent sounding pitches were too widely spaced.
    Spacing {
        /// Observed gap.
        semitones: u8,
        /// Allowed gap.
        max: u8,
    },
    /// Whole-sonority displacement exceeded its metric bound.
    Displacement {
        /// Computed metric distance.
        distance: f64,
        /// Allowed distance.
        bound: f64,
        /// Metric used.
        metric: Metric,
    },
    /// Two voices reversed their established vertical order.
    Crossing,
    /// Two voices attacked at the same tick.
    SimultaneousOnsets,
    /// A dissonance lacked preparation inside the configured window.
    UnpreparedDissonance {
        /// Observed ascending interval.
        interval_pc: u8,
        /// Preparation search window.
        window: u8,
    },
}

/// One stable checker diagnostic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Violation {
    /// Rule-set name.
    pub rule_set: String,
    /// Declaration-order index of the failing rule.
    pub rule_index: usize,
    /// Tick at which the failure becomes observable.
    pub tick: Ticks,
    /// Involved voices in canonical order.
    pub voices: Vec<VoiceId>,
    /// Typed failure detail.
    pub kind: ViolationKind,
}
