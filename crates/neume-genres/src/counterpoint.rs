//! SATB and species-counterpoint realization over the generic search kernel.
//!
//! This module owns only tradition-specific voice domains and adapters. It
//! enumerates finite four-part candidates, projects their structural voice
//! histories into the existing counterpoint checker, and lets
//! [`neume_realize::RealizationEngine`] perform hard rejection and exact
//! whole-progression selection.

use std::collections::{BTreeMap, BTreeSet};

use neume_constraint::VoiceId;
use neume_core::{MidiEvent, Pattern};
use neume_realize::{
    AssignmentRole, CandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CandidateTransition, CardinalityEvent, CardinalityOperation, ConstraintPatternProjection,
    CorrespondenceBranch, CorrespondenceRecord, ExactCost, ExactQuantity, GeneratedCandidate,
    GeneratedLayer, HardConstraint, HardConstraintKind, HardConstraintRegistry,
    MaterializationDraft, MaterializationError, Materializer, MaterializerName, OutputProvenance,
    OutputReference, ProjectedConstraintPatterns, RealizationAnchor, RealizationError,
    RealizationPolicy, RealizationRequest, RealizationResult, RuleSetConstraintAdapter,
    SoftPolicyEvaluator, SoftPolicyKind, SoftPolicyRegistry, SoftPolicyTerm, StructuralOperation,
    StructuralProvenance,
};
use neume_structure::{
    Entity, EntityId, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload,
    ExtensionValue, MusicalContext, MusicalDiagram, PackageRef, ProvenanceSource, Relation,
    RelationEndpoint, RelationKey, RelationKind, SourceReference,
};

use crate::rule_sets::satb_rule_set;

const FUX_RULES: &str = "neume.genres.counterpoint.constraint.fux_species";
const CHORALE_RULES: &str = "neume.genres.counterpoint.constraint.chorale_voice_leading";
const MOTION: &str = "neume.genres.counterpoint.policy.global_motion";
const GENERATOR: &str = "neume.genres.counterpoint.generator";
const MATERIALIZER: &str = "neume.genres.counterpoint.materializer.midi";
const PACKAGE: &str = "org.neume.traditions.counterpoint";

/// Stable low-to-high identity of one four-part voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SatbVoice {
    /// Bass.
    Bass,
    /// Tenor.
    Tenor,
    /// Alto.
    Alto,
    /// Soprano.
    Soprano,
}

impl SatbVoice {
    /// All four identities in low-to-high score order.
    pub const ALL: [Self; 4] = [Self::Bass, Self::Tenor, Self::Alto, Self::Soprano];

    /// Stable checker and correspondence name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bass => "bass",
            Self::Tenor => "tenor",
            Self::Alto => "alto",
            Self::Soprano => "soprano",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Bass => 0,
            Self::Tenor => 1,
            Self::Alto => 2,
            Self::Soprano => 3,
        }
    }

    const fn channel(self) -> u8 {
        self.index() as u8
    }
}

/// Inclusive concrete MIDI domain for one structural voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceRange {
    /// Lowest permitted pitch.
    pub low: u8,
    /// Highest permitted pitch.
    pub high: u8,
}

impl VoiceRange {
    /// Construct a nonempty inclusive domain.
    pub fn new(low: u8, high: u8) -> Result<Self, CounterpointError> {
        if low > high {
            Err(CounterpointError::InvalidRange { low, high })
        } else {
            Ok(Self { low, high })
        }
    }

    /// Test membership.
    #[must_use]
    pub const fn contains(self, pitch: u8) -> bool {
        pitch >= self.low && pitch <= self.high
    }
}

/// Four explicit voice domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SatbRanges {
    /// Bass domain.
    pub bass: VoiceRange,
    /// Tenor domain.
    pub tenor: VoiceRange,
    /// Alto domain.
    pub alto: VoiceRange,
    /// Soprano domain.
    pub soprano: VoiceRange,
}

impl SatbRanges {
    /// Conventional broad choral ranges expressed as an explicit 12-EDO/MIDI
    /// adapter.
    #[must_use]
    pub const fn choral() -> Self {
        Self {
            bass: VoiceRange { low: 40, high: 60 },
            tenor: VoiceRange { low: 48, high: 67 },
            alto: VoiceRange { low: 55, high: 74 },
            soprano: VoiceRange { low: 60, high: 81 },
        }
    }

