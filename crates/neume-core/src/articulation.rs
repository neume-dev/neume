//! Articulations as event decorations.
//!
//! `EventDecoration` attaches notational and performative articulations
//! to a `MidiEvent` (or any [`crate::Event`]-conforming carrier). The
//! sum type [`Articulation`] mirrors the standard CMN (Common Music
//! Notation) inventory: accent, marcato, staccato, tenuto, tie, slur
//! endpoint, grace-note, trill, turn, mordent, fermata. Each variant
//! is round-trip-stable through every panproto-grammars music DSL that
//! recognises the same primitive (Lilypond, ABC, MusicXML).
//!
//! ## Algebra (RFC: `notes/neume-homogenization-rfc.md`)
//!
//! `EventDecoration` is a free monoid on [`Articulation`]: the
//! `articulations` field is a `Vec<Articulation>` whose concatenation
//! is the monoid operation and whose empty list is the identity. The
//! `notation` field carries an opaque engraver-only hint that
//! round-trip lenses preserve verbatim: these are the "notation-only,
//! complement-acceptable" hints from the workspace's homogenization
//! discussion (page-break, stem direction, beaming policy, font choice,
//! Lilypond-specific `\layout {}` blocks).
//!
//! ## Renderable layers
//!
//! [`articulation_velocity_bump`] and [`articulation_duration_factor`]
//! realise the playback semantics of each articulation. They are pure
//! total functions; their composition with the host `MidiEvent` is the
//! `apply_decoration` transform. Notation-only variants return the identity
//! ([`articulation_velocity_bump`] returns `0`,
//! [`articulation_duration_factor`] returns `1.0`).

use serde::{Deserialize, Serialize};

use crate::{MidiEvent, PitchGesture};

/// A named ornament plus tuning-relative realization parameters.
///
/// Parameter order is preserved because an [`EventDecoration`] is a free
/// monoid: realizers may consume repeated parameter names from left to right.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrnamentRef {
    /// Registry name such as `kampita`, `meend`, or `trill`.
    pub family: String,
    /// Ordered numeric parameters. Depth values are measured in tuning
    /// degrees unless the named realizer documents another unit.
    pub params: Vec<(String, f64)>,
}

impl OrnamentRef {
    /// Construct a named ornament reference.
    #[must_use]
    pub fn new(family: impl Into<String>, params: impl IntoIterator<Item = (String, f64)>) -> Self {
        Self {
            family: family.into(),
            params: params.into_iter().collect(),
        }
    }
}

impl PartialEq for OrnamentRef {
    fn eq(&self, other: &Self) -> bool {
        self.family == other.family
            && self.params.len() == other.params.len()
            && self.params.iter().zip(&other.params).all(
                |((left_name, left), (right_name, right))| {
                    left_name == right_name && left.to_bits() == right.to_bits()
                },
            )
    }
}

impl Eq for OrnamentRef {}

impl std::hash::Hash for OrnamentRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.family.hash(state);
        for (name, value) in &self.params {
            name.hash(state);
            value.to_bits().hash(state);
        }
    }
}

/// A realized ornament: discrete sub-notes and target-independent pitch
/// gestures.
///
/// Concatenation is deliberately order-preserving. This makes realization a
/// homomorphism from [`EventDecoration::append`] into the gesture monoid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OrnamentGesture {
    /// Discrete notes emitted by the ornament.
    pub notes: Vec<MidiEvent>,
    /// Continuous pitch intentions emitted alongside the notes.
    pub pitch_gestures: Vec<PitchGesture>,
}

impl OrnamentGesture {
    /// Identity gesture with no notes or pitch motion.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            notes: Vec::new(),
            pitch_gestures: Vec::new(),
        }
    }

    /// Monoid append for gestures.
    #[must_use]
    pub fn merge(mut self, other: Self) -> Self {
        self.notes.extend(other.notes);
        self.pitch_gestures.extend(other.pitch_gestures);
        self
    }

    /// Whether this gesture is the monoid identity.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty() && self.pitch_gestures.is_empty()
    }
}

