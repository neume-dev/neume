//! Production composition root for the bundled Neume application.
//!
//! `neume-dsl` deliberately has no knowledge of particular musical
//! traditions. This module is the host-level seam that selects the packages
//! shipped by the CLI, freezes their public registry, and injects their
//! realization boundaries into the generic scheduler.

use std::sync::OnceLock;

use neume_core::ticks::{Meter, PPQ};
use neume_core::{HarmonicContext, MidiEvent, Pattern, Ticks};
use neume_dsl::{
    DslType, ExpandedProgram, NamedMaterialization, NamedMaterializationSegment, Program, Schedule,
    ScheduleError, TracedSchedule, schedule_traced_with_realization, schedule_with_realization,
};
use neume_package::{PackageRegistry, PackageRegistryError, RegistryId, RegistrySnapshot};
use neume_pattern_transform::{PatternTransformContext, realize_cell};
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationDraft, MaterializationPlan,
    MaterializationRegistry, OutputProvenance, OutputReference, RealizationEngine,
    RealizationPolicy, RealizationRequest, RealizationRequestSpec, RealizationResult,
    SoftPolicyRegistry, StructuralOperation, StructuralProvenance,
};
use neume_stoch::SeedPath;
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef,
};
use neume_tonal::{
    ChordSymbol, KeyboardMaterializationSpec, KeyboardVoicingPlan, TONAL_FIGURATION_PLAN_SORT,
    TONAL_KEYBOARD_PLAN_SORT, TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION, TonalChord,
    TonalFigurationPlan, TonalPackageError, decode_keyboard_voicing_plan,
    decode_tonal_figuration_plan, register_keyboard_runtime, tonal_package_definition,
};
use neume_transform::{
    TransformClass, TransformName, TransformSignature, TransformSort, TransformSortName,
    TransformSortRef, TransformTerm,
};

const REGISTRY_ID: &str = "org.neume.application.cli";
const KEYBOARD_POSITION_TICKS: i64 = 1_920;
const KEYBOARD_VELOCITY: u8 = 76;
const KEYBOARD_CHANNEL: u8 = 0;

/// Failure to assemble the CLI's immutable bundled package registry.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompositionRootError {
    /// A built-in registry identity violated the stable-key contract.
    #[error("invalid bundled registry identity: {0}")]
    RegistryIdentity(String),
    /// A bundled tonal package could not be constructed.
    #[error("could not construct bundled tonal package: {0}")]
    TonalPackage(#[from] TonalPackageError),
    /// A bundled package could not be registered atomically.
    #[error("could not register bundled package: {0}")]
    PackageRegistry(#[from] PackageRegistryError),
}

/// Immutable package and realization assembly used by CLI applications.
///
/// Constructing this value performs all package certification and registry
/// validation on the control thread. Clones share the frozen registry state.
#[derive(Clone, Debug)]
pub struct ApplicationCompositionRoot {
    packages: RegistrySnapshot,
}

impl ApplicationCompositionRoot {
    /// Build and freeze the package registry distributed with the CLI.
    ///
    /// # Errors
    ///
    /// Returns [`CompositionRootError`] if a built-in package contract or
    /// registry identity is invalid.
    pub fn new() -> Result<Self, CompositionRootError> {
        let registry_id = RegistryId::new(REGISTRY_ID)
            .map_err(|error| CompositionRootError::RegistryIdentity(error.to_string()))?;
        let mut packages = PackageRegistry::new(registry_id);
        let packages = packages.register(tonal_package_definition()?)?;
        Ok(Self { packages })
    }

    /// Borrow the frozen public package registry.
    #[must_use]
    pub const fn packages(&self) -> &RegistrySnapshot {
        &self.packages
    }

    /// Elaborate against bundled packages, realize their typed structure, and
    /// produce the generic event schedule consumed by playback and export.
    ///
    /// # Errors
    ///
    /// Returns the ordinary typed scheduling diagnostics, including
    /// package-aware elaboration and realization failures.
    pub fn schedule(&self, program: &Program) -> Result<Schedule, ScheduleError> {
        schedule_with_realization(program, &self.packages, &TonalRealizationBoundary)
    }

    /// Schedule like [`Self::schedule`] while retaining the semantic render
    /// trace used by exporters and inspection tools.
    ///
    /// # Errors
    ///
    /// Returns the same typed diagnostics as [`Self::schedule`].
    pub fn schedule_traced(&self, program: &Program) -> Result<TracedSchedule, ScheduleError> {
        schedule_traced_with_realization(program, &self.packages, &TonalRealizationBoundary)
    }
}

/// Return the process-wide immutable bundled composition root.
///
/// Certification and package registration run at most once. A failed
/// construction is cached and returned deterministically to every caller.
pub fn standard() -> Result<&'static ApplicationCompositionRoot, CompositionRootError> {
    static ROOT: OnceLock<Result<ApplicationCompositionRoot, CompositionRootError>> =
        OnceLock::new();
    match ROOT.get_or_init(ApplicationCompositionRoot::new) {
        Ok(root) => Ok(root),
        Err(error) => Err(error.clone()),
    }
}

