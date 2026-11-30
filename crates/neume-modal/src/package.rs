//! Installable directional modal package and exact compile-time codecs.

use std::collections::BTreeMap;

use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentParameter,
    ComponentRequest, Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility,
    ModelingLimit, ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview,
    PackageValue, PackageVersion, ParameterValueKind, Provenance, SourceReference, StableKey,
    TerminologyNote, Vocabulary,
};

use crate::{
    MelodicDirection, MelodicPosition, MelodicRoute, ModalGesturePolicy, ModalRealizationPlan,
    MovementKind, RouteMovement, pedagogical_yaman, pedagogical_yaman_opening,
};

/// Canonical directional modal package id.
pub const MODAL_PACKAGE_ID: &str = "org.neume.theory.directional_modal";
/// Current directional modal package version.
pub const MODAL_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);
/// Checked target plan sort consumed by the application boundary.
pub const MODAL_REALIZATION_PLAN_SORT: &str = "neume.modal.sort.realization_plan";

const SORT_FRAMEWORK: &str = "neume.modal.sort.directional_framework";
const SORT_POSITION: &str = "neume.modal.sort.melodic_position";
const SORT_MOVEMENT: &str = "neume.modal.sort.route_movement";
const SORT_ROUTE: &str = "neume.modal.sort.melodic_route";
const SORT_EVENTS: &str = "neume.modal.sort.midi_events";

const CONSTRUCT_FRAMEWORK: &str = "neume.modal.constructor.pedagogical_yaman";
const CONSTRUCT_OPENING: &str = "neume.modal.constructor.yaman_opening";
const CONSTRUCT_POSITION: &str = "neume.modal.constructor.position";
const CONSTRUCT_MOVEMENT: &str = "neume.modal.constructor.movement";
const CONSTRUCT_ROUTE: &str = "neume.modal.constructor.route";
const TRANSFORM_TARGET: &str = "neume.modal.transform.target_fixed_midi";
const REALIZE_MIDI: &str = "neume.modal.realizer.fixed_midi";

const FRAMEWORK_TAG: &str = "neume.modal.value.directional_framework";
const POSITION_TAG: &str = "neume.modal.value.melodic_position";
const MOVEMENT_TAG: &str = "neume.modal.value.route_movement";
const ROUTE_TAG: &str = "neume.modal.value.melodic_route";
const PLAN_TAG: &str = "neume.modal.value.realization_plan";

/// Modal package construction or wire failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModalPackageError {
    /// A stable package identity was malformed.
    #[error("invalid directional modal package identity: {0}")]
    Identity(String),
    /// A package value failed exact decoding.
    #[error("invalid directional modal package value: {0}")]
    Wire(String),
}

