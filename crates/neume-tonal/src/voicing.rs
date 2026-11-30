//! Keyboard voicing requests adapted to the global realization engine.
//!
//! This module enumerates a finite candidate space; it never chooses a voicing
//! greedily. Hard range/top-line checks and exact local/transition costs are
//! registered with [`neume_realize::RealizationEngine`], which selects the
//! globally best path.

use std::collections::BTreeSet;

use neume_core::{MidiEvent, Pattern};
use neume_realize::{
    AssignmentRole, CandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CandidateTransition, CardinalityEvent, CardinalityOperation, ConstraintViolation,
    CorrespondenceBranch, CorrespondenceRecord, ExactCost, ExactQuantity, GeneratedCandidate,
    GeneratedLayer, HardConstraint, HardConstraintEvaluator, HardConstraintKind,
    HardConstraintRegistry, MaterializationDraft, MaterializationError, MaterializationRegistry,
    Materializer, MaterializerName, OutputProvenance, OutputReference, RealizationError,
    RealizationPolicy, RealizationRequest, RealizationResult, SoftPolicyEvaluator, SoftPolicyKind,
    SoftPolicyRegistry, SoftPolicyTerm, StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Entity, EntityId, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload,
    ExtensionText, ExtensionValue, MusicalContext, MusicalDiagram, PackageRef, ProvenanceSource,
    SourceReference,
};

use crate::{AlteredDegree, ChordSymbol, DegreeNumber, SpelledPitchClass, TonalChord};

const RANGE: &str = "neume.tonal.keyboard.constraint.range";
const TOP_LINE: &str = "neume.tonal.keyboard.constraint.top_line";
const VOICE_LEADING: &str = "neume.tonal.keyboard.policy.voice_leading";
const COMMON_TONES: &str = "neume.tonal.keyboard.policy.common_tones";
const SPACING: &str = "neume.tonal.keyboard.policy.spacing";
const GENERATOR: &str = "neume.tonal.keyboard.generator";
const MATERIALIZER: &str = "neume.tonal.keyboard.materializer.midi";

/// Inclusive MIDI-note range requested from a keyboard realization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiRange {
    /// Lowest permitted note.
    pub low: u8,
    /// Highest permitted note.
    pub high: u8,
}

impl MidiRange {
    /// Construct a nonempty inclusive range.
    pub fn new(low: u8, high: u8) -> Result<Self, TonalVoicingError> {
        if low > high || high > 127 {
            Err(TonalVoicingError::InvalidRange { low, high })
        } else {
            Ok(Self { low, high })
        }
    }

    /// Whether a note is inside the range.
    #[must_use]
    pub const fn contains(self, note: u8) -> bool {
        note >= self.low && note <= self.high
    }
}

/// Keyboard texture family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingTexture {
    /// Adjacent chord members in the narrowest ascending placement.
    Close,
    /// Alternate members displaced upward by an octave.
    Open,
    /// Close position with the second-highest voice lowered an octave.
    Drop2,
    /// Close position with the third-highest voice lowered an octave.
    Drop3,
    /// Root, guide tones, and optional doubled root; fifths are omitted first.
    Shell,
    /// At least a fourth between adjacent upper voices where possible.
    Spread,
}

/// Inversion search constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicingInversion {
    /// Root in the bass.
    Root,
    /// A specific structural degree in the bass.
    Degree(DegreeNumber),
    /// Enumerate every chord-member inversion and let global search choose.
    Any,
}

/// How additional voices are filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubling {
    /// Do not exceed the number of selected chord members.
    None,
    /// Double the root first.
    Root,
    /// Double the fifth first.
    Fifth,
    /// Double the current top voice.
    Top,
}

/// Hard top-line requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopLine {
    /// Exact MIDI note.
    Exact(u8),
    /// Any register of one pitch class.
    PitchClass(SpelledPitchClass),
}

/// Chord-derived bass behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassMotion {
    /// Use the selected inversion.
    Inversion,
    /// Force the root as the lowest note.
    Root,
    /// Force the fifth as the lowest note.
    Fifth,
}

/// Ordering used when materializing chord tones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpeggioMotion {
    /// Sound voices together.
    Block,
    /// Low to high.
    Ascending,
    /// High to low.
    Descending,
    /// Outside voices toward the center.
    OutsideIn,
}

/// Timing gesture applied by the registered MIDI materializer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseMotion {
    /// Simultaneous sustained chord.
    Sustain,
    /// Stagger voices by an exact tick interval.
    Strum {
        /// Ticks between adjacent attacks.
        step_ticks: i64,
    },
    /// Rearticulate each selected voice in arpeggio order.
    Arpeggiate {
        /// Ticks between adjacent attacks.
        step_ticks: i64,
    },
}

