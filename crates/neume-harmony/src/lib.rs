//! Harmonic objects, piecewise harmonic contexts, and progression grammars.
//!
//! This crate deliberately contains no genre data. It is the cycle-free
//! mathematical/runtime layer that genre crates populate with named recipes.

use neume_cat::Groupoid;
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::plr_groupoid::{PlrGroupoid, PlrMor, Quality as TriadQuality, Triad};
use neume_core::ticks::{BAR, Ticks};
use neume_core::{HarmonicContext, TickRange};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use thiserror::Error;

/// Chord quality understood by the harmonic runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QualityId {
    /// Major triad.
    Major,
    /// Minor triad.
    Minor,
    /// Dominant seventh.
    Dominant7,
    /// Minor seventh.
    Minor7,
    /// Major seventh.
    Major7,
    /// Diminished triad.
    Diminished,
    /// Augmented triad.
    Augmented,
    /// Suspended second.
    Suspended2,
    /// Suspended fourth.
    Suspended4,
}

impl QualityId {
    fn intervals(self) -> &'static [i8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Suspended2 => &[0, 2, 7],
            Self::Suspended4 => &[0, 5, 7],
        }
    }
}

/// A concrete chord object independent of any genre vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordObject {
    /// Root pitch class in twelve-tone equal temperament.
    pub root: PitchClassN<12>,
    /// Chord quality.
    pub quality: QualityId,
    /// Additional semitone offsets from the root.
    pub extensions: Vec<i8>,
}

impl ChordObject {
    /// Construct a chord.
    #[must_use]
    pub fn new(root: u8, quality: QualityId) -> Self {
        Self {
            root: PitchClassN::new(u32::from(root)),
            quality,
            extensions: Vec::new(),
        }
    }

    /// Return the sorted, duplicate-free pitch classes in this chord.
    #[must_use]
    pub fn pitch_classes(&self) -> Vec<u8> {
        let root = self.root.value() as i16;
        let mut pcs = self
            .quality
            .intervals()
            .iter()
            .chain(self.extensions.iter())
            .map(|interval| (root + i16::from(*interval)).rem_euclid(12) as u8)
            .collect::<Vec<_>>();
        pcs.sort_unstable();
        pcs.dedup();
        pcs
    }
}

impl From<Triad> for ChordObject {
    fn from(value: Triad) -> Self {
        let quality = match value.quality {
            TriadQuality::Major => QualityId::Major,
            TriadQuality::Minor => QualityId::Minor,
        };
        Self::new(value.root, quality)
    }
}

/// Errors raised while constructing or transforming harmonic structures.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum HarmonyError {
    /// A timeline must contain at least one chord.
    #[error("harmonic timeline must contain at least one chord")]
    EmptyTimeline,
    /// Timeline spans must be positive, ordered, and non-overlapping.
    #[error("invalid harmonic span at index {index}")]
    InvalidSpan {
        /// Index of the invalid span.
        index: usize,
    },
    /// A chord symbol was not recognised.
    #[error("invalid chord symbol `{symbol}`")]
    InvalidChord {
        /// Offending chord symbol.
        symbol: String,
    },
    /// A progression production was invalid.
    #[error("invalid progression production at index {index}: {detail}")]
    InvalidProduction {
        /// Index of the production.
        index: usize,
        /// Validation detail.
        detail: String,
    },
    /// A morphism does not apply to the current chord.
    #[error("morphism does not apply to {quality:?}")]
    UnsupportedMorphism {
        /// Current chord quality.
        quality: QualityId,
    },
}

/// Parse a compact chord symbol such as `Cmaj7`, `Am7`, or `F#dim`.
pub fn parse_chord_symbol(symbol: &str) -> Result<ChordObject, HarmonyError> {
    let mut chars = symbol.chars();
    let letter = chars.next().ok_or_else(|| HarmonyError::InvalidChord {
        symbol: symbol.to_owned(),
    })?;
    let mut root = match letter.to_ascii_uppercase() {
        'C' => 0_i16,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => {
            return Err(HarmonyError::InvalidChord {
                symbol: symbol.to_owned(),
            });
        }
    };
    let mut suffix = chars.as_str();
    if let Some(rest) = suffix.strip_prefix('#') {
        root += 1;
        suffix = rest;
    } else if let Some(rest) = suffix.strip_prefix('b') {
        root -= 1;
        suffix = rest;
    }
    let quality = match suffix {
        "" | "maj" => QualityId::Major,
        "m" | "min" => QualityId::Minor,
        "7" => QualityId::Dominant7,
        "m7" | "min7" => QualityId::Minor7,
        "maj7" | "M7" => QualityId::Major7,
        "dim" | "o" => QualityId::Diminished,
        "aug" | "+" => QualityId::Augmented,
        "sus2" => QualityId::Suspended2,
        "sus" | "sus4" => QualityId::Suspended4,
        _ => {
            return Err(HarmonyError::InvalidChord {
                symbol: symbol.to_owned(),
            });
        }
    };
    Ok(ChordObject::new(root.rem_euclid(12) as u8, quality))
}