/// Build the composer-facing package contract.
pub fn modal_package_contract() -> Result<PackageContract, ModalPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(MODAL_PACKAGE_ID).map_err(identity_error)?,
        MODAL_PACKAGE_VERSION,
        "Direction-sensitive melodic frameworks, register-aware routes, gestures, cadences, and explicit target approximation.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_FRAMEWORK,
                "A named directional carrier with poles, gestures, register bands, cadence conditions, and tuning identity.",
            ),
            (
                SORT_POSITION,
                "One ambient tuning degree paired with a signed register.",
            ),
            (
                SORT_MOVEMENT,
                "One named approach, dwell, traversal, gesture, or cadence with explicit positions.",
            ),
            (
                SORT_ROUTE,
                "A nonempty ordered route that retains movement boundaries.",
            ),
            (
                MODAL_REALIZATION_PLAN_SORT,
                "A checked framework and route bound to explicit pitch, timing, velocity, tuning, ornament, and gesture policies.",
            ),
            (
                SORT_EVENTS,
                "Concrete MIDI events with modal and approximation evidence.",
            ),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, ModalPackageError>>()?,
    };
    contract.constructors.extend([
        component(
            CONSTRUCT_FRAMEWORK,
            ComponentKind::Constructor,
            None,
            SORT_FRAMEWORK,
            "Construct the cited pedagogical Yaman directional framework.",
        )?,
        component(
            CONSTRUCT_OPENING,
            ComponentKind::Constructor,
            Some(SORT_FRAMEWORK),
            SORT_ROUTE,
            "Construct the cited opening route without erasing gesture or cadence boundaries.",
        )?,
        component(
            CONSTRUCT_POSITION,
            ComponentKind::Constructor,
            None,
            SORT_POSITION,
            "Construct one register-aware position.",
        )?,
        component(
            CONSTRUCT_MOVEMENT,
            ComponentKind::Constructor,
            None,
            SORT_MOVEMENT,
            "Construct one high-level route movement.",
        )?,
        component(
            CONSTRUCT_ROUTE,
            ComponentKind::Constructor,
            None,
            SORT_ROUTE,
            "Construct a named ordered melodic route.",
        )?,
    ]);
    contract.typed_transforms.push(component(
        TRANSFORM_TARGET,
        ComponentKind::TypedTransform,
        Some(SORT_ROUTE),
        MODAL_REALIZATION_PLAN_SORT,
        "Validate a route against its framework and bind explicit fixed-MIDI target policies.",
    )?);
    contract.realizers.push(component(
        REALIZE_MIDI,
        ComponentKind::Realizer,
        Some(MODAL_REALIZATION_PLAN_SORT),
        SORT_EVENTS,
        "Realize fixed MIDI through the selected equal-step and gesture approximation policies.",
    )?);
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "The built-in Yaman framework is a finite pedagogical model, not an authoritative raga grammar, intonation standard, or style generator."
                .to_owned(),
        ],
        sources: crate::YAMAN_SOURCES
            .iter()
            .enumerate()
            .map(|(index, (citation, locator))| {
                Ok(SourceReference {
                    key: key(&format!("neume.modal.source.yaman.{index}"))?,
                    citation: (*citation).to_owned(),
                    locator: Some((*locator).to_owned()),
                })
            })
            .collect::<Result<Vec<_>, ModalPackageError>>()?,
    };
    contract.documentation = Documentation {
        overview: "Directional carriers, approaches, poles, gestures, registers, and cadences remain structural until an explicit target policy is selected.".to_owned(),
        tutorials: vec!["book/src/tutorials/15-directional-yaman/index.md".to_owned()],
        reference: vec![
            "crates/neume-modal/src/model.rs".to_owned(),
            "crates/neume-modal/src/realize.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        ModelingLimit {
            key: key("neume.modal.limit.pedagogical_yaman")?,
            description: "The bundled framework is a cited teaching example and does not certify idiomatic performance.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.modal.limit.equal_step_midi")?,
            description: "Fixed MIDI is a named approximation of the 22-step coordinate carrier; exact tuning identity remains in provenance.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.modal.limit.gesture_target")?,
            description: "Continuous gesture intent may be discarded only by an explicitly selected approximation policy.".to_owned(),
        },
    ];
    contract.review = Some(PackageReview {
        model_scope: "The finite cited Yaman teaching framework, its direction-sensitive route carrier, and the package's explicit equal-step MIDI approximation policy.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "Yaman".to_owned(),
                usage: "The name of the specific cited pedagogical framework encoded by this package, not a complete or authoritative raga grammar.".to_owned(),
            },
            TerminologyNote {
                term: "22-step coordinate".to_owned(),
                usage: "The package's structural coordinate for direction, register, and tuning identity; fixed MIDI output is an explicitly named approximation.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct practitioner or community consultation is represented by this review. The built-in model remains limited to its cited teaching sources and correction process.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-modal/tests/modal_package.rs".to_owned(),
            "book/src/tutorials/15-directional-yaman/index.md".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep citations, terminology, scope checks, approximation evidence, limits, and fixtures aligned; evaluate corrections; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, and executable witnesses together after review under PACKAGE_REVIEW.md.".to_owned(),
        removal: "Remove the package from the bundled assembly when material harm, unsupported claims, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

/// Build the complete installable package definition.
pub fn modal_package_definition() -> Result<PackageDefinition, ModalPackageError> {
    Ok(PackageDefinition::new(modal_package_contract()?)
        .with_component(ModalComponent::Framework)
        .with_component(ModalComponent::Opening)
        .with_component(ModalComponent::Position)
        .with_component(ModalComponent::Movement)
        .with_component(ModalComponent::Route)
        .with_component(ModalComponent::Target)
        .with_component(ModalComponent::Midi))
}

/// Encode one checked modal target plan.
#[must_use]
pub fn encode_modal_realization_plan(plan: &ModalRealizationPlan) -> PackageValue {
    variant(
        PLAN_TAG,
        record([
            ("framework", encode_framework(plan.framework())),
            ("route", encode_route(plan.route())),
            (
                "base_midi",
                PackageValue::Integer(i64::from(plan.base_midi())),
            ),
            ("step_ticks", PackageValue::Integer(plan.step_ticks())),
            (
                "velocity",
                PackageValue::Integer(i64::from(plan.velocity())),
            ),
            (
                "gesture_policy",
                PackageValue::Text(plan.gesture_policy().as_str().to_owned()),
            ),
        ]),
    )
}

/// Decode and revalidate one modal target plan.
pub fn decode_modal_realization_plan(
    value: &PackageValue,
) -> Result<ModalRealizationPlan, ModalPackageError> {
    decode_plan(value).map_err(|error| ModalPackageError::Wire(error.detail))
}

#[derive(Clone, Copy)]
enum ModalComponent {
    Framework,
    Opening,
    Position,
    Movement,
    Route,
    Target,
    Midi,
}

impl ModalComponent {
    const fn name(self) -> &'static str {
        match self {
            Self::Framework => CONSTRUCT_FRAMEWORK,
            Self::Opening => CONSTRUCT_OPENING,
            Self::Position => CONSTRUCT_POSITION,
            Self::Movement => CONSTRUCT_MOVEMENT,
            Self::Route => CONSTRUCT_ROUTE,
            Self::Target => TRANSFORM_TARGET,
            Self::Midi => REALIZE_MIDI,
        }
    }
}

impl ComponentImplementation for ModalComponent {
    fn key(&self) -> StableKey {
        key_infallible(self.name())
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        validate_parameters(*self, request)?;
        match self {
            Self::Framework => pedagogical_yaman()
                .map(|framework| encode_framework(&framework))
                .map_err(component_error),
            Self::Opening => {
                decode_framework(&request.input)?;
                pedagogical_yaman_opening()
                    .map(|route| encode_route(&route))
                    .map_err(component_error)
            }
            Self::Position => {
                let degree = u32_value(&request.input, "degree")?;
                let register = i16_value(parameter(request, "register")?, "register")?;
                Ok(encode_position(MelodicPosition::new(degree, register)))
            }
            Self::Movement => decode_position_list(&request.input).and_then(|positions| {
                let label = text(parameter(request, "label")?, "label")?;
                let kind_name = text(parameter(request, "kind")?, "kind")?;
                let reference = text(parameter(request, "reference")?, "reference")?;
                let direction = text(parameter(request, "direction")?, "direction")?;
                let register = text(parameter(request, "register_band")?, "register_band")?;
                let kind = decode_kind(kind_name, reference, direction)?;
                let mut movement =
                    RouteMovement::new(label, kind, positions).map_err(component_error)?;
                if !register.is_empty() {
                    movement = movement.in_register(register);
                }
                Ok(encode_movement(&movement))
            }),
            Self::Route => decode_movement_list(&request.input).and_then(|movements| {
                MelodicRoute::new(text(parameter(request, "name")?, "name")?, movements)
                    .map(|route| encode_route(&route))
                    .map_err(component_error)
            }),
            Self::Target => {
                let route = decode_route_value(&request.input)?;
                let framework = decode_framework(parameter(request, "framework")?)?;
                let policy = match text(parameter(request, "gesture_policy")?, "gesture_policy")? {
                    "reject_continuous" => ModalGesturePolicy::RejectContinuous,
                    "discrete_positions" => ModalGesturePolicy::DiscretePositions,
                    other => {
                        return Err(component_error(format!(
                            "unknown modal gesture policy `{other}`"
                        )));
                    }
                };
                ModalRealizationPlan::new(
                    framework,
                    route,
                    u8_value(parameter(request, "base_midi")?, "base_midi")?,
                    integer(parameter(request, "step_ticks")?, "step_ticks")?,
                    u8_value(parameter(request, "velocity")?, "velocity")?,
                    policy,
                )
                .map(|plan| encode_modal_realization_plan(&plan))
                .map_err(component_error)
            }
            Self::Midi => {
                decode_plan(&request.input).map(|plan| encode_modal_realization_plan(&plan))
            }
        }
    }
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, ModalPackageError> {
    let mut component = ComponentContract::new(
        key(name)?,
        kind,
        summary,
        input.map_or_else(
            || format!("Constructs directional modal material of sort `{output}`."),
            |input| format!("Applies to `{input}` and produces `{output}`."),
        ),
        "Supply valid framework-owned names, register-aware positions, and an explicit target approximation policy.",
    )
    .with_output_sort(key(output)?)
    .with_parameters(component_parameters(name)?);
    if let Some(input) = input {
        component = component.with_input_sort(key(input)?);
    }
    Ok(component)
}

fn component_parameters(name: &str) -> Result<Vec<ComponentParameter>, ModalPackageError> {
    let required = |name: &str, kind: ParameterValueKind, summary: &str| {
        Ok(ComponentParameter::required(key(name)?, kind, summary))
    };
    match name {
        CONSTRUCT_POSITION => Ok(vec![required(
            "register",
            ParameterValueKind::Integer,
            "Signed period displacement.",
        )?]),
        CONSTRUCT_MOVEMENT => Ok(vec![
            required(
                "direction",
                ParameterValueKind::Text,
                "ascending, descending, or empty.",
            )?,
            required(
                "kind",
                ParameterValueKind::Text,
                "establish, approach, dwell, traverse, gesture, or cadence.",
            )?,
            required("label", ParameterValueKind::Text, "Stable movement label.")?,
            required(
                "reference",
                ParameterValueKind::Text,
                "Pole, gesture, cadence, or empty.",
            )?,
            required(
                "register_band",
                ParameterValueKind::Text,
                "Named register band or empty.",
            )?,
        ]),
        CONSTRUCT_ROUTE => Ok(vec![required(
            "name",
            ParameterValueKind::Text,
            "Stable route identity.",
        )?]),
        TRANSFORM_TARGET => Ok(vec![
            required(
                "base_midi",
                ParameterValueKind::Integer,
                "MIDI note for degree zero in register zero.",
            )?,
            required(
                "framework",
                ParameterValueKind::Sort(key(SORT_FRAMEWORK)?),
                "Directional framework used for validation.",
            )?,
            required(
                "gesture_policy",
                ParameterValueKind::Text,
                "reject_continuous or discrete_positions.",
            )?,
            required(
                "step_ticks",
                ParameterValueKind::Integer,
                "Positive spacing and duration per authored position.",
            )?,
            required(
                "velocity",
                ParameterValueKind::Integer,
                "Nonzero MIDI velocity.",
            )?,
        ]),
        CONSTRUCT_FRAMEWORK | CONSTRUCT_OPENING | REALIZE_MIDI => Ok(Vec::new()),
        _ => Err(ModalPackageError::Identity(format!(
            "component metadata missing for `{name}`"
        ))),
    }
}

fn encode_framework(framework: &crate::DirectionalFramework<22>) -> PackageValue {
    variant(
        FRAMEWORK_TAG,
        record([
            ("name", PackageValue::Text(framework.name().to_owned())),
            (
                "tuning_reference",
                PackageValue::Text(framework.tuning_reference().to_owned()),
            ),
        ]),
    )
}

fn decode_framework(
    value: &PackageValue,
) -> Result<crate::DirectionalFramework<22>, ComponentError> {
    let fields = tagged_record(value, FRAMEWORK_TAG)?;
    let expected = pedagogical_yaman().map_err(component_error)?;
    let name = text(field(fields, "name")?, "framework name")?;
    let tuning = text(field(fields, "tuning_reference")?, "tuning reference")?;
    if name != expected.name() || tuning != expected.tuning_reference() {
        return Err(component_error(
            "unknown or altered directional framework identity",
        ));
    }
    Ok(expected)
}

fn encode_position(position: MelodicPosition) -> PackageValue {
    variant(
        POSITION_TAG,
        record([
            ("degree", PackageValue::Integer(i64::from(position.degree))),
            (
                "register",
                PackageValue::Integer(i64::from(position.register)),
            ),
        ]),
    )
}

fn decode_position(value: &PackageValue) -> Result<MelodicPosition, ComponentError> {
    let fields = tagged_record(value, POSITION_TAG)?;
    Ok(MelodicPosition::new(
        u32_value(field(fields, "degree")?, "degree")?,
        i16_value(field(fields, "register")?, "register")?,
    ))
}

fn encode_movement(movement: &RouteMovement) -> PackageValue {
    let (kind, reference, direction) = encode_kind(&movement.kind);
    variant(
        MOVEMENT_TAG,
        record([
            ("label", PackageValue::Text(movement.label.clone())),
            ("kind", PackageValue::Text(kind.to_owned())),
            (
                "reference",
                PackageValue::Text(reference.unwrap_or_default().to_owned()),
            ),
            (
                "direction",
                PackageValue::Text(direction.unwrap_or_default().to_owned()),
            ),
            (
                "register_band",
                PackageValue::Text(movement.register_band.clone().unwrap_or_default()),
            ),
            (
                "positions",
                PackageValue::List(
                    movement
                        .positions
                        .iter()
                        .copied()
                        .map(encode_position)
                        .collect(),
                ),
            ),
        ]),
    )
}

fn decode_movement(value: &PackageValue) -> Result<RouteMovement, ComponentError> {
    let fields = tagged_record(value, MOVEMENT_TAG)?;
    let kind = decode_kind(
        text(field(fields, "kind")?, "kind")?,
        text(field(fields, "reference")?, "reference")?,
        text(field(fields, "direction")?, "direction")?,
    )?;
    let mut movement = RouteMovement::new(
        text(field(fields, "label")?, "label")?,
        kind,
        decode_position_list(field(fields, "positions")?)?,
    )
    .map_err(component_error)?;
    let register = text(field(fields, "register_band")?, "register_band")?;
    if !register.is_empty() {
        movement = movement.in_register(register);
    }
    Ok(movement)
}

fn encode_route(route: &MelodicRoute) -> PackageValue {
    variant(
        ROUTE_TAG,
        record([
            ("name", PackageValue::Text(route.name.clone())),
            (
                "movements",
                PackageValue::List(route.movements.iter().map(encode_movement).collect()),
            ),
        ]),
    )
}

fn decode_route_value(value: &PackageValue) -> Result<MelodicRoute, ComponentError> {
    let fields = tagged_record(value, ROUTE_TAG)?;
    MelodicRoute::new(
        text(field(fields, "name")?, "route name")?,
        decode_movement_list(field(fields, "movements")?)?,
    )
    .map_err(component_error)
}

fn decode_plan(value: &PackageValue) -> Result<ModalRealizationPlan, ComponentError> {
    let fields = tagged_record(value, PLAN_TAG)?;
    let policy = match text(field(fields, "gesture_policy")?, "gesture policy")? {
        "reject_continuous" => ModalGesturePolicy::RejectContinuous,
        "discrete_positions" => ModalGesturePolicy::DiscretePositions,
        other => return Err(component_error(format!("unknown gesture policy `{other}`"))),
    };
    ModalRealizationPlan::new(
        decode_framework(field(fields, "framework")?)?,
        decode_route_value(field(fields, "route")?)?,
        u8_value(field(fields, "base_midi")?, "base_midi")?,
        integer(field(fields, "step_ticks")?, "step_ticks")?,
        u8_value(field(fields, "velocity")?, "velocity")?,
        policy,
    )
    .map_err(component_error)
}

fn encode_kind(kind: &MovementKind) -> (&'static str, Option<&str>, Option<&'static str>) {
    match kind {
        MovementKind::Establish { pole } => ("establish", Some(pole), None),
        MovementKind::Approach { pole } => ("approach", Some(pole), None),
        MovementKind::Dwell { pole } => ("dwell", Some(pole), None),
        MovementKind::Traverse { direction } => (
            "traverse",
            None,
            Some(match direction {
                MelodicDirection::Ascending => "ascending",
                MelodicDirection::Descending => "descending",
            }),
        ),
        MovementKind::Gesture { gesture } => ("gesture", Some(gesture), None),
        MovementKind::Cadence { cadence } => ("cadence", Some(cadence), None),
    }
}

fn decode_kind(
    kind: &str,
    reference: &str,
    direction: &str,
) -> Result<MovementKind, ComponentError> {
    let required = || {
        (!reference.is_empty())
            .then(|| reference.to_owned())
            .ok_or_else(|| component_error(format!("movement kind `{kind}` requires reference")))
    };
    match kind {
        "establish" => Ok(MovementKind::Establish { pole: required()? }),
        "approach" => Ok(MovementKind::Approach { pole: required()? }),
        "dwell" => Ok(MovementKind::Dwell { pole: required()? }),
        "gesture" => Ok(MovementKind::Gesture {
            gesture: required()?,
        }),
        "cadence" => Ok(MovementKind::Cadence {
            cadence: required()?,
        }),
        "traverse" => Ok(MovementKind::Traverse {
            direction: match direction {
                "ascending" => MelodicDirection::Ascending,
                "descending" => MelodicDirection::Descending,
                _ => return Err(component_error("traverse requires ascending or descending")),
            },
        }),
        _ => Err(component_error(format!("unknown movement kind `{kind}`"))),
    }
}

fn decode_position_list(value: &PackageValue) -> Result<Vec<MelodicPosition>, ComponentError> {
    list(value, "position list")?
        .iter()
        .map(decode_position)
        .collect()
}

fn decode_movement_list(value: &PackageValue) -> Result<Vec<RouteMovement>, ComponentError> {
    list(value, "movement list")?
        .iter()
        .map(decode_movement)
        .collect()
}

fn list<'a>(value: &'a PackageValue, name: &str) -> Result<&'a [PackageValue], ComponentError> {
    match value {
        PackageValue::List(values) => Ok(values),
        _ => Err(component_error(format!("{name} must be a list"))),
    }
}