/// Concise package-owned keyboard realization request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardVoicingSpec {
    /// Texture family.
    pub texture: VoicingTexture,
    /// Register/range target.
    pub range: MidiRange,
    /// Number of voices.
    pub voices: u8,
    /// Allowed inversions.
    pub inversion: VoicingInversion,
    /// Doubling strategy.
    pub doubling: Doubling,
    /// Require exact common pitches to be held when globally possible.
    pub hold_common_tones: bool,
    /// Optional hard melody/top-line constraint.
    pub top_line: Option<TopLine>,
    /// Bass derivation.
    pub bass_motion: BassMotion,
    /// Materialized tone order.
    pub arpeggio: ArpeggioMotion,
    /// Materialized phrase timing.
    pub phrase: PhraseMotion,
    /// Exact soft weight for total voice displacement.
    pub voice_leading_weight: u64,
    /// Exact soft weight for failing to retain common tones.
    pub common_tone_weight: u64,
}

impl KeyboardVoicingSpec {
    /// Four-voice close-position request with global inversion choice.
    #[must_use]
    pub fn close(range: MidiRange) -> Self {
        Self {
            texture: VoicingTexture::Close,
            range,
            voices: 4,
            inversion: VoicingInversion::Any,
            doubling: Doubling::Root,
            hold_common_tones: true,
            top_line: None,
            bass_motion: BassMotion::Inversion,
            arpeggio: ArpeggioMotion::Block,
            phrase: PhraseMotion::Sustain,
            voice_leading_weight: 4,
            common_tone_weight: 3,
        }
    }

    /// Replace the texture.
    #[must_use]
    pub const fn with_texture(mut self, texture: VoicingTexture) -> Self {
        self.texture = texture;
        self
    }

    /// Replace voice count.
    #[must_use]
    pub const fn with_voices(mut self, voices: u8) -> Self {
        self.voices = voices;
        self
    }

    /// Replace inversion constraint.
    #[must_use]
    pub const fn with_inversion(mut self, inversion: VoicingInversion) -> Self {
        self.inversion = inversion;
        self
    }

    /// Replace doubling.
    #[must_use]
    pub const fn with_doubling(mut self, doubling: Doubling) -> Self {
        self.doubling = doubling;
        self
    }

    /// Add a hard top line.
    #[must_use]
    pub const fn with_top_line(mut self, top_line: TopLine) -> Self {
        self.top_line = Some(top_line);
        self
    }

    /// Replace bass behavior.
    #[must_use]
    pub const fn with_bass_motion(mut self, bass_motion: BassMotion) -> Self {
        self.bass_motion = bass_motion;
        self
    }

    /// Replace arpeggio and phrase gestures.
    #[must_use]
    pub const fn with_motion(mut self, arpeggio: ArpeggioMotion, phrase: PhraseMotion) -> Self {
        self.arpeggio = arpeggio;
        self.phrase = phrase;
        self
    }
}

/// One inspectable finite voicing candidate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeyboardVoicingCandidate {
    /// Ascending MIDI notes.
    pub notes: Vec<u8>,
    /// Structural degree in the bass.
    pub inversion: DegreeNumber,
    /// Texture that produced the candidate.
    pub texture: VoicingTexture,
}

/// Complete high-level progression plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardVoicingPlan {
    progression: Vec<TonalChord>,
    spec: KeyboardVoicingSpec,
    maximum_candidates: usize,
}

impl KeyboardVoicingPlan {
    /// Construct a finite progression search plan.
    pub fn new(
        progression: impl Into<Vec<TonalChord>>,
        spec: KeyboardVoicingSpec,
    ) -> Result<Self, TonalVoicingError> {
        let progression = progression.into();
        if progression.is_empty() {
            return Err(TonalVoicingError::EmptyProgression);
        }
        if !(2..=8).contains(&spec.voices) {
            return Err(TonalVoicingError::InvalidVoiceCount(spec.voices));
        }
        Ok(Self {
            progression,
            spec,
            maximum_candidates: 64,
        })
    }

    /// Replace the finite per-position bound.
    pub fn with_maximum_candidates(mut self, maximum: usize) -> Result<Self, TonalVoicingError> {
        if maximum == 0 {
            return Err(TonalVoicingError::ZeroCandidateBound);
        }
        self.maximum_candidates = maximum;
        Ok(self)
    }

    /// Chords in progression order.
    #[must_use]
    pub fn progression(&self) -> &[TonalChord] {
        &self.progression
    }

    /// Package-owned ergonomic request.
    #[must_use]
    pub const fn spec(&self) -> &KeyboardVoicingSpec {
        &self.spec
    }

    /// Finite number of candidates considered at each progression position.
    #[must_use]
    pub const fn maximum_candidates(&self) -> usize {
        self.maximum_candidates
    }

    /// Enumerate, never greedily select, one bounded candidate layer.
    pub fn candidates(
        &self,
        position: usize,
    ) -> Result<Vec<KeyboardVoicingCandidate>, TonalVoicingError> {
        let chord = self
            .progression
            .get(position)
            .ok_or(TonalVoicingError::MissingPosition(position))?;
        enumerate_candidates(chord, &self.spec, self.maximum_candidates)
    }