/// Schedule through the standard bundled composition root.
///
/// # Errors
///
/// Returns package assembly, elaboration, realization, or generic scheduling
/// failures as one [`ScheduleError`] boundary.
pub fn schedule(program: &Program) -> Result<Schedule, ScheduleError> {
    standard()
        .map_err(|error| composition_schedule_error(&error))?
        .schedule(program)
}

/// Traced scheduling through the standard bundled composition root.
///
/// # Errors
///
/// Returns package assembly, elaboration, realization, or generic scheduling
/// failures as one [`ScheduleError`] boundary.
pub fn schedule_traced(program: &Program) -> Result<TracedSchedule, ScheduleError> {
    standard()
        .map_err(|error| composition_schedule_error(&error))?
        .schedule_traced(program)
}

fn composition_schedule_error(error: &CompositionRootError) -> ScheduleError {
    ScheduleError::Internal {
        detail: format!("application composition root: {error}"),
    }
}

#[derive(Clone, Copy, Debug)]
struct TonalRealizationBoundary;

impl neume_dsl::StructuralRealizationBoundary for TonalRealizationBoundary {
    fn realize(&self, program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
        let package = format!("{TONAL_PACKAGE_ID}@{TONAL_PACKAGE_VERSION}");
        let mut materializations = Vec::new();
        for (binding, expression) in &program.definitions {
            let DslType::Domain {
                package: expression_package,
                sort,
            } = &expression.ty
            else {
                continue;
            };
            if expression_package != &package {
                continue;
            }
            let value = expression.value.as_ref().ok_or_else(|| {
                format!("typed tonal plan `{binding}` has no compile-time package value")
                    .into_boxed_str()
            })?;
            let materialization = match sort.as_str() {
                TONAL_KEYBOARD_PLAN_SORT => {
                    let plan = decode_keyboard_voicing_plan(value)
                        .map_err(|error| boundary_error(binding, error))?;
                    materialize_keyboard_plan(binding, &plan)?
                }
                TONAL_FIGURATION_PLAN_SORT => {
                    let plan = decode_tonal_figuration_plan(value)
                        .map_err(|error| boundary_error(binding, error))?;
                    materialize_figuration_plan(binding, &plan)?
                }
                _ => continue,
            };
            materializations.push(materialization);
        }
        Ok(materializations)
    }
}

