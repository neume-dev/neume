//! Certified package contract and theory-neutral component adapters.

use crate::{
    CombinatorialRelation, OrderedSeries, PitchClassSet, SerialError, SerialPitchTarget,
    SerialRealizationError, SerialRealizationPlan, SerialRhythmTarget, SerialRowForm,
    SetClassRelation, SetClassRelations,
};
use neume_cat::instances::onset_set::OnsetSet;
use neume_cat::instances::series::{SerialOp, Series};
use neume_cat::instances::zn::Zn;
use neume_cat::law_test::{ExpectedOutcome, LawTestPlan, LawTestScope};
use neume_cat::laws::check_group_action_model;
use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CheckerScope,
    CodecValidationInput, ModelClaims, ModelDeclaration, OperationArity, OperationDeclaration,
    RegistrationValueCodec, ScopedCheckerResult, ValueCodecDeclaration, ValueCodecError,
    certify_model,
};
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentParameter,
    ComponentRequest, Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility,
    ModelingLimit, ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview,
    PackageValue, PackageVersion, ParameterValueKind, Provenance, SourceReference, StableKey,
    TerminologyNote, Vocabulary, ready_model_requirement,
};

/// Canonical package identity.
pub const SERIAL_PACKAGE_ID: &str = "org.neume.theory.pitch_class_set_serial";
/// Current package-contract version.
pub const SERIAL_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);

const SORT_SET: &str = "neume.serial.sort.pitch_class_set";
const SORT_SERIES: &str = "neume.serial.sort.ordered_series";
const SORT_PITCH_LIST: &str = "neume.serial.sort.pitch_class_integer_list";
const SORT_FORM: &str = "neume.serial.sort.pitch_class_form";
const SORT_ICV: &str = "neume.serial.sort.interval_class_vector";
const SORT_SET_RELATIONS: &str = "neume.serial.sort.set_class_relations";
const SORT_COMBINATORIAL: &str = "neume.serial.sort.combinatorial_relation";
const SORT_PITCH_TARGET: &str = "neume.serial.sort.pitch_target";
const SORT_RHYTHM_TARGET: &str = "neume.serial.sort.rhythm_target";
/// Package sort containing a checked ordered-series realization plan.
pub const SERIAL_REALIZATION_PLAN_SORT: &str = "neume.serial.sort.realization_plan";
const SORT_EVENTS: &str = "neume.serial.sort.midi_events";

const CONSTRUCT_SET: &str = "neume.serial.constructor.pitch_class_set";
const CONSTRUCT_SERIES: &str = "neume.serial.constructor.ordered_series";
const ANALYZE_NORMAL: &str = "neume.serial.analysis.normal_form";
const ANALYZE_PRIME: &str = "neume.serial.analysis.prime_form";
const ANALYZE_ICV: &str = "neume.serial.analysis.interval_class_vector";
const ANALYZE_SET_RELATIONS: &str = "neume.serial.analysis.set_class_relations";
const ANALYZE_COMBINATORIAL: &str = "neume.serial.analysis.combinatorial_relation";

const SET_TRANSPOSE: &str = "neume.serial.transform.set_transpose";
const SET_INVERT: &str = "neume.serial.transform.set_invert";
const SET_MULTIPLY: &str = "neume.serial.transform.set_multiply";
const SERIES_TRANSPOSE: &str = "neume.serial.transform.series_transpose";
const SERIES_INVERT: &str = "neume.serial.transform.series_invert";
const SERIES_MULTIPLY: &str = "neume.serial.transform.series_multiply";
const SERIES_RETROGRADE: &str = "neume.serial.transform.series_retrograde";
const CONSTRUCT_PITCH_TARGET: &str = "neume.serial.constructor.register_path";
const CONSTRUCT_RHYTHM_TARGET: &str = "neume.serial.constructor.event_rhythm";
const CONSTRUCT_REALIZATION_PLAN: &str = "neume.serial.constructor.realization_plan";
const REALIZE_MIDI: &str = "neume.serial.realizer.ordered_midi";

const SET_CAPABILITY: &str = "neume.serial.capability.pitch_class_sets";
const SERIES_CAPABILITY: &str = "neume.serial.capability.affine_order_action";
const GROUP_ACTION_CLAIM: &str = "neume.cat.group_action";

const SET_TAG: &str = "neume.serial.value.pitch_class_set";
const SERIES_TAG: &str = "neume.serial.value.ordered_series";
const PITCH_TARGET_TAG: &str = "neume.serial.value.pitch_target";
const RHYTHM_TARGET_TAG: &str = "neume.serial.value.rhythm_target";
const REALIZATION_PLAN_TAG: &str = "neume.serial.value.realization_plan";