    /// Build hard and soft global-search policy terms.
    pub fn realization_policy(&self) -> Result<RealizationPolicy, TonalVoicingError> {
        let mut hard = vec![HardConstraint::new(
            HardConstraintKind::new(RANGE)?,
            payload([
                integer_field("low", i64::from(self.spec.range.low))?,
                integer_field("high", i64::from(self.spec.range.high))?,
            ])?,
        )];
        if let Some(top) = self.spec.top_line {
            hard.push(HardConstraint::new(
                HardConstraintKind::new(TOP_LINE)?,
                match top {
                    TopLine::Exact(note) => payload([
                        symbol_field("kind", "exact")?,
                        integer_field("value", i64::from(note))?,
                    ])?,
                    TopLine::PitchClass(pitch) => payload([
                        symbol_field("kind", "pitch_class")?,
                        integer_field("value", i64::from(pitch.pitch_class().value() as u8))?,
                    ])?,
                },
            ));
        }
        let soft = vec![
            SoftPolicyTerm::new(
                SoftPolicyKind::new(VOICE_LEADING)?,
                ExactQuantity::new(self.spec.voice_leading_weight, 1)?,
                ExtensionPayload::new(),
            ),
            SoftPolicyTerm::new(
                SoftPolicyKind::new(COMMON_TONES)?,
                ExactQuantity::new(self.spec.common_tone_weight, 1)?,
                payload([bool_field("hold", self.spec.hold_common_tones)?])?,
            ),
            SoftPolicyTerm::new(
                SoftPolicyKind::new(SPACING)?,
                ExactQuantity::new(1, 1)?,
                ExtensionPayload::new(),
            ),
        ];
        Ok(
            RealizationPolicy::new(hard, soft)?.with_tie_break_order(vec![
                SoftPolicyKind::new(VOICE_LEADING)?,
                SoftPolicyKind::new(COMMON_TONES)?,
                SoftPolicyKind::new(SPACING)?,
            ])?,
        )
    }

    /// Install the bounded generator and package policy evaluators into the
    /// existing global realization registries.
    pub fn register_with(
        &self,
        context: MusicalContext,
        generators: &mut CandidateGeneratorRegistry,
        hard: &mut HardConstraintRegistry,
        soft: &mut SoftPolicyRegistry,
    ) -> Result<(), TonalVoicingError> {
        generators.register(KeyboardVoicingGenerator::new(context, self.clone())?)?;
        register_keyboard_policy_evaluators(hard, soft)?;
        Ok(())
    }
}

/// Backend fields used when registering the keyboard MIDI materializer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardMaterializationSpec {
    duration_ticks: i64,
    velocity: u8,
    channel: u8,
}

impl KeyboardMaterializationSpec {
    /// Construct validated MIDI materialization settings.
    pub fn new(duration_ticks: i64, velocity: u8, channel: u8) -> Result<Self, TonalVoicingError> {
        if duration_ticks <= 0 || velocity == 0 || velocity > 127 || channel > 15 {
            return Err(TonalVoicingError::InvalidMaterialization);
        }
        Ok(Self {
            duration_ticks,
            velocity,
            channel,
        })
    }

    /// Duration of one materialized progression position.
    #[must_use]
    pub const fn duration_ticks(self) -> i64 {
        self.duration_ticks
    }

    /// MIDI attack velocity.
    #[must_use]
    pub const fn velocity(self) -> u8 {
        self.velocity
    }

    /// MIDI channel.
    #[must_use]
    pub const fn channel(self) -> u8 {
        self.channel
    }
}

/// Stable identities installed by [`register_keyboard_runtime`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardRuntimeRegistration {
    generator: CandidateGeneratorName,
    materializer: MaterializerName,
    hard_constraints: Vec<HardConstraintKind>,
    soft_policies: Vec<SoftPolicyKind>,
}

impl KeyboardRuntimeRegistration {
    /// Registered bounded candidate generator.
    #[must_use]
    pub const fn generator(&self) -> &CandidateGeneratorName {
        &self.generator
    }

    /// Registered MIDI materializer.
    #[must_use]
    pub const fn materializer(&self) -> &MaterializerName {
        &self.materializer
    }

    /// Registered hard constraint evaluators in canonical order.
    #[must_use]
    pub fn hard_constraints(&self) -> &[HardConstraintKind] {
        &self.hard_constraints
    }

    /// Registered soft policy evaluators in canonical order.
    #[must_use]
    pub fn soft_policies(&self) -> &[SoftPolicyKind] {
        &self.soft_policies
    }
}

/// Install one high-level keyboard plan into the generic realization and
/// materialization registries.
///
/// Candidate generation, hard feasibility, soft global path costs, and MIDI
/// materialization remain separate registered abstractions. This helper is a
/// package-owned composition root for callers that want the complete keyboard
/// stack without spelling each stable registry key.
pub fn register_keyboard_runtime(
    plan: &KeyboardVoicingPlan,
    context: MusicalContext,
    materialization: KeyboardMaterializationSpec,
    generators: &mut CandidateGeneratorRegistry,
    hard: &mut HardConstraintRegistry,
    soft: &mut SoftPolicyRegistry,
    materializers: &mut MaterializationRegistry<MidiEvent>,
) -> Result<KeyboardRuntimeRegistration, TonalVoicingError> {
    plan.register_with(context, generators, hard, soft)?;
    materializers.register(KeyboardMaterializer::from_spec(
        materialization.duration_ticks,
        materialization.velocity,
        materialization.channel,
        plan.spec(),
    )?)?;
    Ok(KeyboardRuntimeRegistration {
        generator: CandidateGeneratorName::new(GENERATOR)?,
        materializer: MaterializerName::new(MATERIALIZER)?,
        hard_constraints: [RANGE, TOP_LINE]
            .into_iter()
            .map(HardConstraintKind::new)
            .collect::<Result<_, _>>()?,
        soft_policies: [VOICE_LEADING, COMMON_TONES, SPACING]
            .into_iter()
            .map(SoftPolicyKind::new)
            .collect::<Result<_, _>>()?,
    })
}

