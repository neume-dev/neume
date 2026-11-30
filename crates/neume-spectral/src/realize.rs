//! Capability-sensitive realization and canonical materialization adapters.

use neume_core::{Event, MidiEvent, Pattern};
use neume_realize::{
    AssignmentRole, CandidateGenerator, CandidateGeneratorName, CandidateGeneratorRegistry,
    CandidateInstrumentDemand, CardinalityEvent, CardinalityOperation, ControlPoint, ControlSignal,
    CorrespondenceBranch, CorrespondenceRecord, GeneratedCandidate, GeneratedLayer,
    MaterializationDraft, MaterializationError, Materializer, MaterializerName, OutputProvenance,
    OutputReference, RealizationError, RealizationPolicy, RealizationRequest, RealizationResult,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    CapabilityName, Entity, EntityId, EntityKey, EntityKind, ExtensionField, ExtensionKey,
    ExtensionPayload, ExtensionValue, InstrumentCapabilities, InstrumentDemand, MusicalContext,
    MusicalDiagram, OutputCapability, PackageRef, ProvenanceSource, SourceReference, TuningControl,
    TuningRatio,
};
use serde::{Deserialize, Serialize};

use crate::{PartialSpectrum, RatioSonority, SpectralModelError};

const GENERATOR: &str = "neume.spectral.realization.generator";
const RATIO_MATERIALIZER: &str = "neume.spectral.materializer.ratio";
const MIDI_MATERIALIZER: &str = "neume.spectral.materializer.midi";
const PACKAGE: &str = "org.neume.ratio_spectral";

/// Instrument profile selected by exact-ratio candidates.
pub const EXACT_PROFILE_NAME: &str = "spectral.microtonal";
/// Instrument profile selected by fixed-MIDI approximation candidates.
pub const MIDI_PROFILE_NAME: &str = "spectral.midi";

/// Explicit approximation rule at a lossy target boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApproximationCriterion {
    /// Round cents to the nearest semitone in twelve-tone equal temperament,
    /// with half steps rounded away from zero.
    NearestTwelveEdoSemitone,
}

impl ApproximationCriterion {
    const fn as_str(self) -> &'static str {
        match self {
            Self::NearestTwelveEdoSemitone => "nearest_twelve_edo_semitone",
        }
    }
}

/// Exact source ratio plus its explicit limited-target approximation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApproximationReport {
    /// Exact source ratio.
    pub source: TuningRatio,
    /// Resulting MIDI note.
    pub midi_note: u8,
    /// Signed `(target - exact)` error in thousandths of a cent.
    pub signed_error_millicents: i64,
    /// Criterion used.
    pub criterion: ApproximationCriterion,
}

/// One exact sonority along a retuning trajectory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetuningPoint {
    /// Absolute tick.
    pub tick: i64,
    ratios: Vec<TuningRatio>,
}

impl RetuningPoint {
    /// Construct one point in stable entity order.
    pub fn new(tick: i64, ratios: impl Into<Vec<TuningRatio>>) -> Result<Self, SpectralModelError> {
        let ratios = ratios.into();
        if ratios.is_empty() {
            return Err(SpectralModelError::EmptySonority);
        }
        Ok(Self { tick, ratios })
    }

    /// Construct a point from a canonical sonority's current entity order.
    #[must_use]
    pub fn from_sonority(tick: i64, sonority: &RatioSonority) -> Self {
        Self {
            tick,
            ratios: sonority.ratios().to_vec(),
        }
    }

    /// Exact ratios in stable entity order.
    #[must_use]
    pub fn ratios(&self) -> &[TuningRatio] {
        &self.ratios
    }
}

/// Nonempty, cardinality-stable exact retuning path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetuningTrajectory {
    points: Vec<RetuningPoint>,
}

impl RetuningTrajectory {
    /// Validate monotone time and stable entity count.
    pub fn new(points: impl Into<Vec<RetuningPoint>>) -> Result<Self, SpectralModelError> {
        let points = points.into();
        if points.is_empty() {
            return Err(SpectralModelError::EmptyTrajectory);
        }
        if points.windows(2).any(|pair| pair[0].tick >= pair[1].tick) {
            return Err(SpectralModelError::NonMonotoneTrajectory);
        }
        let expected = points[0].ratios.len();
        if let Some(point) = points.iter().find(|point| point.ratios.len() != expected) {
            return Err(SpectralModelError::RetuningCardinality {
                expected,
                actual: point.ratios.len(),
            });
        }
        Ok(Self { points })
    }

