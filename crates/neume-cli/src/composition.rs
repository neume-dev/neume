//! Production composition root for the bundled Neume application.
//!
//! `neume-dsl` deliberately has no knowledge of particular musical
//! traditions. This module is the host-level seam that selects the packages
//! shipped by the CLI, freezes their public registry, and injects their
//! realization boundaries into the generic scheduler.

use std::sync::OnceLock;

use neume_dsl::{
    DslType, ExpandedProgram, NamedMaterialization, NamedMaterializationSegment, Program, Schedule,
    ScheduleError, TracedSchedule, schedule_traced_with_realization, schedule_with_realization,
};
use neume_package::{PackageRegistry, PackageRegistryError, RegistryId, RegistrySnapshot};
use neume_realize::{
    CandidateGeneratorRegistry, HardConstraintRegistry, MaterializationRegistry, RealizationEngine,
    RealizationPolicy, RealizationRequest, RealizationRequestSpec, SoftPolicyRegistry,
    StructuralOperation, StructuralProvenance,
};
use neume_structure::{
    Analysis, AnalysisAuthority, AnalysisFrameRef, AnalysisKind, AnalysisMethod, AnalysisOverlay,
    AnalysisProvenance, AnalysisSpec, AnalysisStatus, DeterministicSeedPath, EnsembleCapabilities,
    Entity, EntityKey, EntityKind, ExtensionField, ExtensionKey, ExtensionPayload, ExtensionText,
    ExtensionValue, FiniteInterval, ModelContextRequirements, ModelRef, MusicalContext,
    MusicalDiagram, MusicalRegion, PackageRef, ProvenanceSource, RealizationKind, RegionSupport,
    SourceReference, TemporalContext, TheoryRef,
};
use neume_tonal::{
    ChordSymbol, KeyboardMaterializationSpec, KeyboardVoicingPlan, TONAL_KEYBOARD_PLAN_SORT,
    TONAL_PACKAGE_ID, TONAL_PACKAGE_VERSION, TonalChord, TonalPackageError,
    decode_keyboard_voicing_plan, register_keyboard_runtime, tonal_package_definition,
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
        schedule_with_realization(program, &self.packages, &TonalKeyboardBoundary)
    }

    /// Schedule like [`Self::schedule`] while retaining the semantic render
    /// trace used by exporters and inspection tools.
    ///
    /// # Errors
    ///
    /// Returns the same typed diagnostics as [`Self::schedule`].
    pub fn schedule_traced(&self, program: &Program) -> Result<TracedSchedule, ScheduleError> {
        schedule_traced_with_realization(program, &self.packages, &TonalKeyboardBoundary)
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
struct TonalKeyboardBoundary;

impl neume_dsl::StructuralRealizationBoundary for TonalKeyboardBoundary {
    fn realize(&self, program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
        let package = format!("{TONAL_PACKAGE_ID}@{TONAL_PACKAGE_VERSION}");
        program
            .definitions
            .iter()
            .filter(|(_, expression)| {
                matches!(
                    &expression.ty,
                    DslType::Domain {
                        package: expression_package,
                        sort,
                    } if expression_package == &package && sort == TONAL_KEYBOARD_PLAN_SORT
                )
            })
            .map(|(binding, expression)| {
                let value = expression.value.as_ref().ok_or_else(|| {
                    format!(
                        "typed tonal keyboard plan `{binding}` has no compile-time package value"
                    )
                    .into_boxed_str()
                })?;
                let plan = decode_keyboard_voicing_plan(value)
                    .map_err(|error| boundary_error(binding, error))?;
                materialize_keyboard_plan(binding, &plan)
            })
            .collect()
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