fn tagged_record<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a BTreeMap<StableKey, PackageValue>, ComponentError> {
    let PackageValue::Variant { tag, value } = value else {
        return Err(component_error(format!(
            "expected tagged `{expected}` value"
        )));
    };
    if tag.as_str() != expected {
        return Err(component_error(format!(
            "expected tag `{expected}`, found `{tag}`"
        )));
    }
    match value.as_ref() {
        PackageValue::Record(fields) => Ok(fields),
        _ => Err(component_error(format!(
            "`{expected}` must contain a record"
        ))),
    }
}

fn field<'a>(
    fields: &'a BTreeMap<StableKey, PackageValue>,
    name: &str,
) -> Result<&'a PackageValue, ComponentError> {
    fields
        .get(&key_infallible(name))
        .ok_or_else(|| component_error(format!("missing field `{name}`")))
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

fn integer(value: &PackageValue, name: &str) -> Result<i64, ComponentError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => Err(component_error(format!("{name} must be an integer"))),
    }
}

fn u8_value(value: &PackageValue, name: &str) -> Result<u8, ComponentError> {
    u8::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u8")))
}

fn u32_value(value: &PackageValue, name: &str) -> Result<u32, ComponentError> {
    u32::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u32")))
}

fn i16_value(value: &PackageValue, name: &str) -> Result<i16, ComponentError> {
    i16::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside i16")))
}