    /// Exact control points.
    #[must_use]
    pub fn points(&self) -> &[RetuningPoint] {
        &self.points
    }
}

/// High-level finite exact/approximate realization plan.
#[derive(Clone, Debug)]
pub struct SpectralRealizationPlan {
    sonority: RatioSonority,
    amplitudes: Vec<TuningRatio>,
    reference_midi: u8,
    criterion: ApproximationCriterion,
    retuning: Option<RetuningTrajectory>,
}

impl SpectralRealizationPlan {
    /// Construct from an exact ratio sonority with unit amplitudes.
    #[must_use]
    pub fn new(sonority: RatioSonority, reference_midi: u8) -> Self {
        Self {
            amplitudes: vec![TuningRatio::new(1, 1).expect("unit ratio is valid"); sonority.len()],
            sonority,
            reference_midi,
            criterion: ApproximationCriterion::NearestTwelveEdoSemitone,
            retuning: None,
        }
    }

    /// Construct from a partial spectrum, retaining exact partial amplitudes.
    pub fn from_spectrum(
        spectrum: &PartialSpectrum,
        reference_midi: u8,
    ) -> Result<Self, SpectralModelError> {
        let sonority = spectrum.ratio_sonority()?;
        if sonority.len() != spectrum.partials().len() {
            let duplicate = spectrum
                .partials()
                .iter()
                .enumerate()
                .find_map(|(index, partial)| {
                    spectrum.partials()[..index]
                        .iter()
                        .find(|previous| previous.frequency_ratio() == partial.frequency_ratio())
                        .map(|_| partial.frequency_ratio())
                })
                .expect("cardinality only shrinks for a duplicate ratio");
            return Err(SpectralModelError::CoincidentPartialFrequency {
                numerator: duplicate.numerator(),
                denominator: duplicate.denominator(),
            });
        }
        let amplitudes = sonority
            .ratios()
            .iter()
            .map(|ratio| {
                spectrum
                    .partials()
                    .iter()
                    .find(|partial| partial.frequency_ratio() == *ratio)
                    .expect("ratio sonority came from this spectrum")
                    .amplitude_ratio()
            })
            .collect();
        Ok(Self {
            sonority,
            amplitudes,
            reference_midi,
            criterion: ApproximationCriterion::NearestTwelveEdoSemitone,
            retuning: None,
        })
    }

    /// Construct from exact ratio and amplitude carriers.
    ///
    /// This package-boundary constructor preserves exact rational values when
    /// a structural plan is decoded after elaboration.
    pub fn from_exact_parts(
        sonority: RatioSonority,
        amplitudes: impl Into<Vec<TuningRatio>>,
        reference_midi: u8,
    ) -> Result<Self, SpectralModelError> {
        let amplitudes = amplitudes.into();
        if amplitudes.len() != sonority.len() {
            return Err(SpectralModelError::SpectralCardinality {
                ratios: sonority.len(),
                amplitudes: amplitudes.len(),
            });
        }
        Ok(Self {
            sonority,
            amplitudes,
            reference_midi,
            criterion: ApproximationCriterion::NearestTwelveEdoSemitone,
            retuning: None,
        })
    }

    /// Add a continuous exact-ratio trajectory.
    pub fn with_retuning(
        mut self,
        trajectory: RetuningTrajectory,
    ) -> Result<Self, SpectralModelError> {
        if trajectory.points()[0].ratios() != self.sonority.ratios() {
            return Err(SpectralModelError::RetuningOriginMismatch);
        }
        self.retuning = Some(trajectory);
        Ok(self)
    }

    /// Exact source sonority.
    #[must_use]
    pub const fn sonority(&self) -> &RatioSonority {
        &self.sonority
    }

    /// Exact linear amplitudes in canonical sonority order.
    #[must_use]
    pub fn amplitudes(&self) -> &[TuningRatio] {
        &self.amplitudes
    }