/// Package construction, certification, or value-adapter failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SerialPackageError {
    /// A built-in stable identity was invalid.
    #[error("invalid built-in serial package identity: {0}")]
    Identity(String),
    /// A bounded categorical law plan failed.
    #[error("serial package law check failed: {0}")]
    Law(String),
    /// Model certification rejected a declaration or checker result.
    #[error("serial package model certification failed: {0}")]
    Certification(String),
    /// A theory-neutral package value was malformed.
    #[error("malformed serial package value: {0}")]
    Wire(String),
    /// Typed pitch-class structure was invalid.
    #[error(transparent)]
    Serial(#[from] SerialError),
    /// Explicit realization data was invalid.
    #[error(transparent)]
    Realization(#[from] SerialRealizationError),
}

/// Build the package contract with fresh, exact categorical certificates.
pub fn serial_package_contract() -> Result<PackageContract, SerialPackageError> {
    let set_ready = certify_set_model()?;
    let series_ready = certify_series_model()?;
    contract_for(&set_ready, &series_ready)
}

/// Build the complete installable definition.
pub fn serial_package_definition() -> Result<PackageDefinition, SerialPackageError> {
    let set_ready = certify_set_model()?;
    let series_ready = certify_series_model()?;
    let contract = contract_for(&set_ready, &series_ready)?;
    Ok(PackageDefinition::new(contract)
        .with_ready_model(set_ready)
        .with_ready_model(series_ready)
        .with_component(SerialComponent::ConstructSet)
        .with_component(SerialComponent::ConstructSeries)
        .with_component(SerialComponent::NormalForm)
        .with_component(SerialComponent::PrimeForm)
        .with_component(SerialComponent::IntervalClassVector)
        .with_component(SerialComponent::SetClassRelations)
        .with_component(SerialComponent::CombinatorialRelation)
        .with_component(SerialComponent::SetTranspose)
        .with_component(SerialComponent::SetInvert)
        .with_component(SerialComponent::SetMultiply)
        .with_component(SerialComponent::SeriesTranspose)
        .with_component(SerialComponent::SeriesInvert)
        .with_component(SerialComponent::SeriesMultiply)
        .with_component(SerialComponent::SeriesRetrograde)
        .with_component(SerialComponent::ConstructPitchTarget)
        .with_component(SerialComponent::ConstructRhythmTarget)
        .with_component(SerialComponent::ConstructRealizationPlan)
        .with_component(SerialComponent::MidiRealizer))
}

fn contract_for(
    set_ready: &impl neume_package::RegistryReadyModel,
    series_ready: &impl neume_package::RegistryReadyModel,
) -> Result<PackageContract, SerialPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(SERIAL_PACKAGE_ID).map_err(identity_error)?,
        SERIAL_PACKAGE_VERSION,
        "Root-free twelve-pitch-class set analysis and ordered affine serial operations.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_SET,
                "An unordered subset of the twelve pitch classes, with no root or chord quality.",
            ),
            (
                SORT_PITCH_LIST,
                "An ordered list of integer pitch-class representatives at the package boundary.",
            ),
            (
                SORT_SERIES,
                "An ordered pitch-class tuple; repetition is allowed and row completeness is explicit.",
            ),
            (
                SORT_FORM,
                "Canonical packed-left normal or transposition/inversion prime form.",
            ),
            (SORT_ICV, "Counts for interval classes 1 through 6."),
            (
                SORT_SET_RELATIONS,
                "Exact Tn, TnI, complement, Z, and common-tone relationship evidence.",
            ),
            (
                SORT_COMBINATORIAL,
                "Evidence that two equal opening segments form the complete aggregate.",
            ),
            (
                SORT_PITCH_TARGET,
                "One explicit register reference for every ordered position.",
            ),
            (
                SORT_RHYTHM_TARGET,
                "Explicit onset, duration, and velocity for every ordered position.",
            ),
            (
                SERIAL_REALIZATION_PLAN_SORT,
                "A checked source row, derived row form, partition, pitch target, and rhythm target.",
            ),
            (
                SORT_EVENTS,
                "Concrete ordered MIDI events with retained row and partition provenance.",
            ),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, SerialPackageError>>()?,
    };

    contract.constructors = vec![
        component(
            CONSTRUCT_SET,
            ComponentKind::Constructor,
            Some(SORT_PITCH_LIST),
            SORT_SET,
            "Construct an unordered set from pitch-class integers; duplicates collapse.",
        )?,
        component(
            CONSTRUCT_SERIES,
            ComponentKind::Constructor,
            Some(SORT_PITCH_LIST),
            SORT_SERIES,
            "Construct an ordered series from pitch-class integers; positions are retained.",
        )?,
        component(
            CONSTRUCT_PITCH_TARGET,
            ComponentKind::Constructor,
            Some(SORT_PITCH_LIST),
            SORT_PITCH_TARGET,
            "Construct an explicit register path with one reference per ordered position.",
        )?,
        component(
            CONSTRUCT_RHYTHM_TARGET,
            ComponentKind::Constructor,
            Some(SORT_PITCH_LIST),
            SORT_RHYTHM_TARGET,
            "Construct explicit onset, duration, and velocity targets without deriving them from pitch classes.",
        )?,
        component(
            CONSTRUCT_REALIZATION_PLAN,
            ComponentKind::Constructor,
            Some(SORT_SERIES),
            SERIAL_REALIZATION_PLAN_SORT,
            "Verify a claimed row form and combine it with explicit partition, pitch, and rhythm targets.",
        )?,
    ];
    contract.analyses = vec![
        component(
            ANALYZE_NORMAL,
            ComponentKind::Analysis,
            Some(SORT_SET),
            SORT_FORM,
            "Compute packed-left normal form.",
        )?,
        component(
            ANALYZE_PRIME,
            ComponentKind::Analysis,
            Some(SORT_SET),
            SORT_FORM,
            "Compute Tn/TnI-canonical prime form.",
        )?,
        component(
            ANALYZE_ICV,
            ComponentKind::Analysis,
            Some(SORT_SET),
            SORT_ICV,
            "Count every unordered interval class.",
        )?,
        component(
            ANALYZE_SET_RELATIONS,
            ComponentKind::Analysis,
            Some(SORT_SET),
            SORT_SET_RELATIONS,
            "Compare two sets for Tn, TnI, complement, Z, and common-tone relations.",
        )?,
        component(
            ANALYZE_COMBINATORIAL,
            ComponentKind::Analysis,
            Some(SORT_SERIES),
            SORT_COMBINATORIAL,
            "Check whether two opening segments form one complete aggregate.",
        )?,
    ];
    contract.typed_transforms = [
        (
            SET_TRANSPOSE,
            SORT_SET,
            "Total invertible cyclic transposition of an unordered set.",
        ),
        (
            SET_INVERT,
            SORT_SET,
            "Total self-invertible affine reflection of an unordered set.",
        ),
        (
            SET_MULTIPLY,
            SORT_SET,
            "Partial multiplication, applicable exactly to units modulo twelve.",
        ),
        (
            SERIES_TRANSPOSE,
            SORT_SERIES,
            "Total invertible transposition preserving tuple order.",
        ),
        (
            SERIES_INVERT,
            SORT_SERIES,
            "Total self-invertible reflection preserving tuple order.",
        ),
        (
            SERIES_MULTIPLY,
            SORT_SERIES,
            "Partial multiplication, applicable exactly to units modulo twelve.",
        ),
        (
            SERIES_RETROGRADE,
            SORT_SERIES,
            "Total self-invertible reversal of tuple order.",
        ),
    ]
    .into_iter()
    .map(|(name, sort, summary)| {
        component(
            name,
            ComponentKind::TypedTransform,
            Some(sort),
            sort,
            summary,
        )
    })
    .collect::<Result<Vec<_>, SerialPackageError>>()?;
    contract.realizers.push(component(
        REALIZE_MIDI,
        ComponentKind::Realizer,
        Some(SERIAL_REALIZATION_PLAN_SORT),
        SORT_EVENTS,
        "Realize the ordered carrier as concrete MIDI while retaining source, row form, position, and partition evidence.",
    )?);

    contract.model_evidence = vec![
        ready_model_requirement(set_ready),
        ready_model_requirement(series_ready),
    ];
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "Pitch-class set and twelve-tone serial techniques are modeled as formal analytical/compositional systems, not as universal accounts of pitch organization."
                .to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.serial.source.forte_1973")?,
                citation:
                    "Allen Forte, The Structure of Atonal Music (Yale University Press, 1973)."
                        .to_owned(),
                locator: Some("ISBN 9780300021202".to_owned()),
            },
            SourceReference {
                key: key("neume.serial.source.morris_1987")?,
                citation:
                    "Robert D. Morris, Composition with Pitch-Classes: A Theory of Compositional Design (Yale University Press, 1987)."
                        .to_owned(),
                locator: Some("ISBN 9780300036848".to_owned()),
            },
            SourceReference {
                key: key("neume.serial.source.babbitt_1955")?,
                citation:
                    "Milton Babbitt, “Some Aspects of Twelve-Tone Composition,” The Score 12 (1955), 53-61."
                        .to_owned(),
                locator: None,
            },
        ],
    };
    contract.documentation = Documentation {
        overview:
            "Unordered set classes and ordered rows are separate carriers sharing a checked affine group action."
                .to_owned(),
        tutorials: vec![
            "crates/neume-serial/tests/serial_package.rs".to_owned(),
            "crates/neume-serial/tests/typed_registry.rs".to_owned(),
        ],
        reference: vec![
            "crates/neume-serial/src/model.rs".to_owned(),
            "crates/neume-serial/src/analysis.rs".to_owned(),
            "crates/neume-serial/src/registry.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        ModelingLimit {
            key: key("neume.serial.limit.twelve_pitch_classes")?,
            description:
                "This package fixes the compositional carrier to twelve equal pitch classes; the reusable categorical instances remain generic in N."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.serial.limit.explicit_realization")?,
            description:
                "Ordered series are not playable by themselves; register, rhythm, partition, and realization target remain explicit opt-in data."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.serial.limit.packed_left_prime_form")?,
            description:
                "Prime form uses the documented packed-left Tn/TnI algorithm; alternative historical catalog-number conventions are not silently substituted."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.serial.limit.no_spelling_register")?,
            description:
                "Pitch spelling, register, voicing, rhythm, orchestration, and tuning realization are intentionally outside these carriers."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.serial.limit.combinatorial_openings")?,
            description:
                "Combinatoriality checks equal opening segments totaling twelve positions; other partition schemes require an explicit external analysis."
                    .to_owned(),
        },
    ];
    contract.review = Some(PackageReview {
        model_scope: "The root-free twelve-pitch-class set analyses, ordered affine series operations, and explicit finite MIDI realization plan declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "prime form".to_owned(),
                usage: "The package's documented packed-left Tn/TnI canonicalization, not a silent alias for every historical catalog convention.".to_owned(),
            },
            TerminologyNote {
                term: "row".to_owned(),
                usage: "An ordered pitch-class series whose aggregate completeness is explicit; register, rhythm, spelling, and orchestration remain separate targets.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct composer, analyst, or practitioner consultation is represented by this review. The package is bounded to its cited analytical sources, formal laws, fixtures, and explicit limitations.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-serial/tests/serial_package.rs".to_owned(),
            "crates/neume-serial/tests/typed_registry.rs".to_owned(),
            "crates/neume-serial/tests/editable_views.rs".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep formal claims, source attribution, terminology, scope, laws, limits, and executable witnesses aligned; evaluate corrections; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, formal law checks, and executable witnesses together after review under PACKAGE_REVIEW.md.".to_owned(),
        removal: "Remove the package from the bundled assembly when material harm, unsupported claims, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

/// Encode an unordered set at the package boundary.
#[must_use]
pub fn encode_pitch_class_set_value(set: PitchClassSet) -> PackageValue {
    PackageValue::Variant {
        tag: key_infallible(SET_TAG),
        value: Box::new(pitches_value(set.pitch_classes())),
    }
}

/// Strictly decode an unordered set.
pub fn decode_pitch_class_set_value(
    value: &PackageValue,
) -> Result<PitchClassSet, SerialPackageError> {
    let pitches = tagged_pitches(value, SET_TAG)?;
    PitchClassSet::try_new(pitches).map_err(Into::into)
}

/// Encode an ordered series at the package boundary.
#[must_use]
pub fn encode_ordered_series_value(series: &OrderedSeries) -> PackageValue {
    PackageValue::Variant {
        tag: key_infallible(SERIES_TAG),
        value: Box::new(pitches_value(series.pitch_classes())),
    }
}

/// Strictly decode an ordered series.
pub fn decode_ordered_series_value(
    value: &PackageValue,
) -> Result<OrderedSeries, SerialPackageError> {
    OrderedSeries::try_new(tagged_pitches(value, SERIES_TAG)?).map_err(Into::into)
}

/// Encode an explicit ordered-series realization plan.
#[must_use]
pub fn encode_serial_realization_plan(plan: &SerialRealizationPlan) -> PackageValue {
    let form = plan.form();
    PackageValue::Variant {
        tag: key_infallible(REALIZATION_PLAN_TAG),
        value: Box::new(record([
            ("source", encode_ordered_series_value(plan.source())),
            ("series", encode_ordered_series_value(plan.series())),
            ("form", PackageValue::Text(form.operation().to_owned())),
            (
                "parameter",
                PackageValue::Integer(i64::from(form.parameter().unwrap_or(0))),
            ),
            (
                "partitions",
                PackageValue::List(
                    plan.partitions()
                        .iter()
                        .map(|size| PackageValue::Integer(i64::try_from(*size).unwrap_or(i64::MAX)))
                        .collect(),
                ),
            ),
            ("pitch", encode_pitch_target(plan.pitch_target())),
            ("rhythm", encode_rhythm_target(plan.rhythm_target())),
        ])),
    }
}

/// Decode and revalidate an explicit ordered-series realization plan.
pub fn decode_serial_realization_plan(
    value: &PackageValue,
) -> Result<SerialRealizationPlan, SerialPackageError> {
    let fields = tagged_record(value, REALIZATION_PLAN_TAG)?;
    let source = decode_ordered_series_value(record_field(fields, "source")?)?;
    let series = decode_ordered_series_value(record_field(fields, "series")?)?;
    let form = decode_row_form(
        text_value(record_field(fields, "form")?, "form")?,
        integer_value(record_field(fields, "parameter")?, "parameter")?,
    )?;
    let partitions = usize_list(record_field(fields, "partitions")?, "partitions")?;
    let pitch = decode_pitch_target(record_field(fields, "pitch")?)?;
    let rhythm = decode_rhythm_target(record_field(fields, "rhythm")?)?;
    SerialRealizationPlan::new(source, form, series, partitions, pitch, rhythm).map_err(Into::into)
}

fn encode_pitch_target(target: &SerialPitchTarget) -> PackageValue {
    PackageValue::Variant {
        tag: key_infallible(PITCH_TARGET_TAG),
        value: Box::new(pitches_value(target.references().to_vec())),
    }
}

fn decode_pitch_target(value: &PackageValue) -> Result<SerialPitchTarget, SerialPackageError> {
    SerialPitchTarget::new(tagged_pitches(value, PITCH_TARGET_TAG)?).map_err(Into::into)
}

fn encode_rhythm_target(target: &SerialRhythmTarget) -> PackageValue {
    PackageValue::Variant {
        tag: key_infallible(RHYTHM_TARGET_TAG),
        value: Box::new(record([
            (
                "onsets",
                PackageValue::List(
                    target
                        .onsets()
                        .iter()
                        .copied()
                        .map(PackageValue::Integer)
                        .collect(),
                ),
            ),
            (
                "durations",
                PackageValue::List(
                    target
                        .durations()
                        .iter()
                        .copied()
                        .map(PackageValue::Integer)
                        .collect(),
                ),
            ),
            ("velocities", pitches_value(target.velocities().to_vec())),
        ])),
    }
}

fn decode_rhythm_target(value: &PackageValue) -> Result<SerialRhythmTarget, SerialPackageError> {
    let fields = tagged_record(value, RHYTHM_TARGET_TAG)?;
    SerialRhythmTarget::new(
        integer_list(record_field(fields, "onsets")?, "onsets")?,
        integer_list(record_field(fields, "durations")?, "durations")?,
        raw_pitches(record_field(fields, "velocities")?).map_err(SerialPackageError::Wire)?,
    )
    .map_err(Into::into)
}

#[derive(Clone, Copy)]
enum SerialComponent {
    ConstructSet,
    ConstructSeries,
    NormalForm,
    PrimeForm,
    IntervalClassVector,
    SetClassRelations,
    CombinatorialRelation,
    SetTranspose,
    SetInvert,
    SetMultiply,
    SeriesTranspose,
    SeriesInvert,
    SeriesMultiply,
    SeriesRetrograde,
    ConstructPitchTarget,
    ConstructRhythmTarget,
    ConstructRealizationPlan,
    MidiRealizer,
}

impl SerialComponent {
    const fn name(self) -> &'static str {
        match self {
            Self::ConstructSet => CONSTRUCT_SET,
            Self::ConstructSeries => CONSTRUCT_SERIES,
            Self::NormalForm => ANALYZE_NORMAL,
            Self::PrimeForm => ANALYZE_PRIME,
            Self::IntervalClassVector => ANALYZE_ICV,
            Self::SetClassRelations => ANALYZE_SET_RELATIONS,
            Self::CombinatorialRelation => ANALYZE_COMBINATORIAL,
            Self::SetTranspose => SET_TRANSPOSE,
            Self::SetInvert => SET_INVERT,
            Self::SetMultiply => SET_MULTIPLY,
            Self::SeriesTranspose => SERIES_TRANSPOSE,
            Self::SeriesInvert => SERIES_INVERT,
            Self::SeriesMultiply => SERIES_MULTIPLY,
            Self::SeriesRetrograde => SERIES_RETROGRADE,
            Self::ConstructPitchTarget => CONSTRUCT_PITCH_TARGET,
            Self::ConstructRhythmTarget => CONSTRUCT_RHYTHM_TARGET,
            Self::ConstructRealizationPlan => CONSTRUCT_REALIZATION_PLAN,
            Self::MidiRealizer => REALIZE_MIDI,
        }
    }
}

impl ComponentImplementation for SerialComponent {
    fn key(&self) -> StableKey {
        key_infallible(self.name())
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        validate_parameters(*self, request)?;
        match self {
            Self::ConstructSet => decode_raw_pitches(&request.input)
                .and_then(|values| PitchClassSet::try_new(values).map_err(component_error))
                .map(encode_pitch_class_set_value),
            Self::ConstructSeries => decode_raw_pitches(&request.input)
                .and_then(|values| OrderedSeries::try_new(values).map_err(component_error))
                .map(|series| encode_ordered_series_value(&series)),
            Self::NormalForm => decode_set_component(&request.input)
                .map(PitchClassSet::normal_form)
                .map(pitches_value),
            Self::PrimeForm => decode_set_component(&request.input)
                .map(PitchClassSet::prime_form)
                .map(pitches_value),
            Self::IntervalClassVector => decode_set_component(&request.input)
                .map(PitchClassSet::interval_class_vector)
                .map(|vector| {
                    PackageValue::List(
                        vector
                            .counts()
                            .into_iter()
                            .map(|count| PackageValue::Integer(i64::from(count)))
                            .collect(),
                    )
                }),
            Self::SetClassRelations => {
                let left = decode_set_component(&request.input)?;
                let right = parameter(request, "other").and_then(decode_set_component)?;
                Ok(encode_set_relations(&SetClassRelations::between(
                    left, right,
                )))
            }
            Self::CombinatorialRelation => {
                let left = decode_series_component(&request.input)?;
                let right = parameter(request, "other").and_then(decode_series_component)?;
                let segment_len = usize_parameter(request, "segment_len")?;
                CombinatorialRelation::between(&left, &right, segment_len)
                    .map(|relation| encode_combinatorial(&relation))
                    .map_err(component_error)
            }
            Self::SetTranspose => {
                let set = decode_set_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                Ok(encode_pitch_class_set_value(set.transpose(parameter)))
            }
            Self::SetInvert => {
                let set = decode_set_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                Ok(encode_pitch_class_set_value(set.invert(parameter)))
            }
            Self::SetMultiply => {
                let set = decode_set_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                set.multiply(parameter)
                    .map(encode_pitch_class_set_value)
                    .map_err(component_error)
            }
            Self::SeriesTranspose => {
                let series = decode_series_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                Ok(encode_ordered_series_value(&series.transpose(parameter)))
            }
            Self::SeriesInvert => {
                let series = decode_series_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                Ok(encode_ordered_series_value(&series.invert(parameter)))
            }
            Self::SeriesMultiply => {
                let series = decode_series_component(&request.input)?;
                let parameter = pitch_parameter(request)?;
                series
                    .multiply(parameter)
                    .map(|series| encode_ordered_series_value(&series))
                    .map_err(component_error)
            }
            Self::SeriesRetrograde => decode_series_component(&request.input)
                .map(|series| encode_ordered_series_value(&series.retrograde())),
            Self::ConstructPitchTarget => decode_raw_pitches(&request.input)
                .and_then(|references| SerialPitchTarget::new(references).map_err(component_error))
                .map(|target| encode_pitch_target(&target)),
            Self::ConstructRhythmTarget => {
                let onsets = integer_list_component(&request.input, "event_rhythm input onsets")?;
                let durations =
                    integer_list_component(parameter(request, "durations")?, "durations")?;
                let velocities = decode_raw_pitches(parameter(request, "velocities")?)?;
                SerialRhythmTarget::new(onsets, durations, velocities)
                    .map(|target| encode_rhythm_target(&target))
                    .map_err(component_error)
            }
            Self::ConstructRealizationPlan => {
                let series = decode_series_component(&request.input)?;
                let source = decode_series_component(parameter(request, "source")?)?;
                let form_name = text_component(parameter(request, "form")?, "form")?;
                let parameter_value =
                    integer_component(parameter(request, "parameter")?, "parameter")?;
                let form = decode_row_form(&form_name, parameter_value).map_err(component_error)?;
                let partitions =
                    usize_list_component(parameter(request, "partitions")?, "partitions")?;
                let pitch = decode_pitch_target(parameter(request, "registers")?)
                    .map_err(component_error)?;
                let rhythm =
                    decode_rhythm_target(parameter(request, "timing")?).map_err(component_error)?;
                SerialRealizationPlan::new(source, form, series, partitions, pitch, rhythm)
                    .map(|plan| encode_serial_realization_plan(&plan))
                    .map_err(component_error)
            }
            Self::MidiRealizer => decode_serial_realization_plan(&request.input)
                .map(|plan| encode_serial_realization_plan(&plan))
                .map_err(component_error),
        }
    }
}

fn encode_set_relations(relations: &SetClassRelations) -> PackageValue {
    record([
        (
            "common_tones",
            PackageValue::Integer(i64::from(relations.common_tones())),
        ),
        (
            "relations",
            PackageValue::List(
                relations
                    .relations()
                    .iter()
                    .map(|relation| match relation {
                        SetClassRelation::Transposition { amount } => record([
                            ("kind", PackageValue::Text("transposition".to_owned())),
                            ("parameter", PackageValue::Integer(i64::from(*amount))),
                        ]),
                        SetClassRelation::Inversion { axis } => record([
                            ("kind", PackageValue::Text("inversion".to_owned())),
                            ("parameter", PackageValue::Integer(i64::from(*axis))),
                        ]),
                        SetClassRelation::Complements => {
                            record([("kind", PackageValue::Text("complements".to_owned()))])
                        }
                        SetClassRelation::ZRelated => {
                            record([("kind", PackageValue::Text("z_related".to_owned()))])
                        }
                    })
                    .collect(),
            ),
        ),
    ])
}

fn encode_combinatorial(relation: &CombinatorialRelation) -> PackageValue {
    record([
        (
            "segment_len",
            PackageValue::Integer(i64::try_from(relation.segment_len()).unwrap_or(i64::MAX)),
        ),
        (
            "left_segment",
            encode_pitch_class_set_value(relation.left_segment()),
        ),
        (
            "right_segment",
            encode_pitch_class_set_value(relation.right_segment()),
        ),
        (
            "whole_series_operation_count",
            PackageValue::Integer(
                i64::try_from(relation.whole_series_operations().len()).unwrap_or(i64::MAX),
            ),
        ),
    ])
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, SerialPackageError> {
    let applicability = input.map_or_else(
        || format!("Constructs `{output}` in the root-free pitch-class/serial model."),
        |input| {
            format!(
                "Applies to `{input}` in the root-free pitch-class/serial model and produces `{output}`."
            )
        },
    );
    let remediation = input.map_or_else(
        || "Supply the documented pitch-class integers or ordered-series data.".to_owned(),
        |input| {
            format!(
                "Supply a structurally valid `{input}` value and parameters admitted by the declared affine or analytical operation."
            )
        },
    );
    let mut component =
        ComponentContract::new(key(name)?, kind, summary, applicability, remediation)
            .with_output_sort(key(output)?);
    if let Some(input) = input {
        component = component.with_input_sort(key(input)?);
    }
    component = component.with_parameters(component_parameters(name)?);
    Ok(component)
}

fn component_parameters(component: &str) -> Result<Vec<ComponentParameter>, SerialPackageError> {
    let required = |name: &str,
                    value_kind: ParameterValueKind,
                    summary: &str|
     -> Result<ComponentParameter, SerialPackageError> {
        Ok(ComponentParameter::required(
            key(name)?,
            value_kind,
            summary,
        ))
    };
    match component {
        ANALYZE_SET_RELATIONS => Ok(vec![required(
            "other",
            ParameterValueKind::Sort(key(SORT_SET)?),
            "Set compared with the primary input.",
        )?]),
        ANALYZE_COMBINATORIAL => Ok(vec![
            required(
                "other",
                ParameterValueKind::Sort(key(SORT_SERIES)?),
                "Series compared with the primary input.",
            )?,
            required(
                "segment_len",
                ParameterValueKind::Integer,
                "Positive opening-segment length used for aggregate comparison.",
            )?,
        ]),
        SET_TRANSPOSE | SET_INVERT | SET_MULTIPLY | SERIES_TRANSPOSE | SERIES_INVERT
        | SERIES_MULTIPLY => Ok(vec![required(
            "parameter",
            ParameterValueKind::Integer,
            "Pitch-class operation parameter interpreted modulo twelve.",
        )?]),
        CONSTRUCT_RHYTHM_TARGET => Ok(vec![
            required(
                "durations",
                ParameterValueKind::Integer,
                "Positive duration list with one value per onset.",
            )?,
            required(
                "velocities",
                ParameterValueKind::Integer,
                "Nonzero MIDI velocity list with one value per onset.",
            )?,
        ]),
        CONSTRUCT_REALIZATION_PLAN => Ok(vec![
            required(
                "form",
                ParameterValueKind::Text,
                "prime, transpose, invert, multiply, or retrograde.",
            )?,
            required(
                "parameter",
                ParameterValueKind::Integer,
                "Operation parameter, or zero for prime and retrograde.",
            )?,
            required(
                "partitions",
                ParameterValueKind::Integer,
                "Positive consecutive partition sizes covering the series.",
            )?,
            required(
                "registers",
                ParameterValueKind::Sort(key(SORT_PITCH_TARGET)?),
                "Explicit register path.",
            )?,
            required(
                "timing",
                ParameterValueKind::Sort(key(SORT_RHYTHM_TARGET)?),
                "Explicit event rhythm.",
            )?,
            required(
                "source",
                ParameterValueKind::Sort(key(SORT_SERIES)?),
                "Authored source series used to verify the claimed form.",
            )?,
        ]),
        CONSTRUCT_SET
        | CONSTRUCT_SERIES
        | ANALYZE_NORMAL
        | ANALYZE_PRIME
        | ANALYZE_ICV
        | SERIES_RETROGRADE
        | CONSTRUCT_PITCH_TARGET
        | REALIZE_MIDI => Ok(Vec::new()),
        _ => Err(SerialPackageError::Identity(format!(
            "completion metadata missing for `{component}`"
        ))),
    }
}

fn key(value: &str) -> Result<StableKey, SerialPackageError> {
    StableKey::new(value).map_err(identity_error)
}

fn key_infallible(value: &str) -> StableKey {
    StableKey::new(value).expect("built-in serial key is valid")
}

fn identity_error(error: impl ToString) -> SerialPackageError {
    let detail = error.to_string();
    drop(error);
    SerialPackageError::Identity(detail)
}

fn component_error(error: impl ToString) -> ComponentError {
    let detail = error.to_string();
    drop(error);
    ComponentError::new(
        key_infallible("neume.serial.diagnostic.invalid_request"),
        detail,
    )
}

fn pitches_value(values: Vec<u8>) -> PackageValue {
    PackageValue::List(
        values
            .into_iter()
            .map(|pitch| PackageValue::Integer(i64::from(pitch)))
            .collect(),
    )
}

fn tagged_pitches(value: &PackageValue, expected: &str) -> Result<Vec<u8>, SerialPackageError> {
    let PackageValue::Variant { tag, value } = value else {
        return Err(SerialPackageError::Wire(format!(
            "expected tagged `{expected}` value"
        )));
    };
    if tag.as_str() != expected {
        return Err(SerialPackageError::Wire(format!(
            "expected tag `{expected}`, found `{tag}`"
        )));
    }
    raw_pitches(value).map_err(SerialPackageError::Wire)
}

fn raw_pitches(value: &PackageValue) -> Result<Vec<u8>, String> {
    let PackageValue::List(values) = value else {
        return Err("expected a list of pitch-class integers".to_owned());
    };
    values
        .iter()
        .map(|value| match value {
            PackageValue::Integer(value) => u8::try_from(*value)
                .map_err(|_| format!("pitch-class integer {value} is outside u8")),
            _ => Err("pitch-class list contains a non-integer value".to_owned()),
        })
        .collect()
}

fn decode_raw_pitches(value: &PackageValue) -> Result<Vec<u8>, ComponentError> {
    raw_pitches(value).map_err(component_error)
}

fn decode_set_component(value: &PackageValue) -> Result<PitchClassSet, ComponentError> {
    decode_pitch_class_set_value(value).map_err(component_error)
}

fn decode_series_component(value: &PackageValue) -> Result<OrderedSeries, ComponentError> {
    decode_ordered_series_value(value).map_err(component_error)
}

fn parameter<'a>(
    request: &'a ComponentRequest,
    name: &str,
) -> Result<&'a PackageValue, ComponentError> {
    request
        .parameters
        .get(&key_infallible(name))
        .ok_or_else(|| component_error(format!("missing parameter `{name}`")))
}

