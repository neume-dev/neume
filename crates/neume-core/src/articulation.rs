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
//! `apply_decoration` Lens. Notation-only variants return the identity
//! ([`articulation_velocity_bump`] returns `0`,
//! [`articulation_duration_factor`] returns `1.0`).

use serde::{Deserialize, Serialize};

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
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
}

/// Opaque engraver-only hint carried verbatim through round-trip lenses.
///
/// The `Vec<u8>` is the raw bytes of the foreign DSL's complement:  /// e.g. Lilypond's `\stemUp`, MusicXML's `<print page-break="yes"/>`.
/// e.g. Lilypond's `\stemUp`, MusicXML's `<print page-break="yes"/>`.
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
pub const fn articulation_velocity_bump(art: Articulation) -> i32 {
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
        | Articulation::Glissando => 0,
    }
}

/// Duration multiplier associated with an articulation.
///
/// `1.0` is the identity; staccato shortens to half; tenuto extends
/// slightly; fermata holds at ~1.5×. Notation-only variants return
/// `1.0`.
#[must_use]
pub fn articulation_duration_factor(art: Articulation) -> f64 {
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
        | Articulation::Glissando => 1.0,
    }
}

/// Aggregate velocity bump across a decoration's articulation bag.
/// Sum the per-articulation bumps (additive monoid on `i32`).
#[must_use]
pub fn decoration_velocity_bump(d: &EventDecoration) -> i32 {
    d.articulations()
        .iter()
        .map(|a| articulation_velocity_bump(*a))
        .sum()
}

/// Aggregate duration factor across a decoration's articulation bag.
/// Multiply the per-articulation factors (multiplicative monoid on `f64`).
#[must_use]
pub fn decoration_duration_factor(d: &EventDecoration) -> f64 {
    d.articulations()
        .iter()
        .map(|a| articulation_duration_factor(*a))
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
    fn velocity_bump_is_const_evaluable() {
        const X: i32 = articulation_velocity_bump(Articulation::Accent);
        assert_eq!(X, 20);
    }
}