    /// MIDI reference used only by the named approximation bridge.
    #[must_use]
    pub const fn reference_midi(&self) -> u8 {
        self.reference_midi
    }

    /// Explicit approximation criterion for limited targets.
    #[must_use]
    pub const fn approximation_criterion(&self) -> ApproximationCriterion {
        self.criterion
    }

    /// Optional exact retuning path.
    #[must_use]
    pub const fn retuning(&self) -> Option<&RetuningTrajectory> {
        self.retuning.as_ref()
    }

    /// Empty hard/soft policy: target reachability is decided by the generic
    /// instrument-capability boundary.
    pub fn realization_policy(&self) -> Result<RealizationPolicy, SpectralModelError> {
        RealizationPolicy::new([], [])
            .map_err(|error| SpectralModelError::Realization(error.to_string()))
    }

    /// Register the finite exact/approximate generator.
    pub fn register_with(
        &self,
        context: MusicalContext,
        generators: &mut CandidateGeneratorRegistry,
    ) -> Result<(), SpectralModelError> {
        generators
            .register(SpectralCandidateGenerator::new(context, self.clone())?)
            .map_err(|error| SpectralModelError::Realization(error.to_string()))
    }

    /// Compute every explicit MIDI approximation report.
    pub fn approximations(&self) -> Result<Vec<ApproximationReport>, SpectralModelError> {
        self.sonority
            .ratios()
            .iter()
            .map(|ratio| approximate(*ratio, self.reference_midi, self.criterion))
            .collect()
    }
}

/// Exact-ratio event accepted by the canonical generic pattern boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RatioEvent {
    start_tick: i64,
    duration_ticks: i64,
    frequency_ratio: TuningRatio,
    amplitude_ratio: TuningRatio,
    voice: u32,
}

impl RatioEvent {
    /// Construct one exact-ratio event.
    pub fn new(
        start_tick: i64,
        duration_ticks: i64,
        frequency_ratio: TuningRatio,
        amplitude_ratio: TuningRatio,
        voice: u32,
    ) -> Result<Self, SpectralModelError> {
        if start_tick < 0 || duration_ticks < 0 {
            return Err(SpectralModelError::InvalidEventTiming);
        }
        Ok(Self {
            start_tick,
            duration_ticks,
            frequency_ratio,
            amplitude_ratio,
            voice,
        })
    }

    /// Exact relative frequency.
    #[must_use]
    pub const fn frequency_ratio(self) -> TuningRatio {
        self.frequency_ratio
    }

    /// Exact relative amplitude.
    #[must_use]
    pub const fn amplitude_ratio(self) -> TuningRatio {
        self.amplitude_ratio
    }

    /// Stable entity index.
    #[must_use]
    pub const fn voice(self) -> u32 {
        self.voice
    }
}

impl Event for RatioEvent {
    fn start_tick(&self) -> i64 {
        self.start_tick
    }

    fn duration_ticks(&self) -> i64 {
        self.duration_ticks
    }

    fn shift(&self, ticks: i64) -> Self {
        Self {
            start_tick: self.start_tick.saturating_add(ticks).max(0),
            ..*self
        }
    }

    fn with_timing(&self, start_tick: i64, duration_ticks: i64) -> Self {
        Self {
            start_tick: start_tick.max(0),
            duration_ticks: duration_ticks.max(0),
            ..*self
        }
    }

    fn event_sort_name() -> &'static str {
        "RatioEvent"
    }
}

/// Bounded generator exposing exact and lossy target alternatives.
pub struct SpectralCandidateGenerator {
    name: CandidateGeneratorName,
    context: MusicalContext,
    plan: SpectralRealizationPlan,
}

impl SpectralCandidateGenerator {
    /// Bind a plan to its concrete structural context.
    pub fn new(
        context: MusicalContext,
        plan: SpectralRealizationPlan,
    ) -> Result<Self, SpectralModelError> {
        Ok(Self {
            name: CandidateGeneratorName::new(GENERATOR)
                .map_err(|error| SpectralModelError::Realization(error.to_string()))?,
            context,
            plan,
        })
    }
}