fn validate_parameters(
    component: SerialComponent,
    request: &ComponentRequest,
) -> Result<(), ComponentError> {
    let expected: &[&str] = match component {
        SerialComponent::SetClassRelations => &["other"],
        SerialComponent::CombinatorialRelation => &["other", "segment_len"],
        SerialComponent::SetTranspose
        | SerialComponent::SetInvert
        | SerialComponent::SetMultiply
        | SerialComponent::SeriesTranspose
        | SerialComponent::SeriesInvert
        | SerialComponent::SeriesMultiply => &["parameter"],
        SerialComponent::ConstructRhythmTarget => &["durations", "velocities"],
        SerialComponent::ConstructRealizationPlan => &[
            "form",
            "parameter",
            "partitions",
            "registers",
            "source",
            "timing",
        ],
        SerialComponent::ConstructSet
        | SerialComponent::ConstructSeries
        | SerialComponent::NormalForm
        | SerialComponent::PrimeForm
        | SerialComponent::IntervalClassVector
        | SerialComponent::SeriesRetrograde
        | SerialComponent::ConstructPitchTarget
        | SerialComponent::MidiRealizer => &[],
    };
    let actual = request
        .parameters
        .keys()
        .map(StableKey::as_str)
        .collect::<Vec<_>>();
    if actual == expected {
        Ok(())
    } else {
        Err(component_error(format!(
            "{} expects parameters [{}], found [{}]",
            component.name(),
            expected.join(", "),
            actual.join(", ")
        )))
    }
}