/// A piecewise-constant harmonic context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonicTimeline {
    name: String,
    spans: Vec<(TickRange, ChordObject)>,
}

impl HarmonicTimeline {
    /// Construct a validated harmonic timeline.
    pub fn new(
        name: impl Into<String>,
        spans: Vec<(TickRange, ChordObject)>,
    ) -> Result<Self, HarmonyError> {
        if spans.is_empty() {
            return Err(HarmonyError::EmptyTimeline);
        }
        for (index, (range, _)) in spans.iter().enumerate() {
            let previous_end = index.checked_sub(1).map(|i| spans[i].0.end);
            if range.start >= range.end || previous_end.is_some_and(|end| range.start < end) {
                return Err(HarmonyError::InvalidSpan { index });
            }
        }
        Ok(Self {
            name: name.into(),
            spans,
        })
    }

    /// Build a timeline with one equally sized span per chord.
    pub fn from_chords(
        name: impl Into<String>,
        chords: Vec<ChordObject>,
        span_ticks: Ticks,
    ) -> Result<Self, HarmonyError> {
        if span_ticks <= 0 {
            return Err(HarmonyError::InvalidSpan { index: 0 });
        }
        let spans = chords
            .into_iter()
            .enumerate()
            .map(|(index, chord)| {
                let start = index as Ticks * span_ticks;
                (TickRange::new(start, start + span_ticks), chord)
            })
            .collect();
        Self::new(name, spans)
    }

    /// Borrow all timeline spans.
    #[must_use]
    pub fn spans(&self) -> &[(TickRange, ChordObject)] {
        &self.spans
    }

    /// Return this timeline with a new contextual display name.
    #[must_use]
    pub fn renamed(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Return the chord in force at `tick`, extending endpoint chords outward.
    #[must_use]
    pub fn chord_at(&self, tick: Ticks) -> &ChordObject {
        self.spans
            .iter()
            .find(|(range, _)| range.contains(tick))
            .map(|(_, chord)| chord)
            .unwrap_or_else(|| {
                if tick < self.spans[0].0.start {
                    &self.spans[0].1
                } else {
                    self.spans
                        .iter()
                        .rev()
                        .find(|(range, _)| range.start <= tick)
                        .map_or(&self.spans[0].1, |(_, chord)| chord)
                }
            })
    }
}

impl HarmonicContext for HarmonicTimeline {
    fn name(&self) -> &str {
        &self.name
    }

    fn pitch_classes_at(&self, tick: Ticks) -> Vec<u8> {
        self.chord_at(tick).pitch_classes()
    }

    fn root_at(&self, tick: Ticks) -> u8 {
        self.chord_at(tick).root.value() as u8
    }
}

/// Identifier for a state in a progression grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StateId(pub usize);

/// A class of chords accepted by a grammar state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordClass {
    /// Display name of the state.
    pub name: String,
    /// Optional quality restriction. `None` accepts every quality.
    pub quality: Option<QualityId>,
}

impl ChordClass {
    /// Construct an unrestricted chord class.
    #[must_use]
    pub fn any(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            quality: None,
        }
    }

    /// Construct a class restricted to one quality.
    #[must_use]
    pub fn quality(name: impl Into<String>, quality: QualityId) -> Self {
        Self {
            name: name.into(),
            quality: Some(quality),
        }
    }

    fn accepts(&self, chord: &ChordObject) -> bool {
        self.quality.is_none_or(|quality| quality == chord.quality)
    }
}

/// One Neo-Riemannian PLR generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlrGenerator {
    /// Parallel transformation.
    P,
    /// Leading-tone exchange.
    L,
    /// Relative transformation.
    R,
}

/// Functional harmonic move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionalMove {
    /// Resolve or restate tonic.
    Tonic,
    /// Move to subdominant.
    Subdominant,
    /// Move to dominant.
    Dominant,
}

/// Label carried by a progression production.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MorLabel {
    /// Identity morphism.
    Identity,
    /// A word in the PLR generators.
    Plr(Vec<PlrGenerator>),
    /// Functional T/S/D move.
    Functional(FunctionalMove),
    /// Dominant tritone substitution.
    TritoneSubstitution,
    /// Chromatic transposition preserving quality.
    Transpose(i8),
    /// Transposition that also changes chord quality.
    Substitute {
        /// Semitone root displacement.
        semitones: i8,
        /// Target quality.
        quality: QualityId,
    },
}

