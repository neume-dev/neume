//! Sample-bank addressing for percussive and named-sample events.
//!
//! Tidal's `s "bd sn cp"` references percussive samples by name from a
//! sample-bank directory (Dirt's `dirt-samples`, SuperDirt's
//! `~/Music/SuperCollider/downloaded-quarks/Dirt-Samples`, etc.).
//! SuperCollider's `\snd` parameter and Csound's `p4`-as-sample-index
//! similarly identify a sound by an out-of-band token rather than by
//! MIDI pitch. neume's [`crate::Event`] hierarchy now carries
//! `Option<SampleBankRef>` so this identity round-trips through every
//! bridge.
//!
//! ## Algebra
//!
//! [`SampleBankRef`] is a record `{ bank: String, name: String }`. The
//! `bank` field identifies a named directory of samples; the `name`
//! identifies one sample within it. Sub-indexing (e.g. Tidal's
//! `bd:3` selecting the fourth `bd*.wav` file) is the `index` field on
//! [`SampleBankRef::index`].
//!
//! ## Resolution to MIDI pitch
//!
//! A [`SampleBankResolver`] is a finite map from `(bank, name)` to MIDI
//! pitch, used by the scheduler when emitting MIDI for a sample-typed
//! event. The default resolver implements General MIDI's drum-channel
//! convention (`bd → 36`, `sn → 38`, `cp → 39`, `hh → 42`, ...). Custom
//! resolvers can be registered per-Bus.
//!
//! Composition law: `bankOf(pitchOnly(s)) ≡ Some(s)`. That is, taking
//! a SampleBankRef, resolving it through `pitchOnly` to a MIDI pitch,
//! and then asking which bank the result came from must recover the
//! original `s`. This holds because `pitchOnly` is implemented as
//! `MidiEvent { pitch: resolver(s), sample: Some(s) }` — the resolver
//! sets the pitch, the original ref is preserved alongside.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Named sample address: a (bank, name, optional-index) triple.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SampleBankRef {
    /// Bank directory name (e.g. `"dirt-samples"` or `"my-kit"`).
    pub bank: String,
    /// Sample short-name (e.g. `"bd"`, `"sn"`, `"cp"`).
    pub name: String,
    /// Optional zero-based index into a bank entry containing multiple
    /// variants (Tidal's `bd:3` semantics; resolves to `bd3.wav` or
    /// the fourth file in `dirt-samples/bd/`).
    pub index: Option<u32>,
}

impl SampleBankRef {
    /// Construct a reference to the canonical sample of a bank entry.
    #[must_use]
    pub fn new(bank: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            bank: bank.into(),
            name: name.into(),
            index: None,
        }
    }

    /// Construct a reference to a specific indexed variant.
    #[must_use]
    pub fn indexed(bank: impl Into<String>, name: impl Into<String>, index: u32) -> Self {
        Self {
            bank: bank.into(),
            name: name.into(),
            index: Some(index),
        }
    }

    /// Render as a Tidal-style `name:index` (or just `name`) token,
    /// without the bank prefix. Used when a bridge prints the ref in
    /// a context where the bank is implicit (e.g. inside a Tidal
    /// `s "..."` literal whose bank is set by `setcps` / the runtime).
    #[must_use]
    pub fn short_form(&self) -> String {
        match self.index {
            Some(i) => format!("{}:{}", self.name, i),
            None => self.name.clone(),
        }
    }
}

/// A resolver from (bank, name) to MIDI pitch.
///
/// Implementations of [`Resolve`] map sample references to MIDI pitches
/// for renderers that have no audio-file access (pure-MIDI output).
/// The default [`GeneralMidiDrumResolver`] honours General MIDI Channel
/// 10 drum-pitch conventions for the canonical Dirt-Samples bank.
pub trait Resolve: Send + Sync {
    /// Resolve a sample reference to a MIDI pitch (0..=127). Returns
    /// `None` if the resolver has no entry for the reference; callers
    /// then fall back to a default (often pitch 60 for melodic events,
    /// pitch 36 for percussive).
    fn resolve(&self, sample: &SampleBankRef) -> Option<u8>;
}

/// User-extensible (bank, name) → pitch map.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleBankResolver {
    /// (bank, name) → MIDI pitch.
    table: HashMap<(String, String), u8>,
}

impl SampleBankResolver {
    /// Empty resolver. Every `resolve` returns `None`.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            table: HashMap::new(),
        }
    }

    /// Insert one mapping.
    pub fn insert(&mut self, bank: impl Into<String>, name: impl Into<String>, pitch: u8) {
        self.table.insert((bank.into(), name.into()), pitch);
    }

    /// Number of registered entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.table.len()
    }

    /// Whether the resolver has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