impl CandidateGenerator for SpectralCandidateGenerator {
    fn name(&self) -> &CandidateGeneratorName {
        &self.name
    }

    fn maximum_candidates(&self) -> usize {
        2
    }

    fn generate(
        &self,
        request: &RealizationRequest,
        _position: usize,
        _preceding: &[GeneratedCandidate],
    ) -> Result<GeneratedLayer, RealizationError> {
        let abstract_entities = request
            .abstract_material()
            .entities()
            .map(Entity::id)
            .collect::<Vec<_>>();
        if abstract_entities.len() != 1 {
            return Err(RealizationError::InvalidDiagnosticPayload(
                "spectral realization expects one abstract sonority entity".to_owned(),
            ));
        }
        let exact = build_candidate(
            request,
            &self.context,
            abstract_entities[0],
            &self.plan,
            Target::Exact,
        )?;
        let mut candidates = vec![exact];
        match self.plan.approximations() {
            Ok(_) => candidates.push(build_candidate(
                request,
                &self.context,
                abstract_entities[0],
                &self.plan,
                Target::Midi,
            )?),
            Err(SpectralModelError::ApproximationOutsideMidi { .. }) => {}
            Err(error) => {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    error.to_string(),
                ));
            }
        }
        GeneratedLayer::new(candidates, Vec::new())
    }
}

#[derive(Clone, Copy)]
enum Target {
    Exact,
    Midi,
}

impl Target {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact_ratio",
            Self::Midi => "midi_12edo_approximation",
        }
    }
}

/// Construct a microtonal profile suitable for exact ratios and optional
/// continuous per-entity retuning.
pub fn exact_instrument_profile(
    polyphony: u32,
    continuous: bool,
) -> Result<InstrumentCapabilities, SpectralModelError> {
    let tuning = if continuous {
        TuningControl::PerEntityContinuous
    } else {
        TuningControl::PerEntityStepwise
    };
    InstrumentCapabilities::new()
        .with_max_simultaneous_entities(polyphony)
        .and_then(|profile| profile.with_max_divisi_parts(polyphony))
        .map(|profile| {
            profile
                .with_tuning_control(tuning)
                .with_output(OutputCapability::PerEntityControls)
                .with_output(OutputCapability::ContinuousSignals)
        })
        .map_err(|error| SpectralModelError::Realization(error.to_string()))
}

/// Construct an explicitly fixed-tuning discrete MIDI profile.
pub fn midi_instrument_profile(
    polyphony: u32,
) -> Result<InstrumentCapabilities, SpectralModelError> {
    InstrumentCapabilities::new()
        .with_max_simultaneous_entities(polyphony)
        .and_then(|profile| profile.with_max_divisi_parts(polyphony))
        .map_err(|error| SpectralModelError::Realization(error.to_string()))
}

/// Exact-ratio materializer with optional per-entity continuous controls.
pub struct RatioMaterializer {
    name: MaterializerName,
    duration_ticks: i64,
    retuning: Option<RetuningTrajectory>,
}

impl RatioMaterializer {
    /// Construct from a realization plan.
    pub fn from_plan(
        duration_ticks: i64,
        plan: &SpectralRealizationPlan,
    ) -> Result<Self, SpectralModelError> {
        if duration_ticks < 0 {
            return Err(SpectralModelError::InvalidEventTiming);
        }
        Ok(Self {
            name: MaterializerName::new(RATIO_MATERIALIZER)
                .map_err(|error| SpectralModelError::Realization(error.to_string()))?,
            duration_ticks,
            retuning: plan.retuning.clone(),
        })
    }
}