impl MorLabel {
    /// Apply this morphism to a chord.
    pub fn apply(&self, chord: &ChordObject) -> Result<ChordObject, HarmonyError> {
        let root = chord.root.value() as i16;
        let moved = |semitones: i8, quality| {
            ChordObject::new((root + i16::from(semitones)).rem_euclid(12) as u8, quality)
        };
        match self {
            Self::Identity => Ok(chord.clone()),
            Self::Transpose(semitones) => Ok(moved(*semitones, chord.quality)),
            Self::Substitute { semitones, quality } => Ok(moved(*semitones, *quality)),
            Self::TritoneSubstitution => Ok(moved(6, QualityId::Dominant7)),
            Self::Functional(function) => match function {
                FunctionalMove::Tonic => {
                    let offset = if chord.quality == QualityId::Dominant7 {
                        5
                    } else {
                        0
                    };
                    Ok(moved(offset, QualityId::Major7))
                }
                FunctionalMove::Subdominant => Ok(moved(5, QualityId::Major)),
                FunctionalMove::Dominant => {
                    let offset = if matches!(chord.quality, QualityId::Minor | QualityId::Minor7) {
                        5
                    } else {
                        7
                    };
                    Ok(moved(offset, QualityId::Dominant7))
                }
            },
            Self::Plr(word) => {
                let quality = match chord.quality {
                    QualityId::Major | QualityId::Major7 | QualityId::Dominant7 => {
                        TriadQuality::Major
                    }
                    QualityId::Minor | QualityId::Minor7 => TriadQuality::Minor,
                    quality => return Err(HarmonyError::UnsupportedMorphism { quality }),
                };
                let triad = Triad::new(root.into(), quality);
                let groupoid = PlrGroupoid;
                let mut morphism = PlrMor::id_at(triad);
                for generator in word {
                    let edge = match generator {
                        PlrGenerator::P => PlrMor::p(morphism.tgt),
                        PlrGenerator::L => PlrMor::l(morphism.tgt),
                        PlrGenerator::R => PlrMor::r(morphism.tgt),
                    };
                    morphism = groupoid
                        .compose(&morphism, &edge)
                        .expect("PLR word edges are composable by construction");
                }
                Ok(morphism.tgt.into())
            }
        }
    }
}

/// One weighted edge in a progression grammar.
#[derive(Debug, Clone, PartialEq)]
pub struct Production {
    /// Source state.
    pub from: StateId,
    /// Target state.
    pub to: StateId,
    /// Harmonic morphism.
    pub label: MorLabel,
    /// Relative selection weight.
    pub weight: f64,
}

/// A finite weighted progression grammar.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressionGrammar {
    name: String,
    states: Vec<ChordClass>,
    productions: Vec<Production>,
    start_state: StateId,
}

impl ProgressionGrammar {
    /// Construct and validate a progression grammar.
    pub fn new(
        name: impl Into<String>,
        states: Vec<ChordClass>,
        productions: Vec<Production>,
        start_state: StateId,
    ) -> Result<Self, HarmonyError> {
        if start_state.0 >= states.len() {
            return Err(HarmonyError::InvalidProduction {
                index: 0,
                detail: "start state is out of range".to_owned(),
            });
        }
        for (index, production) in productions.iter().enumerate() {
            if production.from.0 >= states.len() || production.to.0 >= states.len() {
                return Err(HarmonyError::InvalidProduction {
                    index,
                    detail: "state id is out of range".to_owned(),
                });
            }
            if !production.weight.is_finite() || production.weight <= 0.0 {
                return Err(HarmonyError::InvalidProduction {
                    index,
                    detail: "weight must be finite and positive".to_owned(),
                });
            }
            if let Some(source_quality) = states[production.from.0].quality {
                let representative = ChordObject::new(0, source_quality);
                let transformed = production.label.apply(&representative).map_err(|error| {
                    HarmonyError::InvalidProduction {
                        index,
                        detail: error.to_string(),
                    }
                })?;
                if !states[production.to.0].accepts(&transformed) {
                    return Err(HarmonyError::InvalidProduction {
                        index,
                        detail: "label result does not inhabit the target chord class".to_owned(),
                    });
                }
            }
        }
        Ok(Self {
            name: name.into(),
            states,
            productions,
            start_state,
        })
    }

    /// Grammar display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Borrow the grammar's weighted groupoid edges.
    #[must_use]
    pub fn productions(&self) -> &[Production] {
        &self.productions
    }

    /// Generate a deterministic one-chord-per-bar timeline.
    #[must_use]
    pub fn walk(&self, start: ChordObject, bars: u32, seed: u64) -> HarmonicTimeline {
        self.walk_with_span(start, bars, seed, BAR)
    }