fn usize_parameter(request: &ComponentRequest, name: &str) -> Result<usize, ComponentError> {
    match parameter(request, name)? {
        PackageValue::Integer(value) => usize::try_from(*value)
            .map_err(|_| component_error(format!("parameter `{name}` must be nonnegative"))),
        _ => Err(component_error(format!(
            "parameter `{name}` must be an integer"
        ))),
    }
}

fn pitch_parameter(request: &ComponentRequest) -> Result<u8, ComponentError> {
    match parameter(request, "parameter")? {
        PackageValue::Integer(value) => {
            u8::try_from(*value).map_err(|_| component_error("parameter is outside u8"))
        }
        _ => Err(component_error("parameter must be an integer")),
    }
}

fn tagged_record<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a std::collections::BTreeMap<StableKey, PackageValue>, SerialPackageError> {
    let PackageValue::Variant { tag, value } = value else {
        return Err(SerialPackageError::Wire(format!(
            "expected tagged `{expected}` value"
        )));
    };
    if tag.as_str() != expected {
        return Err(SerialPackageError::Wire(format!(
            "expected tag `{expected}`, found `{tag}`"
        )));
    }
    let PackageValue::Record(fields) = value.as_ref() else {
        return Err(SerialPackageError::Wire(format!(
            "tagged `{expected}` value must contain a record"
        )));
    };
    Ok(fields)
}