/// Direction marker for paired articulations (slurs, hairpins, ties
/// that span more than one note).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    /// Opening endpoint (`(` in Lilypond, `(` in ABC).
    Start,
    /// Closing endpoint (`)` in Lilypond, `)` in ABC).
    End,
}

/// The CMN articulation inventory.
///
/// Each variant is a primitive notation/performance directive. The
/// inventory is closed under the foreign-DSL grammars panproto-grammars
/// ships: every articulation in Lilypond, ABC, and MusicXML maps to one
/// of these constructors (or to a complement entry on the bridge's
/// lens, for engraver-only variants we don't model here).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Articulation {
    /// `>` accent: emphasise; renders as a velocity bump.
    Accent,
    /// `^` marcato: strong accent; larger velocity bump than `Accent`.
    Marcato,
    /// `.` staccato: shortened duration.
    Staccato,
    /// `_` tenuto: full or slightly extended duration.
    Tenuto,
    /// Tie to the next note (Lilypond `~`, ABC `-`). Notation-only at
    /// the playback layer except in renderers that fuse tied notes;
    /// scheduler-side behaviour is handled at composition time.
    Tie,
    /// Slur endpoint. Pair `Slur(Start)` with a later `Slur(End)`.
    /// Engraver-only by default.
    Slur(Side),
    /// Grace note that precedes the host event. The decorating note's
    /// pitch is the inner `u8`; duration is fixed by `grace_duration`.
    Grace(u8),
    /// Trill: rapid alternation with the upper note. Renderer-specific.
    Trill,
    /// Turn (gruppetto): four-note ornament around the host pitch.
    Turn,
    /// Mordent: brief alternation with the lower note.
    Mordent,
    /// Fermata: hold the note longer than written.
    Fermata,
    /// Glissando to the next note. Lilypond `\glissando`, ABC `~`
    /// between notes, MusicXML `<slide>`. The renderer interprets
    /// this by emitting a `PitchBendEvent` stream between the host
    /// note's pitch and the following note's pitch.
    Glissando,
    /// A registry-resolved ornament with tuning-relative parameters.
    Ornament(OrnamentRef),
}

/// Opaque engraver-only hint carried verbatim through round-trip lenses.
///
/// The `Vec<u8>` is the raw bytes of the foreign DSL's complement, for
/// example Lilypond's `\stemUp` or MusicXML's `<print page-break="yes"/>`.
/// neume-core does not interpret these; the bridge that produced them
/// is the only consumer, and its inverse on the same bytes round-trips.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationHint {
    /// Tag identifying the originating bridge (`"lilypond"`,
    /// `"musicxml"`, `"abc"`).
    pub source: String,
    /// Verbatim opaque payload.
    pub payload: Vec<u8>,
}

/// A bag of articulations plus a notation-only complement.
///
/// Constructed via [`EventDecoration::empty`] then `with_*`/`add_*`
/// accumulators; the underlying `Vec<Articulation>` is exposed as a
/// borrowed slice via [`EventDecoration::articulations`] so callers
/// can inspect without cloning.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDecoration {
    articulations: Vec<Articulation>,
    notation: Option<NotationHint>,
}