    /// Return one voice's range.
    #[must_use]
    pub const fn get(self, voice: SatbVoice) -> VoiceRange {
        match voice {
            SatbVoice::Bass => self.bass,
            SatbVoice::Tenor => self.tenor,
            SatbVoice::Alto => self.alto,
            SatbVoice::Soprano => self.soprano,
        }
    }

    fn checker_ranges(self) -> Vec<(VoiceId, u8, u8)> {
        SatbVoice::ALL
            .into_iter()
            .map(|voice| {
                let range = self.get(voice);
                (VoiceId::from(voice.as_str()), range.low, range.high)
            })
            .collect()
    }
}

impl Default for SatbRanges {
    fn default() -> Self {
        Self::choral()
    }
}

/// Existing contrapuntal rule family selected for realization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterpointTradition {
    /// Fux/species rules, including preparation and contrary-step resolution.
    FuxSpecies,
    /// Chorale voice-leading rules, including global L2 displacement.
    ChoraleVoiceLeading,
}

impl CounterpointTradition {
    const fn rule_set_name(self) -> &'static str {
        match self {
            Self::FuxSpecies => "fux_species",
            Self::ChoraleVoiceLeading => "chorale_voice_leading",
        }
    }

    const fn hard_kind(self) -> &'static str {
        match self {
            Self::FuxSpecies => FUX_RULES,
            Self::ChoraleVoiceLeading => CHORALE_RULES,
        }
    }
}

/// Harmonic information at one contrapuntal frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CounterpointHarmony {
    /// Every voice must draw from these prescribed pitch classes.
    Prescribed(BTreeSet<u8>),
    /// The realized sonority remains unlabelled until inferred from the
    /// selected voices.
    Inferable,
}

impl CounterpointHarmony {
    /// Construct a nonempty normalized pitch-class prescription.
    pub fn prescribed(
        pitch_classes: impl IntoIterator<Item = u8>,
    ) -> Result<Self, CounterpointError> {
        let pitch_classes = pitch_classes.into_iter().collect::<BTreeSet<_>>();
        if pitch_classes.is_empty() {
            return Err(CounterpointError::EmptyHarmony);
        }
        if let Some(pitch_class) = pitch_classes.iter().find(|value| **value >= 12) {
            return Err(CounterpointError::InvalidPitchClass(*pitch_class));
        }
        Ok(Self::Prescribed(pitch_classes))
    }

    /// Construct an unlabelled frame whose harmony is inferred from its
    /// selected voices.
    #[must_use]
    pub const fn inferable() -> Self {
        Self::Inferable
    }
}

/// One authored pitch fixed to a structural voice and progression position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ManualVoiceAnchor {
    /// Zero-based progression position.
    pub position: usize,
    /// Structural voice identity.
    pub voice: SatbVoice,
    /// Required MIDI pitch.
    pub pitch: u8,
}

impl ManualVoiceAnchor {
    /// Construct one manual note.
    #[must_use]
    pub const fn new(position: usize, voice: SatbVoice, pitch: u8) -> Self {
        Self {
            position,
            voice,
            pitch,
        }
    }

    /// Adapt this package note to the generic abstract-to-concrete identity
    /// anchor expected by [`RealizationRequest`].
    pub fn realization_anchor(
        self,
        context: &MusicalContext,
        abstract_entity: EntityId,
    ) -> Result<RealizationAnchor, CounterpointError> {
        Ok(RealizationAnchor::new(
            abstract_entity,
            voice_entity(context, self.voice, self.pitch)?.id(),
        ))
    }
}

/// Package-owned realization settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterpointSpec {
    /// Rule family.
    pub tradition: CounterpointTradition,
    /// Voice domains.
    pub ranges: SatbRanges,
    /// Pitch classes considered when a frame is inferable.
    pub inference_palette: BTreeSet<u8>,
    /// Authored voice notes.
    pub anchors: Vec<ManualVoiceAnchor>,
    /// Exact soft weight for total voice displacement.
    pub global_motion_weight: u64,
}

impl CounterpointSpec {
    /// A chorale request with the diatonic C-major collection as the default
    /// inference palette.
    #[must_use]
    pub fn chorale(ranges: SatbRanges) -> Self {
        Self {
            tradition: CounterpointTradition::ChoraleVoiceLeading,
            ranges,
            inference_palette: BTreeSet::from([0, 2, 4, 5, 7, 9, 11]),
            anchors: Vec::new(),
            global_motion_weight: 1,
        }
    }

    /// A species-counterpoint request.
    #[must_use]
    pub fn fux(ranges: SatbRanges) -> Self {
        Self {
            tradition: CounterpointTradition::FuxSpecies,
            ..Self::chorale(ranges)
        }
    }