fn record_field<'a>(
    fields: &'a std::collections::BTreeMap<StableKey, PackageValue>,
    name: &str,
) -> Result<&'a PackageValue, SerialPackageError> {
    fields
        .get(&key_infallible(name))
        .ok_or_else(|| SerialPackageError::Wire(format!("missing field `{name}`")))
}

fn text_value<'a>(value: &'a PackageValue, name: &str) -> Result<&'a str, SerialPackageError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(SerialPackageError::Wire(format!(
            "field `{name}` must be text"
        ))),
    }
}

fn integer_value(value: &PackageValue, name: &str) -> Result<i64, SerialPackageError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => Err(SerialPackageError::Wire(format!(
            "field `{name}` must be an integer"
        ))),
    }
}

fn integer_list(value: &PackageValue, name: &str) -> Result<Vec<i64>, SerialPackageError> {
    let PackageValue::List(values) = value else {
        return Err(SerialPackageError::Wire(format!(
            "field `{name}` must be an integer list"
        )));
    };
    values
        .iter()
        .map(|value| integer_value(value, name))
        .collect()
}

fn usize_list(value: &PackageValue, name: &str) -> Result<Vec<usize>, SerialPackageError> {
    integer_list(value, name)?
        .into_iter()
        .map(|value| {
            usize::try_from(value).map_err(|_| {
                SerialPackageError::Wire(format!(
                    "field `{name}` contains a negative or oversized value"
                ))
            })
        })
        .collect()
}