/// Candidate generator that adapts a [`KeyboardVoicingPlan`] to global search.
pub struct KeyboardVoicingGenerator {
    name: CandidateGeneratorName,
    context: MusicalContext,
    plan: KeyboardVoicingPlan,
}

impl KeyboardVoicingGenerator {
    /// Bind a plan to the structural context used for concrete voice entities.
    pub fn new(
        context: MusicalContext,
        plan: KeyboardVoicingPlan,
    ) -> Result<Self, TonalVoicingError> {
        Ok(Self {
            name: CandidateGeneratorName::new(GENERATOR)?,
            context,
            plan,
        })
    }
}

impl CandidateGenerator for KeyboardVoicingGenerator {
    fn name(&self) -> &CandidateGeneratorName {
        &self.name
    }

    fn maximum_candidates(&self) -> usize {
        self.plan.maximum_candidates
    }

    fn generate(
        &self,
        request: &RealizationRequest,
        position: usize,
        preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError> {
        let abstract_entities = request
            .abstract_material()
            .entities()
            .map(Entity::id)
            .collect::<Vec<_>>();
        if abstract_entities.len() != 1 {
            return Err(RealizationError::InvalidDiagnosticPayload(
                "keyboard voicing expects one abstract chord entity".to_owned(),
            ));
        }
        let blueprints = self
            .plan
            .candidates(position)
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
        let mut candidates = Vec::with_capacity(blueprints.len());
        for (candidate_index, blueprint) in blueprints.iter().enumerate() {
            candidates.push(build_generated_candidate(
                request,
                &self.context,
                abstract_entities[0],
                position,
                candidate_index,
                blueprint,
                &self.plan,
            )?);
        }
        let mut transitions = Vec::new();
        for previous in preceding {
            for candidate in &candidates {
                transitions.push(build_transition(previous, candidate)?);
            }
        }
        GeneratedLayer::new(candidates, transitions)
    }
}

/// Register generator-independent hard checks and exact soft costs.
pub fn register_keyboard_policy_evaluators(
    hard: &mut HardConstraintRegistry,
    soft: &mut SoftPolicyRegistry,
) -> Result<(), RealizationError> {
    hard.register(HardConstraintKind::new(RANGE)?, KeyboardHardEvaluator)?;
    hard.register(HardConstraintKind::new(TOP_LINE)?, KeyboardHardEvaluator)?;
    soft.register(SoftPolicyKind::new(VOICE_LEADING)?, KeyboardSoftEvaluator)?;
    soft.register(SoftPolicyKind::new(COMMON_TONES)?, KeyboardSoftEvaluator)?;
    soft.register(SoftPolicyKind::new(SPACING)?, KeyboardSoftEvaluator)?;
    Ok(())
}

struct KeyboardHardEvaluator;

impl HardConstraintEvaluator for KeyboardHardEvaluator {
    fn evaluate(
        &self,
        _request: &RealizationRequest,
        constraint: &HardConstraint,
        candidate: &GeneratedCandidate,
    ) -> Result<Vec<ConstraintViolation>, RealizationError> {
        let notes = candidate_notes(candidate)?;
        let violated = match constraint.kind().as_str() {
            RANGE => {
                let low = integer(constraint.parameters(), "low")?;
                let high = integer(constraint.parameters(), "high")?;
                notes
                    .iter()
                    .any(|note| i64::from(*note) < low || i64::from(*note) > high)
            }
            TOP_LINE => {
                let top = notes.last().copied().ok_or_else(|| {
                    RealizationError::InvalidDiagnosticPayload("empty voicing".to_owned())
                })?;
                let value = integer(constraint.parameters(), "value")?;
                match symbol(constraint.parameters(), "kind")? {
                    "exact" => i64::from(top) != value,
                    "pitch_class" => i64::from(top % 12) != value,
                    other => {
                        return Err(RealizationError::InvalidDiagnosticPayload(format!(
                            "unknown top-line kind `{other}`"
                        )));
                    }
                }
            }
            _ => false,
        };
        if violated {
            Ok(vec![ConstraintViolation::new(
                constraint.kind().clone(),
                candidate
                    .concrete()
                    .entities()
                    .map(Entity::id)
                    .collect::<Vec<_>>(),
                candidate.description().clone(),
            )?])
        } else {
            Ok(Vec::new())
        }
    }
}

struct KeyboardSoftEvaluator;

impl SoftPolicyEvaluator for KeyboardSoftEvaluator {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        term: &SoftPolicyTerm,
        candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, RealizationError> {
        let notes = candidate_notes(candidate)?;
        let cost = match term.kind().as_str() {
            SPACING => notes
                .windows(2)
                .map(|pair| u64::from(pair[1].saturating_sub(pair[0]).abs_diff(7)))
                .sum(),
            _ => 0,
        };
        exact_cost(cost)
    }