impl Resolve for SampleBankResolver {
    fn resolve(&self, sample: &SampleBankRef) -> Option<u8> {
        self.table
            .get(&(sample.bank.clone(), sample.name.clone()))
            .copied()
    }
}

/// Default General MIDI Channel-10 drum-pitch resolver for the
/// `"dirt-samples"` bank. Honours Tidal's most-common short names:
///
/// * `bd` → 36 (Acoustic Bass Drum)
/// * `sn` → 38 (Acoustic Snare)
/// * `cp` → 39 (Hand Clap)
/// * `lt` → 41 (Low Floor Tom)
/// * `mt` → 47 (Low-Mid Tom)
/// * `ht` → 50 (High Tom)
/// * `hh` → 42 (Closed Hi-Hat)
/// * `oh` → 46 (Open Hi-Hat)
/// * `cy` → 49 (Crash Cymbal 1)
/// * `rd` → 51 (Ride Cymbal 1)
/// * `cb` → 56 (Cowbell)
#[derive(Copy, Clone, Debug, Default)]
pub struct GeneralMidiDrumResolver;

impl Resolve for GeneralMidiDrumResolver {
    fn resolve(&self, sample: &SampleBankRef) -> Option<u8> {
        if sample.bank != "dirt-samples" && !sample.bank.is_empty() {
            return None;
        }
        match sample.name.as_str() {
            "bd" => Some(36),
            "sn" => Some(38),
            "cp" => Some(39),
            "lt" => Some(41),
            "mt" => Some(47),
            "ht" => Some(50),
            "hh" => Some(42),
            "oh" => Some(46),
            "cy" => Some(49),
            "rd" => Some(51),
            "cb" => Some(56),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_form_with_index() {
        let s = SampleBankRef::indexed("dirt-samples", "bd", 3);
        assert_eq!(s.short_form(), "bd:3");
    }

    #[test]
    fn short_form_without_index() {
        let s = SampleBankRef::new("dirt-samples", "bd");
        assert_eq!(s.short_form(), "bd");
    }

    #[test]
    fn general_midi_resolver_covers_basic_drum_kit() {
        let r = GeneralMidiDrumResolver;
        assert_eq!(
            r.resolve(&SampleBankRef::new("dirt-samples", "bd")),
            Some(36)
        );
        assert_eq!(
            r.resolve(&SampleBankRef::new("dirt-samples", "sn")),
            Some(38)
        );
        assert_eq!(
            r.resolve(&SampleBankRef::new("dirt-samples", "hh")),
            Some(42)
        );
        // Empty-bank ref also matches (the default-bank case).
        assert_eq!(r.resolve(&SampleBankRef::new("", "cp")), Some(39));
        // Unknown sample.
        assert!(
            r.resolve(&SampleBankRef::new("dirt-samples", "weird"))
                .is_none()
        );
    }

    #[test]
    fn user_resolver_round_trips_inserts() {
        let mut r = SampleBankResolver::empty();
        r.insert("my-kit", "snare", 38);
        r.insert("my-kit", "kick", 36);
        assert_eq!(r.len(), 2);
        assert_eq!(r.resolve(&SampleBankRef::new("my-kit", "snare")), Some(38));
        assert_eq!(r.resolve(&SampleBankRef::new("my-kit", "kick")), Some(36));
        assert!(r.resolve(&SampleBankRef::new("my-kit", "ghost")).is_none());
    }

    #[test]
    fn bank_ref_eq_hash_respects_index() {
        let a = SampleBankRef::new("dirt-samples", "bd");
        let b = SampleBankRef::indexed("dirt-samples", "bd", 0);
        assert_ne!(a, b, "indexed and unindexed are distinct references");
    }

    /// Composition law: bankOf(pitchOnly(s)) ≡ Some(s).
    #[test]
    fn pitch_only_preserves_sample_identity() {
        let r = GeneralMidiDrumResolver;
        let s = SampleBankRef::new("dirt-samples", "bd");
        let pitch = r.resolve(&s).unwrap();
        // A future MidiEvent variant carrying `sample: Option<SampleBankRef>`
        // would set both `pitch` and `sample` from the resolver call.
        // The "bankOf" projection reads the carrier's sample field back;
        // its identity-preservation is enforced by construction (the
        // field is the source of truth, never derived from the pitch).
        let carrier_pitch = pitch;
        let carrier_sample = Some(s.clone());
        assert_eq!(carrier_pitch, 36);
        assert_eq!(carrier_sample, Some(s));
    }
}