fn decode_row_form(name: &str, parameter: i64) -> Result<SerialRowForm, SerialPackageError> {
    let parameter = u8::try_from(parameter)
        .map_err(|_| SerialPackageError::Wire("row-form parameter is outside u8".to_owned()))?;
    match name {
        "prime" if parameter == 0 => Ok(SerialRowForm::Prime),
        "transpose" => Ok(SerialRowForm::Transpose(parameter)),
        "invert" => Ok(SerialRowForm::Invert(parameter)),
        "multiply" => Ok(SerialRowForm::Multiply(parameter)),
        "retrograde" if parameter == 0 => Ok(SerialRowForm::Retrograde),
        "prime" | "retrograde" => Err(SerialPackageError::Wire(format!(
            "row form `{name}` requires parameter zero"
        ))),
        _ => Err(SerialPackageError::Wire(format!(
            "unknown row form `{name}`"
        ))),
    }
}

fn integer_list_component(value: &PackageValue, name: &str) -> Result<Vec<i64>, ComponentError> {
    integer_list(value, name).map_err(component_error)
}

fn usize_list_component(value: &PackageValue, name: &str) -> Result<Vec<usize>, ComponentError> {
    usize_list(value, name).map_err(component_error)
}

fn text_component(value: &PackageValue, name: &str) -> Result<String, ComponentError> {
    text_value(value, name)
        .map(str::to_owned)
        .map_err(component_error)
}