    fn transition_cost(
        &self,
        _request: &RealizationRequest,
        term: &SoftPolicyTerm,
        preceding: &GeneratedCandidate,
        candidate: &GeneratedCandidate,
        _transition: &CandidateTransition,
    ) -> Result<ExactCost, RealizationError> {
        let left = candidate_notes(preceding)?;
        let right = candidate_notes(candidate)?;
        let cost = match term.kind().as_str() {
            VOICE_LEADING => left
                .iter()
                .zip(&right)
                .map(|(left, right)| u64::from(left.abs_diff(*right)))
                .sum(),
            COMMON_TONES => {
                if !boolean(term.parameters(), "hold")? {
                    return exact_cost(0);
                }
                let held = left
                    .iter()
                    .zip(&right)
                    .filter(|(left, right)| left == right)
                    .count();
                u64::try_from(left.len().saturating_sub(held))
                    .map_err(|_| RealizationError::ExactArithmeticOverflow)?
            }
            _ => 0,
        };
        exact_cost(cost)
    }
}

/// MIDI materializer for one globally selected keyboard chord.
pub struct KeyboardMaterializer {
    name: MaterializerName,
    duration_ticks: i64,
    velocity: u8,
    channel: u8,
    arpeggio: ArpeggioMotion,
    phrase: PhraseMotion,
}

impl KeyboardMaterializer {
    /// Construct a materializer with validated MIDI/timing fields.
    pub fn new(
        duration_ticks: i64,
        velocity: u8,
        channel: u8,
        arpeggio: ArpeggioMotion,
        phrase: PhraseMotion,
    ) -> Result<Self, TonalVoicingError> {
        if duration_ticks <= 0 || velocity == 0 || velocity > 127 || channel > 15 {
            return Err(TonalVoicingError::InvalidMaterialization);
        }
        Ok(Self {
            name: MaterializerName::new(MATERIALIZER)?,
            duration_ticks,
            velocity,
            channel,
            arpeggio,
            phrase,
        })
    }

    /// Construct from the motion fields of a high-level voicing request.
    pub fn from_spec(
        duration_ticks: i64,
        velocity: u8,
        channel: u8,
        spec: &KeyboardVoicingSpec,
    ) -> Result<Self, TonalVoicingError> {
        Self::new(
            duration_ticks,
            velocity,
            channel,
            spec.arpeggio,
            spec.phrase,
        )
    }
}

impl Materializer<MidiEvent> for KeyboardMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.name
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<MidiEvent>, MaterializationError> {
        let mut voices = result
            .concrete()
            .entities()
            .map(|entity| {
                let note = entity_note(entity).expect("keyboard generator stores a MIDI note");
                (entity.id(), note)
            })
            .collect::<Vec<_>>();
        voices.sort_by_key(|(_, note)| *note);
        order_voices(&mut voices, self.arpeggio);
        let step = match self.phrase {
            PhraseMotion::Sustain => 0,
            PhraseMotion::Strum { step_ticks } | PhraseMotion::Arpeggiate { step_ticks } => {
                step_ticks.max(0)
            }
        };
        let mut events = Vec::with_capacity(voices.len());
        let mut provenance = Vec::with_capacity(voices.len());
        for (index, (entity, note)) in voices.into_iter().enumerate() {
            let index_ticks = i64::try_from(index).unwrap_or(i64::MAX);
            let start = step.saturating_mul(index_ticks);
            let duration = self.duration_ticks.saturating_sub(start).max(1);
            let event = MidiEvent::new(start, duration, note, self.velocity, self.channel)
                .expect("constructor fields were validated");
            let fingerprint = payload([
                integer_field("start", start).expect("built-in payload is valid"),
                integer_field("duration", duration).expect("built-in payload is valid"),
                integer_field("pitch", i64::from(note)).expect("built-in payload is valid"),
                integer_field("velocity", i64::from(self.velocity))
                    .expect("built-in payload is valid"),
                integer_field("channel", i64::from(self.channel))
                    .expect("built-in payload is valid"),
            ])
            .expect("built-in payload is valid");
            let decisions = payload([
                symbol_field("arpeggio", arpeggio_symbol(self.arpeggio))
                    .expect("built-in payload is valid"),
                symbol_field("phrase", phrase_symbol(self.phrase))
                    .expect("built-in payload is valid"),
            ])
            .expect("built-in payload is valid");
            provenance.push(OutputProvenance::from_result(
                result,
                OutputReference::Event(index),
                entity,
                fingerprint,
                decisions,
            )?);
            events.push(event);
        }
        Ok(MaterializationDraft {
            pattern: Pattern::from_events(events, "tonal-keyboard"),
            controls: Vec::new(),
            provenance,
        })
    }
}