fn materialize_keyboard_plan(
    binding: &str,
    plan: &KeyboardVoicingPlan,
) -> Result<NamedMaterialization, Box<str>> {
    let context = musical_context(binding).map_err(|error| boundary_error(binding, error))?;
    let policy = plan
        .realization_policy()
        .map_err(|error| boundary_error(binding, error))?;
    let requests = plan
        .progression()
        .iter()
        .enumerate()
        .map(|(position, chord)| {
            realization_request(binding, &context, chord, position, policy.clone())
                .map_err(|error| boundary_error(binding, error))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    let mut materializers = MaterializationRegistry::new();
    let materialization = KeyboardMaterializationSpec::new(
        KEYBOARD_POSITION_TICKS,
        KEYBOARD_VELOCITY,
        KEYBOARD_CHANNEL,
    )
    .map_err(|error| boundary_error(binding, error))?;
    let registration = register_keyboard_runtime(
        plan,
        context,
        materialization,
        &mut generators,
        &mut hard,
        &mut soft,
        &mut materializers,
    )
    .map_err(|error| boundary_error(binding, error))?;
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .map_err(|error| boundary_error(binding, error))?;

    let segments = requests
        .iter()
        .enumerate()
        .map(|(position, request)| {
            let result = search
                .finalize(position, request)
                .map_err(|error| boundary_error(binding, error))?;
            let plan = materializers
                .materialize(registration.materializer(), &result)
                .map_err(|error| boundary_error(binding, error))?;
            let position =
                i64::try_from(position).map_err(|error| boundary_error(binding, error))?;
            let offset = KEYBOARD_POSITION_TICKS
                .checked_mul(position)
                .ok_or_else(|| boundary_error(binding, "progression offset overflow"))?;
            NamedMaterializationSegment::new(offset, plan)
                .map_err(|error| boundary_error(binding, error))
        })
        .collect::<Result<Vec<_>, Box<str>>>()?;

    NamedMaterialization::sequence(binding, segments)
        .map_err(|error| boundary_error(binding, error))
}

fn materialize_figuration_plan(
    binding: &str,
    plan: &TonalFigurationPlan,
) -> Result<NamedMaterialization, Box<str>> {
    let harmony = plan.harmony();
    let context = musical_context(binding).map_err(|error| boundary_error(binding, error))?;
    let policy = harmony
        .realization_policy()
        .map_err(|error| boundary_error(binding, error))?;
    let requests = harmony
        .progression()
        .iter()
        .enumerate()
        .map(|(position, chord)| {
            realization_request(binding, &context, chord, position, policy.clone())
                .map_err(|error| boundary_error(binding, error))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut generators = CandidateGeneratorRegistry::new();
    let mut hard = HardConstraintRegistry::new();
    let mut soft = SoftPolicyRegistry::new();
    harmony
        .register_with(context, &mut generators, &mut hard, &mut soft)
        .map_err(|error| boundary_error(binding, error))?;
    let search = RealizationEngine::new(generators, hard, soft)
        .realize(&requests)
        .map_err(|error| boundary_error(binding, error))?;

    let progression = harmony.progression();
    let segments = requests
        .iter()
        .enumerate()
        .map(|(position, request)| {
            let result = search
                .finalize(position, request)
                .map_err(|error| boundary_error(binding, error))?;
            let next = progression.get(position + 1).unwrap_or(&progression[0]);
            let harmonic = TonalPositionHarmony {
                current: &progression[position],
                next,
            };
            let transform_context = PatternTransformContext {
                span: KEYBOARD_POSITION_TICKS,
                cycle: Meter::standard().to_cycle(),
                ppq: u32::try_from(PPQ).expect("the built-in PPQ fits u32"),
                channel: KEYBOARD_CHANNEL,
                voice_name: binding.to_owned(),
                seed_path: SeedPath::root(
                    stable_binding_seed(binding)
                        .wrapping_add(u64::try_from(position).unwrap_or(u64::MAX)),
                ),
                seed_occurrence: 0,
                seed_override: None,
            };
            let range = harmony.spec().range;
            let pattern = realize_cell(
                plan.cell(),
                &harmonic,
                (range.low, range.high),
                plan.velocities(),
                1,
                &transform_context,
            )
            .map_err(|error| boundary_error(binding, error))?;
            let materialization =
                figuration_materialization(binding, plan.cell_name(), position, &result, pattern)?;
            let position =
                i64::try_from(position).map_err(|error| boundary_error(binding, error))?;
            let offset = KEYBOARD_POSITION_TICKS
                .checked_mul(position)
                .ok_or_else(|| boundary_error(binding, "progression offset overflow"))?;
            NamedMaterializationSegment::new(offset, materialization)
                .map_err(|error| boundary_error(binding, error))
        })
        .collect::<Result<Vec<_>, Box<str>>>()?;

    NamedMaterialization::sequence(binding, segments)
        .map_err(|error| boundary_error(binding, error))
}

struct TonalPositionHarmony<'a> {
    current: &'a TonalChord,
    next: &'a TonalChord,
}

impl TonalPositionHarmony<'_> {
    fn chord_at(&self, tick: Ticks) -> &TonalChord {
        if tick >= KEYBOARD_POSITION_TICKS {
            self.next
        } else {
            self.current
        }
    }
}

impl HarmonicContext for TonalPositionHarmony<'_> {
    fn name(&self) -> &'static str {
        "tonal-figuration-position"
    }

    fn pitch_classes_at(&self, tick: Ticks) -> Vec<u8> {
        self.chord_at(tick)
            .realize()
            .pitch_classes()
            .into_iter()
            .collect()
    }

    fn root_at(&self, tick: Ticks) -> u8 {
        self.chord_at(tick).root().pitch_class().value() as u8
    }
}