fn integer_component(value: &PackageValue, name: &str) -> Result<i64, ComponentError> {
    integer_value(value, name).map_err(component_error)
}

fn record<const N: usize>(fields: [(&str, PackageValue); N]) -> PackageValue {
    PackageValue::Record(
        fields
            .into_iter()
            .map(|(name, value)| (key_infallible(name), value))
            .collect(),
    )
}

#[derive(Clone, Copy)]
struct SetCodec;

impl RegistrationValueCodec for SetCodec {
    type Value = PitchClassSet;
    type Wire = u16;

    fn key(&self) -> StableKey {
        key_infallible("neume.serial.codec.pitch_class_set.v1")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        value.bits()
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        PitchClassSet::from_bits(*wire).map_err(|error| {
            ValueCodecError::new(
                key_infallible("neume.serial.codec.pitch_class_set.invalid_bits"),
                error.to_string(),
            )
        })
    }
}

struct SetRegistration {
    codec: SetCodec,
    requirements: Vec<neume_cat::registration::CheckRequirement>,
    results: Vec<ScopedCheckerResult>,
}

impl SetRegistration {
    fn checked() -> Result<Self, SerialPackageError> {
        let group = Zn::<12>::carrier();
        let sets = (0_u64..4096).map(OnsetSet::<12>::new).collect::<Vec<_>>();
        let mut plan = LawTestPlan::new();
        plan.check_algebraic_fallible(
            key(GROUP_ACTION_CLAIM)?,
            LawTestScope::complete_finite(
                key("neume.serial.check.pitch_class_set.complete")?,
                group.len() + sets.len(),
                group_action_assignment_count(group.len(), sets.len()),
            )
            .map_err(|error| SerialPackageError::Law(error.to_string()))?,
            ExpectedOutcome::Pass,
            || check_group_action_model("PitchClassSet<12>", &group, &sets),
        )
        .map_err(|error| SerialPackageError::Law(error.to_string()))?;
        let report = plan
            .finish()
            .map_err(|error| SerialPackageError::Law(error.to_string()))?;
        Ok(Self {
            codec: SetCodec,
            requirements: report.requirements(),
            results: report.results(),
        })
    }
}

impl CategoricalModelRegistration for SetRegistration {
    type Codec = SetCodec;