    /// Replace the finite pitch-class palette used only for inferable frames.
    pub fn with_inference_palette(
        mut self,
        pitch_classes: impl IntoIterator<Item = u8>,
    ) -> Result<Self, CounterpointError> {
        let palette = pitch_classes.into_iter().collect::<BTreeSet<_>>();
        validate_palette(&palette)?;
        self.inference_palette = palette;
        Ok(self)
    }

    /// Add an authored structural-voice pitch.
    #[must_use]
    pub fn with_anchor(mut self, anchor: ManualVoiceAnchor) -> Self {
        self.anchors.push(anchor);
        self
    }
}

/// One finite, inspectable four-part candidate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CounterpointCandidate {
    /// Pitches in bass, tenor, alto, soprano order.
    pub notes: [u8; 4],
    /// Pitch classes actually present, whether prescribed or inferred.
    pub inferred_harmony: BTreeSet<u8>,
}

/// Complete finite counterpoint progression plan.
#[derive(Clone, Debug)]
pub struct CounterpointPlan {
    frames: Vec<CounterpointHarmony>,
    spec: CounterpointSpec,
    maximum_candidates: usize,
}

impl CounterpointPlan {
    /// Construct a nonempty finite plan.
    pub fn new(
        frames: impl Into<Vec<CounterpointHarmony>>,
        mut spec: CounterpointSpec,
    ) -> Result<Self, CounterpointError> {
        let frames = frames.into();
        if frames.is_empty() {
            return Err(CounterpointError::EmptyProgression);
        }
        validate_palette(&spec.inference_palette)?;
        spec.anchors.sort();
        if spec
            .anchors
            .windows(2)
            .any(|pair| pair[0].position == pair[1].position && pair[0].voice == pair[1].voice)
        {
            return Err(CounterpointError::DuplicateAnchor);
        }
        for anchor in &spec.anchors {
            if anchor.position >= frames.len() {
                return Err(CounterpointError::MissingPosition(anchor.position));
            }
            if !spec.ranges.get(anchor.voice).contains(anchor.pitch) {
                return Err(CounterpointError::AnchorOutsideRange {
                    voice: anchor.voice,
                    pitch: anchor.pitch,
                });
            }
            if let CounterpointHarmony::Prescribed(pitch_classes) = &frames[anchor.position]
                && !pitch_classes.contains(&(anchor.pitch % 12))
            {
                return Err(CounterpointError::AnchorOutsideHarmony {
                    position: anchor.position,
                    voice: anchor.voice,
                    pitch: anchor.pitch,
                });
            }
        }
        Ok(Self {
            frames,
            spec,
            maximum_candidates: 4096,
        })
    }

    /// Replace the strict per-layer candidate bound.
    pub fn with_maximum_candidates(mut self, maximum: usize) -> Result<Self, CounterpointError> {
        if maximum == 0 {
            return Err(CounterpointError::ZeroCandidateBound);
        }
        self.maximum_candidates = maximum;
        Ok(self)
    }

    /// Harmonic frames in progression order.
    #[must_use]
    pub fn frames(&self) -> &[CounterpointHarmony] {
        &self.frames
    }

    /// Package-owned settings.
    #[must_use]
    pub const fn spec(&self) -> &CounterpointSpec {
        &self.spec
    }

    /// Strict finite candidate bound applied to every progression layer.
    #[must_use]
    pub const fn maximum_candidates(&self) -> usize {
        self.maximum_candidates
    }