fn figuration_materialization(
    binding: &str,
    cell_name: &str,
    position: usize,
    result: &RealizationResult,
    pattern: Pattern<MidiEvent>,
) -> Result<MaterializationPlan<MidiEvent>, Box<str>> {
    let concrete = result
        .concrete()
        .entities()
        .map(|entity| (entity.id(), entity_midi_note(entity)))
        .collect::<Vec<_>>();
    let fallback = concrete
        .first()
        .map(|(entity, _)| *entity)
        .ok_or_else(|| boundary_error(binding, "figuration result has no concrete entity"))?;
    let mut provenance = Vec::with_capacity(pattern.len());
    for (index, event) in pattern.events().iter().enumerate() {
        let entity = concrete
            .iter()
            .find(|(_, note)| note.is_some_and(|note| note % 12 == event.pitch() % 12))
            .map_or(fallback, |(entity, _)| *entity);
        let fingerprint = ExtensionPayload::from_fields([
            ExtensionField::new(
                ExtensionKey::new("start").map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(event.start_tick()),
            ),
            ExtensionField::new(
                ExtensionKey::new("duration").map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(event.duration_ticks()),
            ),
            ExtensionField::new(
                ExtensionKey::new("pitch").map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(i64::from(event.pitch())),
            ),
            ExtensionField::new(
                ExtensionKey::new("velocity").map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(i64::from(event.velocity())),
            ),
            ExtensionField::new(
                ExtensionKey::new("channel").map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(i64::from(event.channel())),
            ),
        ])
        .map_err(|error| boundary_error(binding, error))?;
        let decisions = ExtensionPayload::from_fields([
            ExtensionField::new(
                ExtensionKey::new("figuration_cell")
                    .map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Text(
                    ExtensionText::new(cell_name)
                        .map_err(|error| boundary_error(binding, error))?,
                ),
            ),
            ExtensionField::new(
                ExtensionKey::new("progression_position")
                    .map_err(|error| boundary_error(binding, error))?,
                ExtensionValue::Integer(
                    i64::try_from(position).map_err(|error| boundary_error(binding, error))?,
                ),
            ),
        ])
        .map_err(|error| boundary_error(binding, error))?;
        provenance.push(
            OutputProvenance::from_result(
                result,
                OutputReference::Event(index),
                entity,
                fingerprint,
                decisions,
            )
            .map_err(|error| boundary_error(binding, error))?,
        );
    }
    MaterializationPlan::new(
        result,
        MaterializationDraft {
            pattern,
            controls: Vec::new(),
            provenance,
        },
    )
    .map_err(|error| boundary_error(binding, error))
}

fn entity_midi_note(entity: &Entity) -> Option<u8> {
    let key = ExtensionKey::new("midi_note").ok()?;
    let ExtensionValue::Integer(value) = entity.payload().get(&key)? else {
        return None;
    };
    u8::try_from(*value).ok()
}

fn musical_context(binding: &str) -> Result<MusicalContext, Box<dyn std::error::Error>> {
    let theory = TheoryRef::new("neume.tonal.theory", "1")?;
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.keyboard",
        "1",
        ModelContextRequirements::new(),
    )?;
    Ok(MusicalContext::builder(
        theory,
        model,
        TemporalContext::Free,
        DeterministicSeedPath::root(stable_binding_seed(binding)),
    )
    .with_ensemble(EnsembleCapabilities::new().with_max_simultaneous_entities(8)?)
    .build()?)
}