    fn declaration(&self) -> ModelDeclaration {
        ModelDeclaration::new(
            key_infallible("neume.theory.cyclic_group_action"),
            key_infallible("neume.model.twelve_pitch_class_sets"),
            CarrierStrategy::CompleteFinite { values: 4096 },
            ValueCodecDeclaration::new(
                self.codec.key(),
                CheckerScope::new(
                    key_infallible("neume.serial.codec.pitch_class_set.fixtures"),
                    CarrierStrategy::Bounded {
                        description:
                            "all 4096 valid masks and two representative out-of-carrier masks"
                                .to_owned(),
                        values: 4098,
                    },
                    4098,
                ),
            ),
        )
        .with_operations(vec![OperationDeclaration::new(
            key_infallible(SET_TRANSPOSE),
            OperationArity::Fixed(2),
        )])
        .with_capabilities(vec![CapabilityDeclaration::supported(key_infallible(
            SET_CAPABILITY,
        ))])
        .with_claims(ModelClaims {
            algebraic: vec![key_infallible(GROUP_ACTION_CLAIM)],
            ..ModelClaims::default()
        })
        .with_required_checks(self.requirements.clone())
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<PitchClassSet, u16> {
        CodecValidationInput::new(
            (0_u16..4096)
                .map(|bits| PitchClassSet::from_bits(bits).expect("low twelve bits are valid"))
                .collect::<Vec<_>>(),
            vec![0x1000, u16::MAX],
        )
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        self.results.clone()
    }
}

#[derive(Clone, Copy)]
struct SeriesCodec;

impl RegistrationValueCodec for SeriesCodec {
    type Value = OrderedSeries;
    type Wire = Vec<i16>;

    fn key(&self) -> StableKey {
        key_infallible("neume.serial.codec.ordered_series.v1")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        value.pitch_classes().into_iter().map(i16::from).collect()
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        let values = wire
            .iter()
            .map(|value| {
                u8::try_from(*value)
                    .ok()
                    .filter(|value| *value < 12)
                    .ok_or_else(|| {
                        ValueCodecError::new(
                            key_infallible("neume.serial.codec.ordered_series.invalid_pitch_class"),
                            format!("series pitch class {value} is outside 0..12"),
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        OrderedSeries::try_new(values).map_err(|error| {
            ValueCodecError::new(
                key_infallible("neume.serial.codec.ordered_series.invalid"),
                error.to_string(),
            )
        })
    }
}

struct SeriesRegistration {
    codec: SeriesCodec,
    requirements: Vec<neume_cat::registration::CheckRequirement>,
    results: Vec<ScopedCheckerResult>,
}

impl SeriesRegistration {
    fn checked() -> Result<Self, SerialPackageError> {
        // The affine/order implementation is const-generic. Certification
        // records the complete smallest nontrivial modulus with two units,
        // both order states, both orientations, and every length-two series.
        // It is deliberately "bounded", not presented as an exhaustive proof
        // of the package's unbounded twelve-class tuple carrier.
        let operations = SerialOp::<3>::carrier();
        let series = (0_u32..3)
            .flat_map(|left| (0_u32..3).map(move |right| Series::<3>::from_values([left, right])))
            .collect::<Vec<_>>();
        let description = format!(
            "complete SerialOp<3> group ({} values) acting on all {} length-two Series<3> values",
            operations.len(),
            series.len()
        );
        let mut plan = LawTestPlan::new();
        plan.check_algebraic_fallible(
            key(GROUP_ACTION_CLAIM)?,
            LawTestScope::bounded(
                key("neume.serial.check.ordered_series.closed_orbit")?,
                description,
                operations.len() + series.len(),
                group_action_assignment_count(operations.len(), series.len()),
            )
            .map_err(|error| SerialPackageError::Law(error.to_string()))?,
            ExpectedOutcome::Pass,
            || check_group_action_model("OrderedSeriesGenericWitness<3>", &operations, &series),
        )
        .map_err(|error| SerialPackageError::Law(error.to_string()))?;
        let report = plan
            .finish()
            .map_err(|error| SerialPackageError::Law(error.to_string()))?;
        Ok(Self {
            codec: SeriesCodec,
            requirements: report.requirements(),
            results: report.results(),
        })
    }
}

impl CategoricalModelRegistration for SeriesRegistration {
    type Codec = SeriesCodec;

    fn declaration(&self) -> ModelDeclaration {
        ModelDeclaration::new(
            key_infallible("neume.theory.affine_serial_group_action"),
            key_infallible("neume.model.twelve_pitch_class_ordered_series"),
            CarrierStrategy::Infinite {
                description: "finite tuples over twelve pitch classes, with unbounded tuple length"
                    .to_owned(),
            },
            ValueCodecDeclaration::new(
                self.codec.key(),
                CheckerScope::new(
                    key_infallible("neume.serial.codec.ordered_series.fixtures"),
                    CarrierStrategy::Bounded {
                        description:
                            "empty, segment, repeated, and aggregate series plus malformed wires"
                                .to_owned(),
                        values: 6,
                    },
                    6,
                ),
            ),
        )
        .with_operations(vec![
            OperationDeclaration::new(
                key_infallible("neume.serial.operation.affine"),
                OperationArity::Fixed(2),
            ),
            OperationDeclaration::new(key_infallible(SERIES_RETROGRADE), OperationArity::Fixed(1)),
        ])
        .with_capabilities(vec![CapabilityDeclaration::supported(key_infallible(
            SERIES_CAPABILITY,
        ))])
        .with_claims(ModelClaims {
            algebraic: vec![key_infallible(GROUP_ACTION_CLAIM)],
            ..ModelClaims::default()
        })
        .with_required_checks(self.requirements.clone())
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<OrderedSeries, Vec<i16>> {
        CodecValidationInput::new(
            vec![
                OrderedSeries::try_new([]).expect("empty series is valid"),
                OrderedSeries::try_new([0, 4, 7]).expect("segment is valid"),
                OrderedSeries::try_new([0, 0, 1]).expect("repeated series is valid"),
                OrderedSeries::try_new(0_u8..12).expect("aggregate row is valid"),
            ],
            vec![vec![-1], vec![12]],
        )
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        self.results.clone()
    }
}

fn certify_set_model()
-> Result<neume_cat::registration::CertifiedModelDeclaration<SetRegistration>, SerialPackageError> {
    certify_model(SetRegistration::checked()?).map_err(certification_error)
}

fn certify_series_model() -> Result<
    neume_cat::registration::CertifiedModelDeclaration<SeriesRegistration>,
    SerialPackageError,
> {
    certify_model(SeriesRegistration::checked()?).map_err(certification_error)
}

fn certification_error(
    failure: neume_cat::registration::CertificationFailure,
) -> SerialPackageError {
    let detail = failure
        .diagnostics()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    drop(failure);
    SerialPackageError::Certification(detail)
}

const fn group_action_assignment_count(group: usize, space: usize) -> usize {
    group * group * group + 4 * group + space + space * group * group
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn bundled_contract_has_a_complete_review_record() {
        serial_package_contract()
            .unwrap()
            .review_record()
            .expect("serial review record is complete");
    }
}