impl Materializer<RatioEvent> for RatioMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.name
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<RatioEvent>, MaterializationError> {
        let entities = ordered_entities(result);
        let mut events = Vec::with_capacity(entities.len());
        let mut controls = Vec::new();
        let mut provenance = Vec::new();
        for (voice, entity) in entities.iter().enumerate() {
            let ratio = entity_ratio(entity);
            let amplitude = entity_amplitude(entity);
            let event = RatioEvent::new(
                0,
                self.duration_ticks,
                ratio,
                amplitude,
                u32::try_from(voice).expect("entity count fits u32"),
            )
            .expect("validated structural ratios produce a valid event");
            provenance.push(OutputProvenance::from_result(
                result,
                OutputReference::Event(events.len()),
                entity.id(),
                ratio_event_payload(event),
                payload([symbol_field("target", "exact_ratio")]),
            )?);
            events.push(event);
        }
        if let Some(trajectory) = &self.retuning {
            for (voice, entity) in entities.iter().enumerate() {
                let points = trajectory
                    .points()
                    .iter()
                    .map(|point| {
                        ControlPoint::new(point.tick, ratio_payload(point.ratios()[voice]))
                    })
                    .collect::<Vec<_>>();
                let signal = ControlSignal::new(
                    ExtensionKey::new(format!("spectral.retuning.voice_{voice}"))
                        .expect("built-in control key is valid"),
                    points,
                )?;
                let fingerprint = payload([
                    symbol_field("control", signal.control().as_str()),
                    ExtensionField::new(
                        ExtensionKey::new("points").expect("built-in key is valid"),
                        ExtensionValue::Sequence(
                            signal
                                .points()
                                .iter()
                                .map(|point| {
                                    let ratio = decode_ratio(point.value())
                                        .expect("trajectory ratios are valid");
                                    ExtensionValue::Record(payload([
                                        integer_field("tick", point.tick()),
                                        ratio_field("ratio", ratio),
                                    ]))
                                })
                                .collect(),
                        ),
                    ),
                ]);
                provenance.push(OutputProvenance::from_result(
                    result,
                    OutputReference::Control(controls.len()),
                    entity.id(),
                    fingerprint,
                    payload([symbol_field("tuning_control", "per_entity_continuous")]),
                )?);
                controls.push(signal);
            }
        }
        Ok(MaterializationDraft {
            pattern: Pattern::from_events(events, "spectral-exact-ratio"),
            controls,
            provenance,
        })
    }
}

/// Fixed-MIDI materializer consuming an explicitly approximated result.
pub struct MidiApproximationMaterializer {
    name: MaterializerName,
    duration_ticks: i64,
    velocity: u8,
}

impl MidiApproximationMaterializer {
    /// Construct a MIDI materializer.
    pub fn new(duration_ticks: i64, velocity: u8) -> Result<Self, SpectralModelError> {
        if duration_ticks < 0 || velocity == 0 || velocity > 127 {
            return Err(SpectralModelError::InvalidEventTiming);
        }
        Ok(Self {
            name: MaterializerName::new(MIDI_MATERIALIZER)
                .map_err(|error| SpectralModelError::Realization(error.to_string()))?,
            duration_ticks,
            velocity,
        })
    }
}

impl Materializer<MidiEvent> for MidiApproximationMaterializer {
    fn name(&self) -> &MaterializerName {
        &self.name
    }

    fn materialize(
        &self,
        result: &RealizationResult,
    ) -> Result<MaterializationDraft<MidiEvent>, MaterializationError> {
        let entities = ordered_entities(result);
        let mut events = Vec::with_capacity(entities.len());
        let mut provenance = Vec::with_capacity(entities.len());
        for (voice, entity) in entities.iter().enumerate() {
            let note = u8::try_from(integer(entity.payload(), "midi_note"))
                .expect("MIDI candidate stores validated notes");
            let event = MidiEvent::new(
                0,
                self.duration_ticks,
                note,
                self.velocity,
                u8::try_from(voice % 16).expect("modulo 16 fits u8"),
            )
            .expect("MIDI materializer fields are valid");
            provenance.push(OutputProvenance::from_result(
                result,
                OutputReference::Event(events.len()),
                entity.id(),
                payload([
                    integer_field("start", 0),
                    integer_field("duration", self.duration_ticks),
                    integer_field("pitch", i64::from(note)),
                    integer_field("velocity", i64::from(self.velocity)),
                    integer_field("channel", i64::from(event.channel())),
                ]),
                payload([
                    symbol_field("criterion", "nearest_twelve_edo_semitone"),
                    integer_field(
                        "signed_error_millicents",
                        integer(entity.payload(), "signed_error_millicents"),
                    ),
                ]),
            )?);
            events.push(event);
        }
        Ok(MaterializationDraft {
            pattern: Pattern::from_events(events, "spectral-midi-approximation"),
            controls: Vec::new(),
            provenance,
        })
    }
}