fn realization_request(
    binding: &str,
    context: &MusicalContext,
    chord: &TonalChord,
    position: usize,
    policy: RealizationPolicy,
) -> Result<RealizationRequest, Box<dyn std::error::Error>> {
    let entity = Entity::new(
        context,
        EntityKey::new(format!("{binding}.{position}"))?,
        EntityKind::new("neume.tonal.chord")?,
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("symbol")?,
            ExtensionValue::Text(ExtensionText::new(ChordSymbol::from(chord.clone()).emit())?),
        )])?,
    );
    let entity_id = entity.id();
    let mut builder = MusicalDiagram::builder(context);
    builder.add_entity(entity)?;
    let diagram = builder.build()?;
    let region = MusicalRegion::new(
        &diagram,
        RegionSupport::Interval(FiniteInterval::new(0, KEYBOARD_POSITION_TICKS)?),
        [entity_id],
        [],
    )?;
    let analysis = Analysis::new(
        context,
        &region,
        AnalysisSpec::new(
            AnalysisFrameRef::new("neume.tonal.frame", "1")?,
            AnalysisKind::new("neume.tonal.keyboard_voicing")?,
            ExtensionPayload::new(),
            AnalysisProvenance::new(
                AnalysisMethod::new("neume.tonal.authored")?,
                PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
                [],
                ExtensionPayload::new(),
            )?,
            AnalysisAuthority::Authored,
            AnalysisStatus::Prescriptive,
        ),
    )?;
    let analysis_id = analysis.id();
    let mut overlay = AnalysisOverlay::new(&region);
    overlay.add(analysis)?;
    let selected = overlay.select_for_realization(
        analysis_id,
        RealizationKind::new("neume.tonal.keyboard")?,
        ExtensionPayload::new(),
    )?;
    let sort = TransformSort::atom(TransformSortRef::new(
        PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
        context.model(),
        TransformSortName::new("chord")?,
    ));
    let transform = TransformTerm::primitive(
        TransformSignature::new(sort.clone(), sort, TransformClass::TotalDeterministicPure),
        TransformName::new("neume.tonal.realize.keyboard")?,
        ExtensionPayload::new(),
        None,
    )?;
    let position_seed = u64::try_from(position)?;
    Ok(RealizationRequest::new(
        selected,
        RealizationRequestSpec::new(
            diagram,
            context.model().clone(),
            context.ensemble().clone(),
            transform,
            policy,
            DeterministicSeedPath::root(
                stable_binding_seed(binding)
                    .wrapping_add(position_seed)
                    .wrapping_add(1),
            ),
            provenance(binding)?,
        ),
    )?)
}

fn provenance(binding: &str) -> Result<StructuralProvenance, Box<dyn std::error::Error>> {
    Ok(StructuralProvenance::new(
        PackageRef::new(TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION.to_string())?,
        StructuralOperation::new("keyboard.request")?,
        [ProvenanceSource::whole(SourceReference::new(format!(
            "dsl.definition.{binding}"
        ))?)],
        ExtensionPayload::new(),
    )?)
}

fn stable_binding_seed(binding: &str) -> u64 {
    binding.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn boundary_error(binding: &str, error: impl std::fmt::Display) -> Box<str> {
    format!("tonal keyboard plan `{binding}`: {error}").into_boxed_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_named_plans() -> Program {
        neume_dsl::parse(
            "@bars 2\n\
             use org.neume.tonal.western exposing [chord_symbol, keyboard_voicing_plan]\n\
             bus synth : synth 'default'\n\
             opening = keyboard_voicing_plan([chord_symbol('Dm7'), chord_symbol('G7')], texture=:drop2, low=48, high=84, maximum_candidates=12)\n\
             release = keyboard_voicing_plan([chord_symbol('Cmaj7')], texture=:shell, low=48, high=84, voices=3, doubling=:none, maximum_candidates=12)\n\
             voice pads on synth = opening\n\
             voice answer on synth = release\n",
        )
        .expect("fixture parses")
    }

    #[test]
    fn discovers_every_typed_plan_without_binding_conventions() {
        let schedule = ApplicationCompositionRoot::new()
            .expect("bundled packages assemble")
            .schedule(&two_named_plans())
            .expect("typed plans schedule");

        assert_eq!(schedule.materializations["opening"].segments().len(), 2);
        assert_eq!(schedule.materializations["release"].segments().len(), 1);
        assert_eq!(schedule.voices["pads"].len(), 8);
        assert_eq!(schedule.voices["answer"].len(), 3);
    }

    #[test]
    fn standard_root_is_certified_only_once() {
        let first = standard().expect("standard root assembles");
        let second = standard().expect("standard root remains available");
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn ordinary_package_free_program_uses_the_same_root() {
        let program =
            neume_dsl::parse("bus synth : synth 'default'\nvoice lead on synth = \"60 62\"\n")
                .expect("fixture parses");
        let schedule = schedule(&program).expect("ordinary scheduling remains supported");
        assert_eq!(schedule.voices["lead"].len(), 2);
        assert!(schedule.materializations.is_empty());
    }
}