/// Keyboard voicing construction failure.
#[derive(Debug, thiserror::Error)]
pub enum TonalVoicingError {
    /// Invalid range.
    #[error("invalid MIDI range {low}..={high}")]
    InvalidRange {
        /// Low endpoint.
        low: u8,
        /// High endpoint.
        high: u8,
    },
    /// Progression had no chords.
    #[error("keyboard voicing progression must not be empty")]
    EmptyProgression,
    /// Voice count is outside 2..=8.
    #[error("keyboard voice count {0} is outside 2..=8")]
    InvalidVoiceCount(u8),
    /// Candidate bound was zero.
    #[error("keyboard candidate bound must be nonzero")]
    ZeroCandidateBound,
    /// Requested progression position is absent.
    #[error("keyboard progression has no position {0}")]
    MissingPosition(usize),
    /// No candidate could be generated.
    #[error("no keyboard voicing candidate satisfies the structural request")]
    NoCandidates,
    /// MIDI materializer fields were invalid.
    #[error("invalid keyboard MIDI materialization fields")]
    InvalidMaterialization,
    /// Generic materialization registry rejected the adapter or output.
    #[error(transparent)]
    Materialization(#[from] MaterializationError),
    /// Global realization carrier rejected an adapter.
    #[error(transparent)]
    Realization(#[from] RealizationError),
    /// Structural payload rejected an adapter.
    #[error("invalid keyboard structural payload: {0}")]
    Payload(String),
}

fn enumerate_candidates(
    chord: &TonalChord,
    spec: &KeyboardVoicingSpec,
    maximum: usize,
) -> Result<Vec<KeyboardVoicingCandidate>, TonalVoicingError> {
    let degrees = selected_degrees(chord, spec.texture);
    let inversions = match spec.inversion {
        VoicingInversion::Root => vec![degree(1)],
        VoicingInversion::Degree(number) => vec![number],
        VoicingInversion::Any => degrees.iter().map(|degree| degree.number()).collect(),
    };
    let mut candidates = BTreeSet::new();
    for inversion in inversions {
        let Some(index) = degrees
            .iter()
            .position(|degree| degree.number() == inversion)
        else {
            continue;
        };
        let mut ordered = degrees[index..]
            .iter()
            .chain(&degrees[..index])
            .map(|degree| degree_pitch_class(chord, *degree))
            .collect::<Vec<_>>();
        fill_voices(&mut ordered, usize::from(spec.voices), spec.doubling, chord);
        ordered.truncate(usize::from(spec.voices));
        for bass_octave in 1_u8..=8 {
            let mut notes = ascend_pitch_classes(&ordered, bass_octave.saturating_mul(12));
            apply_texture(&mut notes, spec.texture);
            apply_bass_motion(&mut notes, chord, spec.bass_motion);
            notes.sort_unstable();
            if notes.iter().all(|note| *note <= 127) {
                let inversion = match spec.bass_motion {
                    BassMotion::Root => degree(1),
                    BassMotion::Fifth => degree(5),
                    BassMotion::Inversion => inversion,
                };
                candidates.insert(KeyboardVoicingCandidate {
                    notes,
                    inversion,
                    texture: spec.texture,
                });
            }
            if candidates.len() >= maximum {
                break;
            }
        }
        if candidates.len() >= maximum {
            break;
        }
    }
    if candidates.is_empty() {
        Err(TonalVoicingError::NoCandidates)
    } else {
        Ok(candidates.into_iter().take(maximum).collect())
    }
}

fn selected_degrees(chord: &TonalChord, texture: VoicingTexture) -> Vec<AlteredDegree> {
    let all = chord.degrees().into_iter().collect::<Vec<_>>();
    if texture != VoicingTexture::Shell {
        return all;
    }
    let mut shell = all
        .iter()
        .copied()
        .filter(|degree| matches!(degree.number().simple_number(), 1 | 3 | 7))
        .collect::<Vec<_>>();
    if shell.len() < 3 {
        let additions = all
            .into_iter()
            .filter(|degree| !shell.contains(degree))
            .take(3 - shell.len())
            .collect::<Vec<_>>();
        shell.extend(additions);
    }
    shell
}

fn fill_voices(pitch_classes: &mut Vec<u8>, voices: usize, doubling: Doubling, chord: &TonalChord) {
    if doubling == Doubling::None {
        return;
    }
    while pitch_classes.len() < voices {
        let value = match doubling {
            Doubling::Root => chord.root().pitch_class().value() as u8,
            Doubling::Fifth => {
                let fifth = chord
                    .degrees()
                    .into_iter()
                    .find(|degree| degree.number().simple_number() == 5)
                    .unwrap_or_else(|| AlteredDegree::natural(1).expect("degree is valid"));
                degree_pitch_class(chord, fifth)
            }
            Doubling::Top => pitch_classes.last().copied().unwrap_or(0),
            Doubling::None => break,
        };
        pitch_classes.push(value);
    }
}

fn ascend_pitch_classes(pitch_classes: &[u8], floor: u8) -> Vec<u8> {
    let mut notes = Vec::with_capacity(pitch_classes.len());
    for pitch_class in pitch_classes {
        let mut note = floor.saturating_add(*pitch_class);
        while notes.last().is_some_and(|previous| note <= *previous) {
            note = note.saturating_add(12);
        }
        notes.push(note);
    }
    notes
}

fn apply_texture(notes: &mut [u8], texture: VoicingTexture) {
    match texture {
        VoicingTexture::Open => {
            for (index, note) in notes.iter_mut().enumerate() {
                if index % 2 == 1 {
                    *note = note.saturating_add(12);
                }
            }
        }
        VoicingTexture::Drop2 if notes.len() >= 2 => {
            let index = notes.len() - 2;
            notes[index] = notes[index].saturating_sub(12);
        }
        VoicingTexture::Drop3 if notes.len() >= 3 => {
            let index = notes.len() - 3;
            notes[index] = notes[index].saturating_sub(12);
        }
        VoicingTexture::Spread => {
            notes.sort_unstable();
            for index in 1..notes.len() {
                while notes[index].saturating_sub(notes[index - 1]) < 5 {
                    notes[index] = notes[index].saturating_add(12);
                }
            }
        }
        VoicingTexture::Close
        | VoicingTexture::Shell
        | VoicingTexture::Drop2
        | VoicingTexture::Drop3 => {}
    }
}

fn apply_bass_motion(notes: &mut [u8], chord: &TonalChord, motion: BassMotion) {
    if notes.is_empty() || motion == BassMotion::Inversion {
        return;
    }
    let pitch_class = match motion {
        BassMotion::Root => chord.root().pitch_class().value() as u8,
        BassMotion::Fifth => chord
            .degrees()
            .into_iter()
            .find(|degree| degree.number().simple_number() == 5)
            .map_or(chord.root().pitch_class().value() as u8, |degree| {
                degree_pitch_class(chord, degree)
            }),
        BassMotion::Inversion => return,
    };
    notes[0] = (notes[0] / 12)
        .saturating_mul(12)
        .saturating_add(pitch_class);
}

fn degree_pitch_class(chord: &TonalChord, degree: AlteredDegree) -> u8 {
    (i16::from(chord.root().pitch_class().value() as u8)
        + i16::from(degree.default_semitones())
        + i16::from(degree.alteration().semitones()))
    .rem_euclid(12) as u8
}

#[allow(clippy::too_many_arguments)]
fn build_generated_candidate(
    request: &RealizationRequest,
    context: &MusicalContext,
    abstract_entity: EntityId,
    position: usize,
    candidate_index: usize,
    blueprint: &KeyboardVoicingCandidate,
    plan: &KeyboardVoicingPlan,
) -> Result<GeneratedCandidate, RealizationError> {
    let mut builder = MusicalDiagram::builder(context);
    let mut entities = Vec::new();
    for (voice, note) in blueprint.notes.iter().copied().enumerate() {
        let entity = Entity::new(
            context,
            EntityKey::new(format!("keyboard.{position}.{candidate_index}.{voice}"))?,
            EntityKind::new("neume.tonal.keyboard_voice")?,
            payload([
                integer_field("midi_note", i64::from(note))?,
                count_field("voice", voice)?,
            ])?,
        );
        entities.push(entity.id());
        builder.add_entity(entity)?;
    }
    let concrete = builder.build()?;
    let correspondence = CorrespondenceRecord::new(
        request.abstract_material(),
        &concrete,
        entities
            .iter()
            .copied()
            .map(|target| {
                CorrespondenceBranch::new(abstract_entity, target, ExtensionPayload::new())
            })
            .collect::<Vec<_>>(),
        provenance("candidate.correspondence")?,
    )?;
    let cardinality = CardinalityEvent::new(
        CardinalityOperation::Split,
        [abstract_entity],
        entities.clone(),
    )?;
    let assignments = entities
        .iter()
        .zip(&blueprint.notes)
        .map(|(entity, note)| {
            Ok(neume_realize::EntityAssignment::new(
                *entity,
                AssignmentRole::new("keyboard_voice")?,
                payload([integer_field("midi_note", i64::from(*note))?])?,
            ))
        })
        .collect::<Result<Vec<_>, RealizationError>>()?;
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new(GENERATOR)?,
        concrete,
        correspondence,
        assignments,
        Vec::new(),
        vec![cardinality],
        payload([
            text_field(
                "chord",
                ChordSymbol::from(plan.progression[position].clone()).emit(),
            )?,
            integer_sequence_field("notes", &blueprint.notes)?,
            symbol_field("texture", texture_symbol(blueprint.texture))?,
            count_field("inversion", usize::from(blueprint.inversion.get()))?,
        ])?,
    )
}

fn build_transition(
    previous: &GeneratedCandidate,
    candidate: &GeneratedCandidate,
) -> Result<CandidateTransition, RealizationError> {
    let left = previous
        .concrete()
        .entities()
        .map(Entity::id)
        .collect::<Vec<_>>();
    let right = candidate
        .concrete()
        .entities()
        .map(Entity::id)
        .collect::<Vec<_>>();
    let correspondence = CorrespondenceRecord::new(
        previous.concrete(),
        candidate.concrete(),
        left.iter()
            .zip(&right)
            .map(|(source, target)| {
                CorrespondenceBranch::new(*source, *target, ExtensionPayload::new())
            })
            .collect::<Vec<_>>(),
        provenance("candidate.transition")?,
    )?;
    CandidateTransition::new(
        previous.concrete(),
        candidate.concrete(),
        correspondence,
        Vec::new(),
    )
}

fn provenance(operation: &str) -> Result<StructuralProvenance, RealizationError> {
    StructuralProvenance::new(
        PackageRef::new("org.neume.tonal.western", "1.0.0")?,
        StructuralOperation::new(operation)?,
        [ProvenanceSource::whole(SourceReference::new(
            "neume.tonal.keyboard_voicing",
        )?)],
        ExtensionPayload::new(),
    )
}

fn candidate_notes(candidate: &GeneratedCandidate) -> Result<Vec<u8>, RealizationError> {
    sequence(candidate.description(), "notes")?
        .iter()
        .map(|value| match value {
            ExtensionValue::Integer(note) => u8::try_from(*note).map_err(|_| {
                RealizationError::InvalidDiagnosticPayload("MIDI note is outside u8".to_owned())
            }),
            _ => Err(RealizationError::InvalidDiagnosticPayload(
                "candidate notes must be integers".to_owned(),
            )),
        })
        .collect()
}

/// Recover the selected ascending MIDI-note stack from an inspectable global
/// realization candidate.
pub fn keyboard_candidate_notes(
    candidate: &GeneratedCandidate,
) -> Result<Vec<u8>, RealizationError> {
    candidate_notes(candidate)
}

fn entity_note(entity: &Entity) -> Result<u8, RealizationError> {
    u8::try_from(integer(entity.payload(), "midi_note")?)
        .map_err(|_| RealizationError::InvalidDiagnosticPayload("MIDI note outside u8".to_owned()))
}

fn exact_cost(value: u64) -> Result<ExactCost, RealizationError> {
    Ok(ExactCost::new(ExactQuantity::new(value, 1)?))
}

fn order_voices(values: &mut [(EntityId, u8)], motion: ArpeggioMotion) {
    match motion {
        ArpeggioMotion::Block | ArpeggioMotion::Ascending => {}
        ArpeggioMotion::Descending => values.reverse(),
        ArpeggioMotion::OutsideIn => {
            let mut reordered = Vec::with_capacity(values.len());
            let mut low = 0;
            let mut high = values.len();
            while low < high {
                high -= 1;
                reordered.push(values[low]);
                low += 1;
                if low <= high && low < values.len() && low != high + 1 {
                    reordered.push(values[high]);
                }
            }
            values.clone_from_slice(&reordered[..values.len()]);
        }
    }
}

fn payload(
    fields: impl IntoIterator<Item = ExtensionField>,
) -> Result<ExtensionPayload, RealizationError> {
    ExtensionPayload::from_fields(fields)
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))
}