fn text<'a>(value: &'a PackageValue, name: &str) -> Result<&'a str, ComponentError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(component_error(format!("{name} must be text"))),
    }
}

fn validate_parameters(
    component: ModalComponent,
    request: &ComponentRequest,
) -> Result<(), ComponentError> {
    let expected: &[&str] = match component {
        ModalComponent::Framework | ModalComponent::Opening | ModalComponent::Midi => &[],
        ModalComponent::Position => &["register"],
        ModalComponent::Movement => &["direction", "kind", "label", "reference", "register_band"],
        ModalComponent::Route => &["name"],
        ModalComponent::Target => &[
            "base_midi",
            "framework",
            "gesture_policy",
            "step_ticks",
            "velocity",
        ],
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

fn record<const N: usize>(fields: [(&str, PackageValue); N]) -> PackageValue {
    PackageValue::Record(
        fields
            .into_iter()
            .map(|(name, value)| (key_infallible(name), value))
            .collect(),
    )
}

fn variant(tag: &str, value: PackageValue) -> PackageValue {
    PackageValue::Variant {
        tag: key_infallible(tag),
        value: Box::new(value),
    }
}

fn key(value: &str) -> Result<StableKey, ModalPackageError> {
    StableKey::new(value).map_err(identity_error)
}

fn key_infallible(value: &str) -> StableKey {
    StableKey::new(value).expect("built-in modal key is valid")
}

fn identity_error(error: impl ToString) -> ModalPackageError {
    let detail = error.to_string();
    drop(error);
    ModalPackageError::Identity(detail)
}

fn component_error(error: impl ToString) -> ComponentError {
    let detail = error.to_string();
    drop(error);
    ComponentError::new(
        key_infallible("neume.modal.diagnostic.invalid_request"),
        detail,
    )
}

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn bundled_contract_has_a_complete_review_record() {
        modal_package_contract()
            .unwrap()
            .review_record()
            .expect("modal review record is complete");
    }
}