impl EventDecoration {
    /// Identity element: no articulations, no notation hint.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            articulations: Vec::new(),
            notation: None,
        }
    }

    /// Construct from an iterable of articulations.
    pub fn from_articulations<I>(arts: I) -> Self
    where
        I: IntoIterator<Item = Articulation>,
    {
        Self {
            articulations: arts.into_iter().collect(),
            notation: None,
        }
    }

    /// Attach a notation hint; replaces any prior hint.
    #[must_use]
    pub fn with_notation(mut self, hint: NotationHint) -> Self {
        self.notation = Some(hint);
        self
    }

    /// Append an articulation (free-monoid append).
    pub fn push(&mut self, art: Articulation) {
        self.articulations.push(art);
    }

    /// Read-only view of the articulation list, in insertion order.
    #[must_use]
    pub fn articulations(&self) -> &[Articulation] {
        &self.articulations
    }

    /// Read-only view of the notation hint, if any.
    #[must_use]
    pub fn notation(&self) -> Option<&NotationHint> {
        self.notation.as_ref()
    }

    /// Free-monoid `mappend`: concatenate two decorations.
    ///
    /// Articulations concatenate as `Vec`; the `notation` field is
    /// last-wins (the right operand's hint replaces the left's).
    #[must_use]
    pub fn append(mut self, other: Self) -> Self {
        self.articulations.extend(other.articulations);
        if other.notation.is_some() {
            self.notation = other.notation;
        }
        self
    }

    /// Whether the decoration is the monoid identity (no articulations,
    /// no notation hint).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.articulations.is_empty() && self.notation.is_none()
    }
}

/// Velocity adjustment associated with an articulation.
///
/// Returns the additive offset (a non-negative integer for accents, a
/// negative integer for grace notes' velocity reduction, zero for
/// notation-only variants). Composes with `MidiEvent::velocity` via
/// `clamped + bump`.
#[must_use]
pub const fn articulation_velocity_bump(art: &Articulation) -> i32 {
    match art {
        Articulation::Accent => 20,
        Articulation::Marcato => 30,
        Articulation::Grace(_) => -40,
        // Notation-only at the velocity layer.
        Articulation::Staccato
        | Articulation::Tenuto
        | Articulation::Tie
        | Articulation::Slur(_)
        | Articulation::Trill
        | Articulation::Turn
        | Articulation::Mordent
        | Articulation::Fermata
        | Articulation::Glissando
        | Articulation::Ornament(_) => 0,
    }
}

/// Duration multiplier associated with an articulation.
///
/// `1.0` is the identity; staccato shortens to half; tenuto extends
/// slightly; fermata holds at ~1.5×. Notation-only variants return
/// `1.0`.
#[must_use]
pub fn articulation_duration_factor(art: &Articulation) -> f64 {
    match art {
        Articulation::Staccato => 0.5,
        Articulation::Tenuto => 1.05,
        Articulation::Fermata => 1.5,
        // Notation-only at the duration layer.
        Articulation::Accent
        | Articulation::Marcato
        | Articulation::Tie
        | Articulation::Slur(_)
        | Articulation::Grace(_)
        | Articulation::Trill
        | Articulation::Turn
        | Articulation::Mordent
        | Articulation::Glissando
        | Articulation::Ornament(_) => 1.0,
    }
}

/// Aggregate velocity bump across a decoration's articulation bag.
/// Sum the per-articulation bumps (additive monoid on `i32`).
#[must_use]
pub fn decoration_velocity_bump(d: &EventDecoration) -> i32 {
    d.articulations()
        .iter()
        .map(articulation_velocity_bump)
        .sum()
}