fn build_candidate(
    request: &RealizationRequest,
    context: &MusicalContext,
    abstract_entity: EntityId,
    plan: &SpectralRealizationPlan,
    target: Target,
) -> Result<GeneratedCandidate, RealizationError> {
    let approximations = if matches!(target, Target::Midi) {
        plan.approximations()
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?
    } else {
        Vec::new()
    };
    let mut builder = MusicalDiagram::builder(context);
    let mut entities = Vec::new();
    for (index, (ratio, amplitude)) in plan
        .sonority
        .ratios()
        .iter()
        .zip(&plan.amplitudes)
        .enumerate()
    {
        let mut fields = vec![
            count_field("voice", index),
            ratio_field("frequency_ratio", *ratio),
            ratio_field("amplitude_ratio", *amplitude),
            symbol_field("target", target.as_str()),
        ];
        if matches!(target, Target::Midi) {
            let approximation = approximations[index];
            fields.extend([
                integer_field("midi_note", i64::from(approximation.midi_note)),
                integer_field(
                    "signed_error_millicents",
                    approximation.signed_error_millicents,
                ),
                symbol_field("criterion", approximation.criterion.as_str()),
            ]);
        }
        let entity = Entity::new(
            context,
            EntityKey::new(format!("spectral.entity.{index}"))?,
            EntityKind::new("neume.spectral.ratio_entity")?,
            payload(fields),
        );
        entities.push(entity.id());
        builder
            .add_entity(entity)
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    }
    let concrete = builder
        .build()
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?;
    let correspondence = CorrespondenceRecord::new(
        request.abstract_material(),
        &concrete,
        entities
            .iter()
            .map(|entity| {
                CorrespondenceBranch::new(abstract_entity, *entity, ExtensionPayload::new())
            })
            .collect::<Vec<_>>(),
        provenance("candidate.correspondence")?,
    )?;
    let assignments = entities
        .iter()
        .enumerate()
        .map(|(index, entity)| {
            neume_realize::EntityAssignment::new(
                *entity,
                AssignmentRole::new("spectral_entity").expect("built-in assignment role is valid"),
                payload([count_field("voice", index)]),
            )
        })
        .collect::<Vec<_>>();
    let profile = match target {
        Target::Exact => EXACT_PROFILE_NAME,
        Target::Midi => MIDI_PROFILE_NAME,
    };
    let output = if matches!(target, Target::Exact) && plan.retuning.is_some() {
        OutputCapability::PerEntityControls
    } else {
        OutputCapability::DiscreteEvents
    };
    let tuning = match target {
        Target::Exact if plan.retuning.is_some() => TuningControl::PerEntityContinuous,
        Target::Exact => TuningControl::PerEntityStepwise,
        Target::Midi => TuningControl::Fixed,
    };
    let demand = CandidateInstrumentDemand::new(
        entities.clone(),
        CapabilityName::new(profile)
            .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))?,
        InstrumentDemand::new()
            .with_simultaneous_entities(
                u32::try_from(entities.len())
                    .map_err(|_| RealizationError::ExactArithmeticOverflow)?,
            )
            .with_divisi_parts(
                u32::try_from(entities.len())
                    .map_err(|_| RealizationError::ExactArithmeticOverflow)?,
            )
            .with_tuning_control(tuning)
            .with_output(output),
    )?;
    let mut description = vec![
        symbol_field("target", target.as_str()),
        ratio_sequence_field("ratios", plan.sonority.ratios()),
    ];
    if matches!(target, Target::Midi) {
        description.extend([
            approximation_sequence_field("approximations", &approximations),
            symbol_field("criterion", plan.criterion.as_str()),
        ]);
    }
    GeneratedCandidate::new(
        request,
        CandidateGeneratorName::new(GENERATOR)?,
        concrete,
        correspondence,
        assignments,
        vec![demand],
        vec![CardinalityEvent::new(
            if entities.len() == 1 {
                CardinalityOperation::Continuation
            } else {
                CardinalityOperation::Split
            },
            [abstract_entity],
            entities,
        )?],
        payload(description),
    )
}