    /// Enumerate one frame's voice combinations without selecting locally.
    pub fn candidates(
        &self,
        position: usize,
    ) -> Result<Vec<CounterpointCandidate>, CounterpointError> {
        let harmony = self
            .frames
            .get(position)
            .ok_or(CounterpointError::MissingPosition(position))?;
        let domains = SatbVoice::ALL.map(|voice| self.domain(position, voice, harmony));
        if domains.iter().any(Vec::is_empty) {
            return Err(CounterpointError::NoCandidates { position });
        }
        let mut candidates = BTreeSet::new();
        for bass in &domains[0] {
            for tenor in &domains[1] {
                for alto in &domains[2] {
                    for soprano in &domains[3] {
                        let notes = [*bass, *tenor, *alto, *soprano];
                        candidates.insert(CounterpointCandidate {
                            notes,
                            inferred_harmony: notes.into_iter().map(|note| note % 12).collect(),
                        });
                    }
                }
            }
        }
        let candidates = candidates
            .into_iter()
            .take(self.maximum_candidates)
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            Err(CounterpointError::NoCandidates { position })
        } else {
            Ok(candidates)
        }
    }

    /// Build the hard rule adapter and exact global-motion preference.
    pub fn realization_policy(&self) -> Result<RealizationPolicy, CounterpointError> {
        let hard = [HardConstraint::new(
            HardConstraintKind::new(self.spec.tradition.hard_kind())?,
            ExtensionPayload::new(),
        )];
        let soft = [SoftPolicyTerm::new(
            SoftPolicyKind::new(MOTION)?,
            ExactQuantity::new(self.spec.global_motion_weight, 1)?,
            ExtensionPayload::new(),
        )];
        Ok(RealizationPolicy::new(hard, soft)?
            .with_tie_break_order([SoftPolicyKind::new(MOTION)?])?)
    }

    /// Register this bounded generator, its projection through the existing
    /// rule checker, and its soft transition cost.
    pub fn register_with(
        &self,
        context: MusicalContext,
        generators: &mut CandidateGeneratorRegistry,
        hard: &mut HardConstraintRegistry,
        soft: &mut SoftPolicyRegistry,
    ) -> Result<(), CounterpointError> {
        generators.register(CounterpointGenerator::new(context, self.clone())?)?;
        let rules = satb_rule_set(
            self.spec.tradition.rule_set_name(),
            self.spec.ranges.checker_ranges(),
        )
        .ok_or(CounterpointError::MissingRuleSet(
            self.spec.tradition.rule_set_name(),
        ))?;
        hard.register(
            HardConstraintKind::new(self.spec.tradition.hard_kind())?,
            RuleSetConstraintAdapter::new(rules, CounterpointPatternProjection),
        )?;
        soft.register(SoftPolicyKind::new(MOTION)?, CounterpointMotionEvaluator)?;
        Ok(())
    }

    fn domain(&self, position: usize, voice: SatbVoice, harmony: &CounterpointHarmony) -> Vec<u8> {
        if let Some(anchor) = self
            .spec
            .anchors
            .iter()
            .find(|anchor| anchor.position == position && anchor.voice == voice)
        {
            return vec![anchor.pitch];
        }
        let pitch_classes = match harmony {
            CounterpointHarmony::Prescribed(pitch_classes) => pitch_classes,
            CounterpointHarmony::Inferable => &self.spec.inference_palette,
        };
        let range = self.spec.ranges.get(voice);
        (range.low..=range.high)
            .filter(|pitch| pitch_classes.contains(&(pitch % 12)))
            .collect()
    }
}

struct CounterpointGenerator {
    name: CandidateGeneratorName,
    context: MusicalContext,
    plan: CounterpointPlan,
}

impl CounterpointGenerator {
    fn new(context: MusicalContext, plan: CounterpointPlan) -> Result<Self, CounterpointError> {
        Ok(Self {
            name: CandidateGeneratorName::new(GENERATOR)?,
            context,
            plan,
        })
    }
}

impl CandidateGenerator for CounterpointGenerator {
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
                "counterpoint realization expects one abstract harmony entity per frame".to_owned(),
            ));
        }
        let blueprints = self
            .plan
            .candidates(position)
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
        let mut candidates = Vec::new();
        let mut parents = Vec::new();
        if position == 0 {
            for blueprint in blueprints {
                let history = vec![blueprint.notes];
                candidates.push(build_candidate(
                    request,
                    &self.context,
                    abstract_entities[0],
                    position,
                    &blueprint,
                    &history,
                    self.plan.spec.tradition,
                )?);
                if candidates.len() == self.plan.maximum_candidates {
                    break;
                }
            }
        } else {
            'outer: for blueprint in &blueprints {
                for previous in preceding {
                    let mut history = candidate_history(previous)?;
                    history.push(blueprint.notes);
                    candidates.push(build_candidate(
                        request,
                        &self.context,
                        abstract_entities[0],
                        position,
                        blueprint,
                        &history,
                        self.plan.spec.tradition,
                    )?);
                    parents.push(previous.concrete().id());
                    if candidates.len() == self.plan.maximum_candidates {
                        break 'outer;
                    }
                }
            }
        }
        let mut transitions = Vec::new();
        for (candidate, parent_id) in candidates.iter().zip(&parents) {
            let previous = preceding
                .iter()
                .find(|candidate| candidate.concrete().id() == *parent_id)
                .ok_or_else(|| {
                    RealizationError::InvalidDiagnosticPayload(
                        "counterpoint candidate lost its history parent".to_owned(),
                    )
                })?;
            transitions.push(build_transition(previous, candidate)?);
        }
        GeneratedLayer::new(candidates, transitions)
    }
}