fn integer_field(name: &str, value: i64) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Integer(value),
    ))
}

fn count_field(name: &str, value: usize) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Count(
            u64::try_from(value).map_err(|_| RealizationError::ExactArithmeticOverflow)?,
        ),
    ))
}

fn bool_field(name: &str, value: bool) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Boolean(value),
    ))
}

fn symbol_field(name: &str, value: &str) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Symbol(ExtensionKey::new(value)?),
    ))
}

fn text_field(name: &str, value: String) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Text(ExtensionText::new(value)?),
    ))
}

fn integer_sequence_field(name: &str, values: &[u8]) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Sequence(
            values
                .iter()
                .map(|value| ExtensionValue::Integer(i64::from(*value)))
                .collect(),
        ),
    ))
}

fn field<'a>(
    payload: &'a ExtensionPayload,
    name: &str,
) -> Result<&'a ExtensionValue, RealizationError> {
    payload
        .get(&ExtensionKey::new(name)?)
        .ok_or_else(|| RealizationError::InvalidDiagnosticPayload(format!("missing `{name}`")))
}

fn integer(payload: &ExtensionPayload, name: &str) -> Result<i64, RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Integer(value) => Ok(*value),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be an integer"
        ))),
    }
}

fn boolean(payload: &ExtensionPayload, name: &str) -> Result<bool, RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Boolean(value) => Ok(*value),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be a boolean"
        ))),
    }
}