fn approximate(
    ratio: TuningRatio,
    reference_midi: u8,
    criterion: ApproximationCriterion,
) -> Result<ApproximationReport, SpectralModelError> {
    let exact_semitones = 12.0 * (ratio.numerator() as f64 / ratio.denominator() as f64).log2();
    let rounded = exact_semitones.round();
    let midi = i64::from(reference_midi) + rounded as i64;
    if !(0..=127).contains(&midi) {
        return Err(SpectralModelError::ApproximationOutsideMidi {
            numerator: ratio.numerator(),
            denominator: ratio.denominator(),
            reference: reference_midi,
        });
    }
    let midi_note = u8::try_from(midi).expect("validated MIDI interval fits u8");
    let signed_error_millicents = ((rounded - exact_semitones) * 100_000.0).round() as i64;
    Ok(ApproximationReport {
        source: ratio,
        midi_note,
        signed_error_millicents,
        criterion,
    })
}

/// Recover the selected target adapter name.
pub fn spectral_candidate_target(candidate: &GeneratedCandidate) -> Result<&str, RealizationError> {
    match field(candidate.description(), "target")? {
        ExtensionValue::Symbol(value) => Ok(value.as_str()),
        _ => Err(RealizationError::InvalidDiagnosticPayload(
            "`target` must be a symbol".to_owned(),
        )),
    }
}

/// Recover the exact source ratios retained by either target candidate.
pub fn spectral_candidate_ratios(
    candidate: &GeneratedCandidate,
) -> Result<Vec<TuningRatio>, RealizationError> {
    sequence(candidate.description(), "ratios")?
        .iter()
        .map(|value| {
            let ExtensionValue::Record(record) = value else {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    "ratio sequence must contain records".to_owned(),
                ));
            };
            decode_ratio(record)
        })
        .collect()
}

/// Recover explicit approximation evidence from an approximated candidate.
pub fn spectral_candidate_approximations(
    candidate: &GeneratedCandidate,
) -> Result<Vec<ApproximationReport>, RealizationError> {
    sequence(candidate.description(), "approximations")?
        .iter()
        .map(|value| {
            let ExtensionValue::Record(record) = value else {
                return Err(RealizationError::InvalidDiagnosticPayload(
                    "approximation sequence must contain records".to_owned(),
                ));
            };
            let source = decode_ratio_record(record, "source")?;
            let midi_note = u8::try_from(try_integer(record, "midi_note")?).map_err(|_| {
                RealizationError::InvalidDiagnosticPayload("MIDI note is outside u8".to_owned())
            })?;
            let criterion = match symbol(record, "criterion")? {
                "nearest_twelve_edo_semitone" => ApproximationCriterion::NearestTwelveEdoSemitone,
                value => {
                    return Err(RealizationError::InvalidDiagnosticPayload(format!(
                        "unknown approximation criterion `{value}`"
                    )));
                }
            };
            Ok(ApproximationReport {
                source,
                midi_note,
                signed_error_millicents: try_integer(record, "signed_error_millicents")?,
                criterion,
            })
        })
        .collect()
}

fn ordered_entities(result: &RealizationResult) -> Vec<&Entity> {
    let mut entities = result.concrete().entities().collect::<Vec<_>>();
    entities.sort_by_key(|entity| integer(entity.payload(), "voice"));
    entities
}

fn entity_ratio(entity: &Entity) -> TuningRatio {
    decode_ratio_record(entity.payload(), "frequency_ratio")
        .expect("spectral entity carries a valid exact ratio")
}

fn entity_amplitude(entity: &Entity) -> TuningRatio {
    decode_ratio_record(entity.payload(), "amplitude_ratio")
        .expect("spectral entity carries a valid exact amplitude")
}

fn ratio_event_payload(event: RatioEvent) -> ExtensionPayload {
    payload([
        integer_field("start", event.start_tick()),
        integer_field("duration", event.duration_ticks()),
        ratio_field("frequency_ratio", event.frequency_ratio()),
        ratio_field("amplitude_ratio", event.amplitude_ratio()),
        count_field(
            "voice",
            usize::try_from(event.voice()).expect("u32 voice fits usize"),
        ),
    ])
}