struct CounterpointPatternProjection;

impl ConstraintPatternProjection for CounterpointPatternProjection {
    fn project(
        &self,
        _request: &RealizationRequest,
        candidate: &GeneratedCandidate,
    ) -> Result<ProjectedConstraintPatterns, RealizationError> {
        let history = candidate_history(candidate)?;
        let mut voices = BTreeMap::new();
        let mut voice_entities = BTreeMap::new();
        for voice in SatbVoice::ALL {
            let events = history
                .iter()
                .enumerate()
                .map(|(position, notes)| {
                    let tick = i64::try_from(position)
                        .map_err(|_| RealizationError::ExactArithmeticOverflow)?
                        .saturating_mul(480);
                    MidiEvent::new(tick, 480, notes[voice.index()], 96, voice.channel()).map_err(
                        |error| RealizationError::InvalidDiagnosticPayload(error.to_string()),
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            voices.insert(
                voice.as_str().to_owned(),
                Pattern::from_events(events, format!("counterpoint-{}", voice.as_str())),
            );
            voice_entities.insert(
                VoiceId::from(voice.as_str()),
                candidate_voice_entity(candidate, voice)?.id(),
            );
        }
        Ok(ProjectedConstraintPatterns {
            voices,
            voice_entities,
        })
    }
}

struct CounterpointMotionEvaluator;

impl SoftPolicyEvaluator for CounterpointMotionEvaluator {
    fn local_cost(
        &self,
        _request: &RealizationRequest,
        _term: &SoftPolicyTerm,
        _candidate: &GeneratedCandidate,
    ) -> Result<ExactCost, RealizationError> {
        Ok(ExactCost::zero())
    }

    fn transition_cost(
        &self,
        _request: &RealizationRequest,
        term: &SoftPolicyTerm,
        preceding: &GeneratedCandidate,
        candidate: &GeneratedCandidate,
        _transition: &CandidateTransition,
    ) -> Result<ExactCost, RealizationError> {
        let cost = if term.kind().as_str() == MOTION {
            candidate_notes(preceding)?
                .into_iter()
                .zip(candidate_notes(candidate)?)
                .map(|(left, right)| u64::from(left.abs_diff(right)))
                .sum()
        } else {
            0
        };
        Ok(ExactCost::new(ExactQuantity::new(cost, 1)?))
    }
}

/// MIDI materializer retaining one channel and provenance row per structural
/// voice.
pub struct CounterpointMaterializer {
    name: MaterializerName,
    duration_ticks: i64,
    velocity: u8,
}

impl CounterpointMaterializer {
    /// Construct a four-channel materializer.
    pub fn new(duration_ticks: i64, velocity: u8) -> Result<Self, CounterpointError> {
        if duration_ticks <= 0 || velocity == 0 || velocity > 127 {
            return Err(CounterpointError::InvalidMaterialization);
        }
        Ok(Self {
            name: MaterializerName::new(MATERIALIZER)?,
            duration_ticks,
            velocity,
        })
    }
}

impl Materializer<MidiEvent> for CounterpointMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.name
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<MidiEvent>, MaterializationError> {
        let mut events = Vec::with_capacity(4);
        let mut provenance = Vec::with_capacity(4);
        for voice in SatbVoice::ALL {
            let entity = result
                .concrete()
                .entities()
                .find(|entity| entity_voice(entity) == Ok(voice))
                .expect("counterpoint results contain every SATB voice");
            let pitch = entity_pitch(entity).expect("counterpoint voice pitch is valid");
            let event = MidiEvent::new(
                0,
                self.duration_ticks,
                pitch,
                self.velocity,
                voice.channel(),
            )
            .expect("materializer fields were validated");
            let fingerprint = payload([
                integer_field("start", 0).expect("built-in field is valid"),
                integer_field("duration", self.duration_ticks).expect("built-in field is valid"),
                integer_field("pitch", i64::from(pitch)).expect("built-in field is valid"),
                integer_field("velocity", i64::from(self.velocity))
                    .expect("built-in field is valid"),
                integer_field("channel", i64::from(voice.channel()))
                    .expect("built-in field is valid"),
            ])
            .expect("built-in payload is valid");
            let decisions =
                payload([symbol_field("voice", voice.as_str()).expect("built-in field is valid")])
                    .expect("built-in payload is valid");
            provenance.push(OutputProvenance::from_result(
                result,
                OutputReference::Event(events.len()),
                entity.id(),
                fingerprint,
                decisions,
            )?);
            events.push(event);
        }
        Ok(MaterializationDraft {
            pattern: Pattern::from_events(events, "counterpoint-satb"),
            controls: Vec::new(),
            provenance,
        })
    }
}

/// Counterpoint plan or adapter failure.
#[derive(Debug, thiserror::Error)]
pub enum CounterpointError {
    /// Invalid range endpoints.
    #[error("invalid voice range {low}..={high}")]
    InvalidRange {
        /// Low endpoint.
        low: u8,
        /// High endpoint.
        high: u8,
    },
    /// Pitch class is outside 0..12.
    #[error("pitch class {0} is outside 0..12")]
    InvalidPitchClass(u8),
    /// Pitch-class collection is empty.
    #[error("counterpoint pitch-class collection must not be empty")]
    EmptyHarmony,
    /// Progression is empty.
    #[error("counterpoint progression must not be empty")]
    EmptyProgression,
    /// Candidate bound is zero.
    #[error("counterpoint candidate bound must be nonzero")]
    ZeroCandidateBound,
    /// Position is absent.
    #[error("counterpoint progression has no position {0}")]
    MissingPosition(usize),
    /// One voice has no candidates.
    #[error("counterpoint position {position} has no candidates")]
    NoCandidates {
        /// Missing frame.
        position: usize,
    },
    /// Two authored notes target the same voice and position.
    #[error("counterpoint has duplicate manual anchors")]
    DuplicateAnchor,
    /// Authored note violates its voice range.
    #[error("manual {voice:?} pitch {pitch} lies outside its range")]
    AnchorOutsideRange {
        /// Voice.
        voice: SatbVoice,
        /// Pitch.
        pitch: u8,
    },
    /// Authored note violates prescribed harmony.
    #[error("manual {voice:?} pitch {pitch} at position {position} is outside prescribed harmony")]
    AnchorOutsideHarmony {
        /// Position.
        position: usize,
        /// Voice.
        voice: SatbVoice,
        /// Pitch.
        pitch: u8,
    },
    /// Existing named rule set was absent.
    #[error("counterpoint rule set `{0}` is not registered")]
    MissingRuleSet(&'static str),
    /// MIDI materialization fields were invalid.
    #[error("invalid counterpoint MIDI materialization fields")]
    InvalidMaterialization,
    /// Generic realization carrier rejected the adapter.
    #[error(transparent)]
    Realization(#[from] RealizationError),
    /// Structural payload rejected the adapter.
    #[error("invalid counterpoint structural payload: {0}")]
    Structural(String),
}

fn validate_palette(palette: &BTreeSet<u8>) -> Result<(), CounterpointError> {
    if palette.is_empty() {
        return Err(CounterpointError::EmptyHarmony);
    }
    if let Some(pitch_class) = palette.iter().find(|value| **value >= 12) {
        return Err(CounterpointError::InvalidPitchClass(*pitch_class));
    }
    Ok(())
}

fn build_candidate(
    request: &RealizationRequest,
    context: &MusicalContext,
    abstract_entity: EntityId,
    position: usize,
    blueprint: &CounterpointCandidate,
    history: &[[u8; 4]],
    tradition: CounterpointTradition,
) -> Result<GeneratedCandidate, RealizationError> {
    let mut builder = MusicalDiagram::builder(context);
    let mut voice_entities = Vec::new();
    for voice in SatbVoice::ALL {
        let entity = voice_entity(context, voice, blueprint.notes[voice.index()])
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
        voice_entities.push((voice, entity.id()));
        builder
            .add_entity(entity)
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    }
    let relation = Relation::new(
        context,
        RelationKey::new(format!("counterpoint.history.{position}"))?,
        RelationKind::new("neume.genres.counterpoint.voice_history")?,
        voice_entities
            .iter()
            .map(|(voice, entity)| {
                Ok(RelationEndpoint::new(
                    ExtensionKey::new(voice.as_str())?,
                    *entity,
                ))
            })
            .collect::<Result<Vec<_>, RealizationError>>()?,
        payload([history_field("history", history)?])?,
    )
    .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    builder
        .add_relation(relation)
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    let concrete = builder
        .build()
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    let targets = voice_entities
        .iter()
        .map(|(_, entity)| *entity)
        .collect::<Vec<_>>();
    let correspondence = CorrespondenceRecord::new(
        request.abstract_material(),
        &concrete,
        targets
            .iter()
            .map(|target| {
                CorrespondenceBranch::new(abstract_entity, *target, ExtensionPayload::new())
            })
            .collect::<Vec<_>>(),
        provenance("candidate.correspondence")?,
    )?;
    let assignments = voice_entities
        .iter()
        .map(|(voice, entity)| {
            Ok(neume_realize::EntityAssignment::new(
                *entity,
                AssignmentRole::new(format!("satb.{}", voice.as_str()))?,
                payload([
                    symbol_field("voice", voice.as_str())?,
                    integer_field("midi_note", i64::from(blueprint.notes[voice.index()]))?,
                ])?,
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
        vec![CardinalityEvent::new(
            CardinalityOperation::Split,
            [abstract_entity],
            targets,
        )?],
        payload([
            integer_array_field("notes", blueprint.notes)?,
            history_field("history", history)?,
            integer_set_field("inferred_harmony", &blueprint.inferred_harmony)?,
            symbol_field("tradition", tradition.rule_set_name())?,
        ])?,
    )
}

fn build_transition(
    previous: &GeneratedCandidate,
    candidate: &GeneratedCandidate,
) -> Result<CandidateTransition, RealizationError> {
    let pairs = SatbVoice::ALL
        .into_iter()
        .map(|voice| {
            Ok((
                voice,
                candidate_voice_entity(previous, voice)?.id(),
                candidate_voice_entity(candidate, voice)?.id(),
            ))
        })
        .collect::<Result<Vec<_>, RealizationError>>()?;
    let correspondence = CorrespondenceRecord::new(
        previous.concrete(),
        candidate.concrete(),
        pairs
            .iter()
            .map(|(voice, source, target)| {
                Ok(CorrespondenceBranch::new(
                    *source,
                    *target,
                    payload([symbol_field("voice", voice.as_str())?])?,
                ))
            })
            .collect::<Result<Vec<_>, RealizationError>>()?,
        provenance("candidate.transition")?,
    )?;
    let events = pairs
        .iter()
        .map(|(_, source, target)| {
            CardinalityEvent::new(CardinalityOperation::Continuation, [*source], [*target])
        })
        .collect::<Result<Vec<_>, _>>()?;
    CandidateTransition::new(
        previous.concrete(),
        candidate.concrete(),
        correspondence,
        events,
    )
}

fn voice_entity(
    context: &MusicalContext,
    voice: SatbVoice,
    pitch: u8,
) -> Result<Entity, CounterpointError> {
    Ok(Entity::new(
        context,
        EntityKey::new(format!("counterpoint.voice.{}", voice.as_str()))
            .map_err(|error| CounterpointError::Structural(error.to_string()))?,
        EntityKind::new("neume.genres.counterpoint.structural_voice")
            .map_err(|error| CounterpointError::Structural(error.to_string()))?,
        ExtensionPayload::from_fields([
            ExtensionField::new(
                ExtensionKey::new("voice")
                    .map_err(|error| CounterpointError::Structural(error.to_string()))?,
                ExtensionValue::Symbol(
                    ExtensionKey::new(voice.as_str())
                        .map_err(|error| CounterpointError::Structural(error.to_string()))?,
                ),
            ),
            ExtensionField::new(
                ExtensionKey::new("midi_note")
                    .map_err(|error| CounterpointError::Structural(error.to_string()))?,
                ExtensionValue::Integer(i64::from(pitch)),
            ),
        ])
        .map_err(|error| CounterpointError::Structural(error.to_string()))?,
    ))
}

fn candidate_voice_entity(
    candidate: &GeneratedCandidate,
    voice: SatbVoice,
) -> Result<&Entity, RealizationError> {
    candidate
        .concrete()
        .entities()
        .find(|entity| entity_voice(entity) == Ok(voice))
        .ok_or_else(|| {
            RealizationError::InvalidDiagnosticPayload(format!(
                "candidate lacks structural voice `{}`",
                voice.as_str()
            ))
        })
}

fn entity_voice(entity: &Entity) -> Result<SatbVoice, RealizationError> {
    match symbol(entity.payload(), "voice")? {
        "bass" => Ok(SatbVoice::Bass),
        "tenor" => Ok(SatbVoice::Tenor),
        "alto" => Ok(SatbVoice::Alto),
        "soprano" => Ok(SatbVoice::Soprano),
        value => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "unknown structural voice `{value}`"
        ))),
    }
}

fn entity_pitch(entity: &Entity) -> Result<u8, RealizationError> {
    u8::try_from(integer(entity.payload(), "midi_note")?).map_err(|_| {
        RealizationError::InvalidDiagnosticPayload("voice MIDI note is outside u8".to_owned())
    })
}

fn provenance(operation: &str) -> Result<StructuralProvenance, RealizationError> {
    StructuralProvenance::new(
        PackageRef::new(PACKAGE, "1.0.0")?,
        StructuralOperation::new(operation)?,
        [ProvenanceSource::whole(SourceReference::new(
            "neume.genres.counterpoint",
        )?)],
        ExtensionPayload::new(),
    )
}

fn candidate_notes(candidate: &GeneratedCandidate) -> Result<[u8; 4], RealizationError> {
    let values = sequence(candidate.description(), "notes")?;
    if values.len() != 4 {
        return Err(RealizationError::InvalidDiagnosticPayload(
            "counterpoint candidate must contain four notes".to_owned(),
        ));
    }
    let mut notes = [0; 4];
    for (index, value) in values.iter().enumerate() {
        let ExtensionValue::Integer(note) = value else {
            return Err(RealizationError::InvalidDiagnosticPayload(
                "counterpoint notes must be integers".to_owned(),
            ));
        };
        notes[index] = u8::try_from(*note).map_err(|_| {
            RealizationError::InvalidDiagnosticPayload("counterpoint note is outside u8".to_owned())
        })?;
    }
    Ok(notes)
}

fn candidate_history(candidate: &GeneratedCandidate) -> Result<Vec<[u8; 4]>, RealizationError> {
    sequence(candidate.description(), "history")?
        .iter()
        .map(|frame| {
            let ExtensionValue::Sequence(notes) = frame else {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    "counterpoint history frames must be sequences".to_owned(),
                ));
            };
            if notes.len() != 4 {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    "counterpoint history frame must contain four notes".to_owned(),
                ));
            }
            let mut output = [0; 4];
            for (index, note) in notes.iter().enumerate() {
                let ExtensionValue::Integer(note) = note else {
                    return Err(RealizationError::InvalidDiagnosticPayload(
                        "counterpoint history notes must be integers".to_owned(),
                    ));
                };
                output[index] = u8::try_from(*note).map_err(|_| {
                    RealizationError::InvalidDiagnosticPayload(
                        "counterpoint history note is outside u8".to_owned(),
                    )
                })?;
            }
            Ok(output)
        })
        .collect()
}