    /// Generate a deterministic timeline with a caller-selected span size.
    #[must_use]
    pub fn walk_with_span(
        &self,
        start: ChordObject,
        bars: u32,
        seed: u64,
        span_ticks: Ticks,
    ) -> HarmonicTimeline {
        let count = bars.max(1);
        let width = span_ticks.max(1);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut current = start;
        let mut state = self
            .states
            .iter()
            .position(|class| class.accepts(&current))
            .map(StateId)
            .unwrap_or(self.start_state);
        let mut spans = Vec::with_capacity(count as usize);
        for index in 0..count {
            let start_tick = Ticks::from(index) * width;
            spans.push((
                TickRange::new(start_tick, start_tick + width),
                current.clone(),
            ));
            let outgoing = self
                .productions
                .iter()
                .filter(|production| production.from == state)
                .filter_map(|production| {
                    production.label.apply(&current).ok().and_then(|next| {
                        self.states[production.to.0]
                            .accepts(&next)
                            .then_some((production, next))
                    })
                })
                .collect::<Vec<_>>();
            let total = outgoing
                .iter()
                .map(|(production, _)| production.weight)
                .sum::<f64>();
            if total > 0.0 {
                let mut draw = rng.random::<f64>() * total;
                let mut selected = outgoing.last().cloned();
                for candidate in &outgoing {
                    draw -= candidate.0.weight;
                    if draw < 0.0 {
                        selected = Some((candidate.0, candidate.1.clone()));
                        break;
                    }
                }
                if let Some((production, next)) = selected {
                    state = production.to;
                    current = next;
                }
            }
        }
        HarmonicTimeline::new(self.name.clone(), spans)
            .expect("walk constructs positive, ordered harmonic spans")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chord_symbols_and_pitch_classes() {
        let chord = parse_chord_symbol("Cmaj7").unwrap();
        assert_eq!(chord.pitch_classes(), vec![0, 4, 7, 11]);
        assert_eq!(
            parse_chord_symbol("Bbm7").unwrap().pitch_classes(),
            vec![1, 5, 8, 10]
        );
    }

    #[test]
    fn triad_lifts_into_the_general_chord_object() {
        let chord = ChordObject::from(Triad::new(0, TriadQuality::Major));
        assert_eq!(chord.root.value(), 0);
        assert_eq!(chord.quality, QualityId::Major);
        assert_eq!(chord.pitch_classes(), vec![0, 4, 7]);
    }

    #[test]
    fn timeline_implements_piecewise_harmonic_context() {
        let timeline = HarmonicTimeline::from_chords(
            "changes",
            vec![
                parse_chord_symbol("Cmaj7").unwrap(),
                parse_chord_symbol("G7").unwrap(),
            ],
            480,
        )
        .unwrap();
        assert_eq!(timeline.root_at(0), 0);
        assert_eq!(timeline.root_at(480), 7);
        assert!(timeline.is_chord_tone(67, 480));
    }

    fn branching() -> ProgressionGrammar {
        ProgressionGrammar::new(
            "branching",
            vec![ChordClass::any("any")],
            vec![
                Production {
                    from: StateId(0),
                    to: StateId(0),
                    label: MorLabel::Transpose(5),
                    weight: 1.0,
                },
                Production {
                    from: StateId(0),
                    to: StateId(0),
                    label: MorLabel::Transpose(7),
                    weight: 1.0,
                },
            ],
            StateId(0),
        )
        .unwrap()
    }

    #[test]
    fn seeded_walk_is_reproducible_and_seed_sensitive() {
        let grammar = branching();
        let start = parse_chord_symbol("C").unwrap();
        assert_eq!(
            grammar.walk(start.clone(), 32, 17),
            grammar.walk(start.clone(), 32, 17)
        );
        assert_ne!(
            grammar.walk(start.clone(), 32, 17),
            grammar.walk(start, 32, 18)
        );
    }

    #[test]
    fn plr_words_use_existing_groupoid_actions() {
        let c = parse_chord_symbol("C").unwrap();
        let transformed = MorLabel::Plr(vec![PlrGenerator::P, PlrGenerator::R])
            .apply(&c)
            .unwrap();
        assert_eq!(transformed.quality, QualityId::Major);
    }

    #[test]
    fn invalid_timeline_spans_are_rejected() {
        let chord = parse_chord_symbol("C").unwrap();
        assert!(matches!(
            HarmonicTimeline::new(
                "overlap",
                vec![
                    (TickRange::new(0, 480), chord.clone()),
                    (TickRange::new(240, 720), chord),
                ],
            ),
            Err(HarmonyError::InvalidSpan { index: 1 })
        ));
    }
}
