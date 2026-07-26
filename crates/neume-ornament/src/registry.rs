use std::collections::BTreeMap;
use std::sync::Arc;

use neume_core::articulation::{Articulation, EventDecoration, OrnamentGesture};
use neume_core::{MidiEvent, PitchGesture};
use neume_synth::TuningTable;

use crate::BuiltinOrnament;

/// A named realization from a host note to a finite ornament gesture.
pub trait OrnamentRealize: Send + Sync {
    /// Registry name.
    fn name(&self) -> &str;

    /// Realize one ornament over `host`.
    ///
    /// Depth-like parameters are measured in degrees of `tuning`. `ppq`
    /// establishes the conversion from note ticks to oscillator sampling.
    fn realize(
        &self,
        host: &MidiEvent,
        params: &[(String, f64)],
        tuning: &TuningTable,
        ppq: u32,
    ) -> OrnamentGesture;
}

/// Deterministic registry of ornament realizers.
#[derive(Clone, Default)]
pub struct OrnamentRegistry {
    realizers: BTreeMap<String, Arc<dyn OrnamentRealize>>,
}

impl std::fmt::Debug for OrnamentRegistry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OrnamentRegistry")
            .field("names", &self.names().collect::<Vec<_>>())
            .finish()
    }
}

impl OrnamentRegistry {
    /// Empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            realizers: BTreeMap::new(),
        }
    }

    /// Registry populated with every built-in ornament family.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();
        for ornament in BuiltinOrnament::ALL {
            registry.insert(Arc::new(*ornament));
        }
        registry
    }

    /// Add or replace one named realizer.
    pub fn insert(&mut self, realizer: Arc<dyn OrnamentRealize>) {
        self.realizers.insert(realizer.name().to_owned(), realizer);
    }

    /// Look up a named realizer.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<dyn OrnamentRealize>> {
        self.realizers.get(name)
    }

    /// Iterate registry names in lexical order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.realizers.keys().map(String::as_str)
    }

    /// Realize a named family, returning `None` when it is not registered.
    #[must_use]
    pub fn realize(
        &self,
        family: &str,
        host: &MidiEvent,
        params: &[(String, f64)],
        tuning: &TuningTable,
        ppq: u32,
    ) -> Option<OrnamentGesture> {
        self.get(family)
            .map(|realizer| realizer.realize(host, params, tuning, ppq))
    }

    /// Realize one decoration token.
    ///
    /// Standard CMN ornament variants are aliases into the same registry,
    /// which gives `Trill`, `Turn`, `Mordent`, and `Glissando` playback
    /// without introducing a second ornament representation.
    #[must_use]
    pub fn realize_articulation(
        &self,
        articulation: &Articulation,
        host: &MidiEvent,
        tuning: &TuningTable,
        ppq: u32,
    ) -> OrnamentGesture {
        let resolved = match articulation {
            Articulation::Trill => self.realize("trill", host, &[], tuning, ppq),
            Articulation::Turn => self.realize("turn", host, &[], tuning, ppq),
            Articulation::Mordent => self.realize("mordent", host, &[], tuning, ppq),
            Articulation::Glissando => {
                self.realize("meend", host, &[("depth".to_owned(), 1.0)], tuning, ppq)
            }
            Articulation::Ornament(reference) => {
                self.realize(&reference.family, host, &reference.params, tuning, ppq)
            }
            Articulation::Accent
            | Articulation::Marcato
            | Articulation::Staccato
            | Articulation::Tenuto
            | Articulation::Tie
            | Articulation::Slur(_)
            | Articulation::Grace(_)
            | Articulation::Fermata => None,
        };
        resolved.unwrap_or_else(OrnamentGesture::empty)
    }

    /// Realize every token in a decoration by monoid folding.
    #[must_use]
    pub fn realize_decoration(
        &self,
        decoration: &EventDecoration,
        host: &MidiEvent,
        tuning: &TuningTable,
        ppq: u32,
    ) -> OrnamentGesture {
        decoration
            .articulations()
            .iter()
            .map(|articulation| self.realize_articulation(articulation, host, tuning, ppq))
            .fold(OrnamentGesture::empty(), OrnamentGesture::merge)
    }

    /// Put continuous pitch intentions into chronological semantic order.
    /// Simultaneous gestures preserve realization order.
    #[must_use]
    pub fn chronological_pitch_gestures(gesture: &OrnamentGesture) -> Vec<PitchGesture> {
        let mut indexed = gesture
            .pitch_gestures
            .iter()
            .cloned()
            .enumerate()
            .collect::<Vec<_>>();
        indexed.sort_by_key(|(index, pitch)| (pitch.start_tick(), *index));
        indexed.into_iter().map(|(_, pitch)| pitch).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::articulation::OrnamentRef;
    use neume_core::ticks::QUARTER;

    fn host() -> MidiEvent {
        MidiEvent::new(QUARTER, QUARTER, 60, 96, 2).unwrap()
    }

    #[test]
    fn registry_contains_every_required_family() {
        let registry = OrnamentRegistry::with_builtins();
        for name in [
            "kampita", "jaru", "meend", "murki", "kan", "trill", "turn", "mordent", "sigimsae",
            "ma",
        ] {
            assert!(registry.get(name).is_some(), "missing {name}");
        }
    }

    #[test]
    fn cmn_ornaments_are_realized() {
        let registry = OrnamentRegistry::with_builtins();
        let tuning = TuningTable::edo(12);
        for articulation in [
            Articulation::Trill,
            Articulation::Turn,
            Articulation::Mordent,
            Articulation::Glissando,
        ] {
            let gesture = registry.realize_articulation(&articulation, &host(), &tuning, 480);
            assert!(
                gesture.notes.len() >= 2 || !gesture.pitch_gestures.is_empty(),
                "{articulation:?} remained inert"
            );
        }
    }

    #[test]
    fn decoration_realization_is_a_monoid_homomorphism() {
        let registry = OrnamentRegistry::with_builtins();
        let tuning = TuningTable::sruti_22();
        let left = EventDecoration::from_articulations([Articulation::Ornament(OrnamentRef::new(
            "kampita",
            [("depth".to_owned(), 1.0)],
        ))]);
        let right = EventDecoration::from_articulations([Articulation::Ornament(
            OrnamentRef::new("kan", [("depth".to_owned(), 2.0)]),
        )]);

        let realized_append =
            registry.realize_decoration(&left.clone().append(right.clone()), &host(), &tuning, 480);
        let merged = registry
            .realize_decoration(&left, &host(), &tuning, 480)
            .merge(registry.realize_decoration(&right, &host(), &tuning, 480));
        assert_eq!(realized_append, merged);
    }
}