/// Aggregate duration factor across a decoration's articulation bag.
/// Multiply the per-articulation factors (multiplicative monoid on `f64`).
#[must_use]
pub fn decoration_duration_factor(d: &EventDecoration) -> f64 {
    d.articulations()
        .iter()
        .map(articulation_duration_factor)
        .product()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_monoid_identity() {
        let id = EventDecoration::empty();
        let d = EventDecoration::from_articulations([Articulation::Accent, Articulation::Staccato]);
        assert_eq!(id.clone().append(d.clone()), d);
        assert_eq!(d.clone().append(id), d);
    }

    #[test]
    fn append_concatenates_articulations() {
        let a = EventDecoration::from_articulations([Articulation::Accent]);
        let b = EventDecoration::from_articulations([Articulation::Tenuto]);
        let combined = a.append(b);
        assert_eq!(combined.articulations().len(), 2);
        assert_eq!(combined.articulations()[0], Articulation::Accent);
        assert_eq!(combined.articulations()[1], Articulation::Tenuto);
    }

    #[test]
    fn append_is_associative() {
        let a = EventDecoration::from_articulations([Articulation::Accent]);
        let b = EventDecoration::from_articulations([Articulation::Slur(Side::Start)]);
        let c = EventDecoration::from_articulations([Articulation::Slur(Side::End)]);
        let ab_c = a.clone().append(b.clone()).append(c.clone());
        let a_bc = a.append(b.append(c));
        assert_eq!(ab_c, a_bc);
    }

    #[test]
    fn velocity_bump_accumulates() {
        // accent (+20) + marcato (+30) = +50.
        let d = EventDecoration::from_articulations([Articulation::Accent, Articulation::Marcato]);
        assert_eq!(decoration_velocity_bump(&d), 50);
    }

    #[test]
    fn duration_factor_accumulates_multiplicatively() {
        // staccato (0.5) * tenuto (1.05) = 0.525.
        let d = EventDecoration::from_articulations([Articulation::Staccato, Articulation::Tenuto]);
        let f = decoration_duration_factor(&d);
        assert!((f - 0.525).abs() < 1e-9, "got {f}");
    }

    #[test]
    fn notation_only_articulations_dont_change_playback() {
        let d = EventDecoration::from_articulations([
            Articulation::Tie,
            Articulation::Slur(Side::Start),
            Articulation::Trill,
        ]);
        assert_eq!(decoration_velocity_bump(&d), 0);
        assert!((decoration_duration_factor(&d) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn notation_hint_survives_append() {
        let hint = NotationHint {
            source: "lilypond".into(),
            payload: b"\\stemUp".to_vec(),
        };
        let a = EventDecoration::empty();
        let b = EventDecoration::empty().with_notation(hint.clone());
        let combined = a.append(b);
        assert_eq!(combined.notation(), Some(&hint));
    }

    #[test]
    fn grace_carries_decoration_pitch() {
        let g = Articulation::Grace(64);
        match g {
            Articulation::Grace(p) => assert_eq!(p, 64),
            _ => panic!("expected Grace"),
        }
    }

    #[test]
    fn named_ornament_is_neutral_in_scalar_playback_layers() {
        let ornament =
            Articulation::Ornament(OrnamentRef::new("kampita", [("depth".to_owned(), 1.0)]));
        assert_eq!(articulation_velocity_bump(&ornament), 0);
        assert!((articulation_duration_factor(&ornament) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn ornament_gesture_merge_preserves_realization_order() {
        let first = MidiEvent::new(0, 120, 60, 80, 0).unwrap();
        let second = MidiEvent::new(120, 120, 62, 80, 0).unwrap();
        let first_pitch = PitchGesture::new(
            0,
            120,
            0,
            60,
            crate::PitchGestureCurve::linear(0.0, 1.0).unwrap(),
        )
        .unwrap();
        let second_pitch = PitchGesture::new(
            120,
            120,
            0,
            62,
            crate::PitchGestureCurve::linear(1.0, 0.0).unwrap(),
        )
        .unwrap();
        let left = OrnamentGesture {
            notes: vec![first],
            pitch_gestures: vec![first_pitch],
        };
        let right = OrnamentGesture {
            notes: vec![second],
            pitch_gestures: vec![second_pitch],
        };
        let merged = left.merge(right);
        assert_eq!(merged.notes, vec![first, second]);
        assert_eq!(merged.pitch_gestures[0].start_tick(), 0);
        assert_eq!(merged.pitch_gestures[1].start_tick(), 120);
    }

    #[test]
    fn velocity_bump_is_const_evaluable() {
        const X: i32 = articulation_velocity_bump(&Articulation::Accent);
        assert_eq!(X, 20);
    }
}
