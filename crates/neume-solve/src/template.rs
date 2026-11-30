//! Pattern templates with fixed fields and finite-domain holes.

use neume_core::Ticks;

use crate::domain::VarId;

/// Semantic role of a variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// Concrete MIDI pitch.
    Pitch,
    /// Modal degree or pitch-class index.
    Degree,
    /// Index into `PatternTemplate::duration_table`.
    Duration,
    /// MIDI velocity.
    Velocity,
}

/// Fixed field or reference to a finite-domain variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlotValue {
    /// Already known value.
    Fixed(u16),
    /// Unknown finite-domain value.
    Var(VarId),
}

/// One event-shaped score slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// Absolute onset.
    pub tick: Ticks,
    /// Pitch/degree, duration-table index, and velocity.
    pub fields: [SlotValue; 3],
}

impl Slot {
    /// Construct one event slot.
    #[must_use]
    pub const fn new(
        tick: Ticks,
        pitch: SlotValue,
        duration: SlotValue,
        velocity: SlotValue,
    ) -> Self {
        Self {
            tick,
            fields: [pitch, duration, velocity],
        }
    }
}

/// Ordered slots for one named voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceTemplate {
    /// Stable voice name used by rule-set compilation and realization.
    pub name: String,
    /// MIDI channel.
    pub channel: u8,
    /// Event slots.
    pub slots: Vec<Slot>,
}

impl VoiceTemplate {
    /// Construct a voice on channel zero.
    #[must_use]
    pub fn new(name: impl Into<String>, slots: Vec<Slot>) -> Self {
        Self {
            name: name.into(),
            channel: 0,
            slots,
        }
    }
}

/// Declaration of one variable and its initial finite domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VarSpec {
    /// Stable identifier. Template variables must be contiguous from zero.
    pub id: VarId,
    /// Semantic field role.
    pub kind: FieldKind,
    /// Candidate values. Duplicates are accepted and canonicalized.
    pub domain: Vec<u16>,
}

impl VarSpec {
    /// Construct a variable declaration.
    #[must_use]
    pub fn new(id: VarId, kind: FieldKind, domain: impl IntoIterator<Item = u16>) -> Self {
        Self {
            id,
            kind,
            domain: domain.into_iter().collect(),
        }
    }
}

/// A partially specified multi-voice score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternTemplate {
    /// Realized pattern name.
    pub name: String,
    /// Voice templates in stable source order.
    pub voices: Vec<VoiceTemplate>,
    /// Variable declarations in `VarId` order.
    pub vars: Vec<VarSpec>,
    /// Duration values addressed by duration-index fields.
    pub duration_table: Vec<Ticks>,
}

impl PatternTemplate {
    /// Construct a template.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        voices: Vec<VoiceTemplate>,
        vars: Vec<VarSpec>,
        duration_table: Vec<Ticks>,
    ) -> Self {
        Self {
            name: name.into(),
            voices,
            vars,
            duration_table,
        }
    }
}