fn ratio_payload(ratio: TuningRatio) -> ExtensionPayload {
    payload([
        count_value_field("numerator", ratio.numerator()),
        count_value_field("denominator", ratio.denominator()),
    ])
}

fn payload(fields: impl IntoIterator<Item = ExtensionField>) -> ExtensionPayload {
    ExtensionPayload::from_fields(fields).expect("built-in spectral payload is valid")
}

fn integer_field(name: &str, value: i64) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Integer(value),
    )
}

fn count_field(name: &str, value: usize) -> ExtensionField {
    count_value_field(name, u64::try_from(value).expect("count fits u64"))
}

fn count_value_field(name: &str, value: u64) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Count(value),
    )
}

fn symbol_field(name: &str, value: &str) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Symbol(ExtensionKey::new(value).expect("built-in symbol is valid")),
    )
}

fn ratio_field(name: &str, ratio: TuningRatio) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Record(ratio_payload(ratio)),
    )
}

fn ratio_sequence_field(name: &str, ratios: &[TuningRatio]) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Sequence(
            ratios
                .iter()
                .map(|ratio| ExtensionValue::Record(ratio_payload(*ratio)))
                .collect(),
        ),
    )
}

fn approximation_sequence_field(name: &str, reports: &[ApproximationReport]) -> ExtensionField {
    ExtensionField::new(
        ExtensionKey::new(name).expect("built-in key is valid"),
        ExtensionValue::Sequence(
            reports
                .iter()
                .map(|report| {
                    ExtensionValue::Record(payload([
                        ratio_field("source", report.source),
                        integer_field("midi_note", i64::from(report.midi_note)),
                        integer_field("signed_error_millicents", report.signed_error_millicents),
                        symbol_field("criterion", report.criterion.as_str()),
                    ]))
                })
                .collect(),
        ),
    )
}

fn field<'a>(
    payload: &'a ExtensionPayload,
    name: &str,
) -> Result<&'a ExtensionValue, RealizationError> {
    payload
        .get(&ExtensionKey::new(name)?)
        .ok_or_else(|| RealizationError::InvalidDiagnosticPayload(format!("missing `{name}`")))
}

fn integer(payload: &ExtensionPayload, name: &str) -> i64 {
    try_integer(payload, name).expect("validated spectral payload field is an integer")
}

fn try_integer(payload: &ExtensionPayload, name: &str) -> Result<i64, RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Integer(value) => Ok(*value),
        ExtensionValue::Count(value) => i64::try_from(*value).map_err(|_| {
            RealizationError::InvalidDiagnosticPayload(format!("`{name}` exceeds i64"))
        }),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be an integer"
        ))),
    }
}

fn try_u64(payload: &ExtensionPayload, name: &str) -> Result<u64, RealizationError> {
    match field(payload, name)? {
        ExtensionValue::Count(value) => Ok(*value),
        ExtensionValue::Integer(value) => u64::try_from(*value).map_err(|_| {
            RealizationError::InvalidDiagnosticPayload(format!("`{name}` is negative"))
        }),
        _ => Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be an unsigned integer"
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

fn decode_ratio(payload: &ExtensionPayload) -> Result<TuningRatio, RealizationError> {
    let numerator = try_u64(payload, "numerator")?;
    let denominator = try_u64(payload, "denominator")?;
    TuningRatio::new(numerator, denominator)
        .map_err(|error| RealizationError::InvalidDiagnosticPayload(error.to_string()))
}

fn decode_ratio_record(
    payload: &ExtensionPayload,
    name: &str,
) -> Result<TuningRatio, RealizationError> {
    let ExtensionValue::Record(record) = field(payload, name)? else {
        return Err(RealizationError::InvalidDiagnosticPayload(format!(
            "`{name}` must be a ratio record"
        )));
    };
    decode_ratio(record)
}

fn provenance(operation: &str) -> Result<StructuralProvenance, RealizationError> {
    StructuralProvenance::new(
        PackageRef::new(PACKAGE, "1.0.0")?,
        StructuralOperation::new(operation)?,
        [ProvenanceSource::whole(SourceReference::new(
            "neume.spectral.realization",
        )?)],
        ExtensionPayload::new(),
    )
}