fn symbol<'a>(payload: &'a ExtensionPayload, name: &str) -> Result<&'a str, RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Symbol(value) => Ok(value.as_str()),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be a symbol"
        ))),
    }
}

fn sequence<'a>(
    payload: &'a ExtensionPayload,
    name: &str,
) -> Result<&'a [ExtensionValue], RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Sequence(values) => Ok(values),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be a sequence"
        ))),
    }
}

fn degree(value: u8) -> DegreeNumber {
    DegreeNumber::new(value).expect("built-in degree is valid")
}

const fn texture_symbol(value: VoicingTexture) -> &'static str {
    match value {
        VoicingTexture::Close => "close",
        VoicingTexture::Open => "open",
        VoicingTexture::Drop2 => "drop_2",
        VoicingTexture::Drop3 => "drop_3",
        VoicingTexture::Shell => "shell",
        VoicingTexture::Spread => "spread",
    }
}

const fn arpeggio_symbol(value: ArpeggioMotion) -> &'static str {
    match value {
        ArpeggioMotion::Block => "block",
        ArpeggioMotion::Ascending => "ascending",
        ArpeggioMotion::Descending => "descending",
        ArpeggioMotion::OutsideIn => "outside_in",
    }
}

const fn phrase_symbol(value: PhraseMotion) -> &'static str {
    match value {
        PhraseMotion::Sustain => "sustain",
        PhraseMotion::Strum { .. } => "strum",
        PhraseMotion::Arpeggiate { .. } => "arpeggiate",
    }
}