/// Recover current notes in stable SATB order.
pub fn counterpoint_candidate_notes(
    candidate: &GeneratedCandidate,
) -> Result<[u8; 4], RealizationError> {
    candidate_notes(candidate)
}

/// Recover the complete structural voice history carried by a path candidate.
pub fn counterpoint_candidate_history(
    candidate: &GeneratedCandidate,
) -> Result<Vec<[u8; 4]>, RealizationError> {
    candidate_history(candidate)
}

/// Recover the pitch-class collection inferred from selected voices.
pub fn counterpoint_candidate_harmony(
    candidate: &GeneratedCandidate,
) -> Result<BTreeSet<u8>, RealizationError> {
    sequence(candidate.description(), "inferred_harmony")?
        .iter()
        .map(|value| {
            let ExtensionValue::Integer(value) = value else {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    "inferred harmony must contain integers".to_owned(),
                ));
            };
            u8::try_from(*value).map_err(|_| {
                RealizationError::InvalidDiagnosticPayload(
                    "inferred pitch class is outside u8".to_owned(),
                )
            })
        })
        .collect()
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

fn symbol_field(name: &str, value: &str) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Symbol(ExtensionKey::new(value)?),
    ))
}

fn integer_array_field(name: &str, values: [u8; 4]) -> Result<ExtensionField, RealizationError> {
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

fn integer_set_field(
    name: &str,
    values: &BTreeSet<u8>,
) -> Result<ExtensionField, RealizationError> {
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

fn history_field(name: &str, history: &[[u8; 4]]) -> Result<ExtensionField, RealizationError> {
    Ok(ExtensionField::new(
        ExtensionKey::new(name)?,
        ExtensionValue::Sequence(
            history
                .iter()
                .map(|notes| {
                    ExtensionValue::Sequence(
                        notes
                            .iter()
                            .map(|note| ExtensionValue::Integer(i64::from(*note)))
                            .collect(),
                    )
                })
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
