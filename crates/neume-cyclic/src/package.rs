//! Installable cyclic ensemble package and exact structural codecs.

use std::collections::BTreeMap;

use neume_cat::instances::ensemble_operad::{EnsembleOp, RoleBranch};
use neume_core::{CycleForm, MidiEvent, Pattern, StrokeClass};
use neume_hierarchy::FreeHierarchy;
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentParameter,
    ComponentRequest, Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility,
    ModelingLimit, ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview,
    PackageValue, PackageVersion, ParameterValueKind, Provenance, SourceReference, StableKey,
    TerminologyNote, Vocabulary,
};

use crate::{
    BoundaryStroke, ComplementaryRole, CycleHierarchy, CycleSection, CyclicEnsemblePlan,
    DensityLevel,
};

/// Canonical package identity.
pub const CYCLIC_PACKAGE_ID: &str = "org.neume.structure.cyclic_interlocking";
/// Current prerelease package-contract version.
pub const CYCLIC_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);
/// Plan sort consumed by the application realization boundary.
pub const CYCLIC_PLAN_SORT: &str = "neume.cyclic.sort.ensemble_plan";

const SORT_CYCLE: &str = "neume.cyclic.sort.pointed_cycle";
const SORT_DENSITY: &str = "neume.cyclic.sort.density_level";
const SORT_SECTION: &str = "neume.cyclic.sort.cycle_section";
const SORT_FORM: &str = "neume.cyclic.sort.cycle_hierarchy";
const SORT_ROLE_TREE: &str = "neume.cyclic.sort.ensemble_role_tree";
const SORT_ROLE: &str = "neume.cyclic.sort.complementary_role";
const SORT_BOUNDARY_STROKE: &str = "neume.cyclic.sort.boundary_stroke";
const SORT_BOUNDARY: &str = "neume.cyclic.sort.boundary_plan";
const SORT_SOURCE_EVENT: &str = "neume.cyclic.sort.source_event";
const SORT_CAPABILITIES: &str = "neume.cyclic.sort.ensemble_capabilities";
const SORT_RESULT: &str = "neume.cyclic.sort.realized_ensemble";
const SORT_TRANSITION: &str = "neume.cyclic.sort.structural_transition";
const SORT_TRANSITION_EVIDENCE: &str = "neume.cyclic.sort.transition_evidence";

const CYCLE: &str = "neume.cyclic.constructor.pointed_cycle";
const DENSITY: &str = "neume.cyclic.constructor.density_level";
const SECTION: &str = "neume.cyclic.constructor.cycle_section";
const HIERARCHY: &str = "neume.cyclic.constructor.cycle_hierarchy";
const ROLE_TREE: &str = "neume.cyclic.constructor.role_tree";
const ROLE: &str = "neume.cyclic.constructor.complementary_role";
const BOUNDARY_STROKE: &str = "neume.cyclic.constructor.boundary_stroke";
const BOUNDARY: &str = "neume.cyclic.constructor.boundary_plan";
const SOURCE_EVENT: &str = "neume.cyclic.constructor.source_event";
const CAPABILITIES: &str = "neume.cyclic.constructor.ensemble_capabilities";
const PLAN: &str = "neume.cyclic.constructor.ensemble_plan";
const TRANSITION: &str = "neume.cyclic.constructor.structural_transition";
const DENSITY_TRANSFORM: &str = "neume.cyclic.transform.density_within_cycle";
const SPLIT_TRANSFORM: &str = "neume.cyclic.transform.split_roles";
const ANALYZE: &str = "neume.cyclic.analysis.boundary_and_density";
const TRANSITION_ANALYSIS: &str = "neume.cyclic.analysis.transition_evidence";
const COMPLEMENTARITY: &str = "neume.cyclic.constraint.complementarity";
const TRANSITION_ALIGNMENT: &str = "neume.cyclic.constraint.transition_alignment";
const POLICY: &str = "neume.cyclic.policy.global_role_assignment";
const REALIZER: &str = "neume.cyclic.realizer.ensemble";
const DIAGNOSTIC: &str = "neume.cyclic.diagnostic.plan";

const CYCLE_TAG: &str = "neume.cyclic.value.pointed_cycle";
const DENSITY_TAG: &str = "neume.cyclic.value.density_level";
const SECTION_TAG: &str = "neume.cyclic.value.cycle_section";
const HIERARCHY_TAG: &str = "neume.cyclic.value.cycle_hierarchy";
const ROLE_TREE_TAG: &str = "neume.cyclic.value.role_tree";
const ROLE_TAG: &str = "neume.cyclic.value.complementary_role";
const BOUNDARY_STROKE_TAG: &str = "neume.cyclic.value.boundary_stroke";
const BOUNDARY_TAG: &str = "neume.cyclic.value.boundary_plan";
const SOURCE_EVENT_TAG: &str = "neume.cyclic.value.source_event";
const CAPABILITIES_TAG: &str = "neume.cyclic.value.ensemble_capabilities";
const PLAN_TAG: &str = "neume.cyclic.value.ensemble_plan";
const TRANSITION_TAG: &str = "neume.cyclic.value.structural_transition";

/// A checked cyclic plan plus explicit ensemble capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct CyclicPackagePlan {
    ensemble: CyclicEnsemblePlan,
    maximum_parts: u32,
}

impl CyclicPackagePlan {
    /// Checked cyclic ensemble.
    #[must_use]
    pub const fn ensemble(&self) -> &CyclicEnsemblePlan {
        &self.ensemble
    }

    /// Maximum simultaneous ensemble parts selected by the source.
    #[must_use]
    pub const fn maximum_parts(&self) -> u32 {
        self.maximum_parts
    }
}

/// Package-contract construction or exact codec failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CyclicPackageError {
    /// A stable package identity was malformed.
    #[error("invalid cyclic package identity: {0}")]
    Identity(String),
    /// A package value failed exact decoding.
    #[error("invalid cyclic package value: {0}")]
    Wire(String),
}

/// Build the structural contract with explicit research and model boundaries.
pub fn cyclic_package_contract() -> Result<PackageContract, CyclicPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(CYCLIC_PACKAGE_ID).map_err(identity_error)?,
        CYCLIC_PACKAGE_VERSION,
        "Pointed cycle hierarchy, complementary ensemble roles, density levels, and global role-aware realization without chordal assumptions.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_CYCLE,
                "A finite grouped pulse ring with one marked phase.",
            ),
            (
                SORT_DENSITY,
                "A named positive rational fixed-cycle density.",
            ),
            (
                SORT_SECTION,
                "A named run of complete cycles at one density.",
            ),
            (
                SORT_FORM,
                "A free hierarchy whose leaves are complete-cycle sections.",
            ),
            (
                SORT_ROLE_TREE,
                "A nested operation in the existing ensemble operad.",
            ),
            (SORT_ROLE, "One complementary phase-owning leaf role."),
            (SORT_BOUNDARY_STROKE, "One levelled cycle punctuation role."),
            (SORT_BOUNDARY, "An ordered boundary punctuation plan."),
            (SORT_SOURCE_EVENT, "One authored event in the source cycle."),
            (
                SORT_CAPABILITIES,
                "Explicit ensemble capacity for global role assignment.",
            ),
            (
                CYCLIC_PLAN_SORT,
                "A checked cyclic ensemble and target capability plan.",
            ),
            (SORT_RESULT, "A globally selected concrete cyclic ensemble."),
            (
                SORT_TRANSITION,
                "A coordinated structural transition value.",
            ),
            (
                SORT_TRANSITION_EVIDENCE,
                "Certified coordinated transition evidence.",
            ),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, CyclicPackageError>>()?,
    };
    contract.constructors = [
        (CYCLE, SORT_CYCLE, "Construct a grouped pointed cycle."),
        (
            DENSITY,
            SORT_DENSITY,
            "Construct an exact rational density.",
        ),
        (
            SECTION,
            SORT_SECTION,
            "Construct one complete-cycle section.",
        ),
        (
            HIERARCHY,
            SORT_FORM,
            "Close sections under the existing free hierarchy.",
        ),
        (
            ROLE_TREE,
            SORT_ROLE_TREE,
            "Construct a named ensemble-operad role tree.",
        ),
        (ROLE, SORT_ROLE, "Construct one complementary phase role."),
        (
            BOUNDARY_STROKE,
            SORT_BOUNDARY_STROKE,
            "Construct one punctuation role.",
        ),
        (
            BOUNDARY,
            SORT_BOUNDARY,
            "Construct an ordered boundary plan.",
        ),
        (
            SOURCE_EVENT,
            SORT_SOURCE_EVENT,
            "Construct one source-cycle event.",
        ),
        (
            CAPABILITIES,
            SORT_CAPABILITIES,
            "Declare global ensemble capacity.",
        ),
        (
            PLAN,
            CYCLIC_PLAN_SORT,
            "Validate the complete cyclic ensemble plan.",
        ),
        (
            TRANSITION,
            SORT_TRANSITION,
            "Retain a package-owned coordinated transition payload.",
        ),
    ]
    .into_iter()
    .map(|(name, output, summary)| {
        component(name, ComponentKind::Constructor, None, output, summary)
    })
    .collect::<Result<Vec<_>, _>>()?;
    contract.typed_transforms = [
        (
            DENSITY_TRANSFORM,
            "Certify the plan's existing fixed-cycle density action.",
        ),
        (
            SPLIT_TRANSFORM,
            "Certify complementary derivation through the existing role scheme.",
        ),
    ]
    .into_iter()
    .map(|(name, summary)| {
        component(
            name,
            ComponentKind::TypedTransform,
            Some(CYCLIC_PLAN_SORT),
            CYCLIC_PLAN_SORT,
            summary,
        )
    })
    .collect::<Result<Vec<_>, _>>()?;
    contract.analyses = vec![
        component(
            ANALYZE,
            ComponentKind::Analysis,
            Some(CYCLIC_PLAN_SORT),
            SORT_BOUNDARY,
            "Report cycle, hierarchy, density, phase ownership, and punctuation evidence.",
        )?,
        component(
            TRANSITION_ANALYSIS,
            ComponentKind::Analysis,
            Some(SORT_TRANSITION),
            SORT_TRANSITION_EVIDENCE,
            "Retain coordinated transition identity and evidence.",
        )?,
    ];
    contract.constraints = vec![
        component(
            COMPLEMENTARITY,
            ComponentKind::Constraint,
            Some(CYCLIC_PLAN_SORT),
            CYCLIC_PLAN_SORT,
            "Require disjoint complete phase ownership.",
        )?,
        component(
            TRANSITION_ALIGNMENT,
            ComponentKind::Constraint,
            Some(SORT_TRANSITION),
            SORT_TRANSITION,
            "Retain the existing coordinated-transition validation seam.",
        )?,
    ];
    contract.policies = vec![component(
        POLICY,
        ComponentKind::Policy,
        Some(CYCLIC_PLAN_SORT),
        SORT_RESULT,
        "Select all complementary and punctuation roles together.",
    )?];
    contract.realizers = vec![component(
        REALIZER,
        ComponentKind::Realizer,
        Some(CYCLIC_PLAN_SORT),
        SORT_RESULT,
        "Invoke the existing global cyclic realization engine.",
    )?];
    contract.diagnostics = vec![component(
        DIAGNOSTIC,
        ComponentKind::Diagnostic,
        Some(CYCLIC_PLAN_SORT),
        CYCLIC_PLAN_SORT,
        "Name phase, role, boundary, hierarchy, and capability failures.",
    )?];
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "Pointed cycles, density strata, hierarchy, and complementary allocation are reusable relational ideas, not authentication of any tradition."
                .to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.cyclic.source.sumarsam_temporal_density")?,
                citation: "Sumarsam, Temporal and Density Flow in Javanese Gamelan, Wesleyan University course notes, revised 2023.".to_owned(),
                locator: Some("https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.vitale_kotekan")?,
                citation: "Wayne Vitale, Kotekan: The Technique of Interlocking Parts in Balinese Music, Balungan 4/2.".to_owned(),
                locator: Some("https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.brinner_1995")?,
                citation: "Benjamin Brinner, Knowing Music, Making Music, University of Chicago Press, 1995.".to_owned(),
                locator: Some("ISBN 9780226075099".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.ensemble_operad")?,
                citation: "Neume law-checked named ensemble operad and free hierarchy implementations.".to_owned(),
                locator: Some("crates/neume-cat/src/instances/ensemble_operad.rs".to_owned()),
            },
        ],
    };
    contract.documentation = Documentation {
        overview: "The universal carrier records cycle, form, roles, capabilities, and correspondences. Target adapters decide concrete output.".to_owned(),
        tutorials: vec!["book/src/tutorials/16-cyclic-interlocking/index.md".to_owned()],
        reference: vec![
            "crates/neume-cyclic/src/model.rs".to_owned(),
            "crates/neume-cyclic/src/realize.rs".to_owned(),
            "crates/neume-cyclic/src/transition.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        limit(
            "neume.cyclic.limit.no_tradition_equivalence",
            "Generic role paths, density ratios, and punctuation levels are not authenticated names or exhaustive cultural models.",
        )?,
        limit(
            "neume.cyclic.limit.complementary_onsets",
            "Complementarity concerns attack ownership, not damping, resonance, embodiment, cueing, or interpersonal timing.",
        )?,
        limit(
            "neume.cyclic.limit.density_ratio",
            "Fixed-cycle density does not infer idiomatic elaboration, register, or melodic implication.",
        )?,
        limit(
            "neume.cyclic.limit.midi_adapter",
            "MIDI pitch, velocity, and channel are output coordinates, not universal cyclic structure.",
        )?,
        limit(
            "neume.cyclic.limit.finite_plan",
            "The package realizes finite authored hierarchies; open live negotiation requires separate interaction models.",
        )?,
    ];
    contract.review = Some(PackageReview {
        model_scope: "The generic pointed-cycle, hierarchy, density, complementary-onset, punctuation, and finite global-realization relationships declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "density".to_owned(),
                usage: "An exact package-local ratio over a fixed cycle, not a named tradition-specific tempo or elaboration category.".to_owned(),
            },
            TerminologyNote {
                term: "complementarity".to_owned(),
                usage: "Disjoint attack ownership in this finite role model; it does not imply idiomatic damping, resonance, embodiment, or interpersonal timing.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct practitioner or community consultation is represented by this review. The generic model is limited to cited relational ideas and must not authenticate a living tradition.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-cyclic/src/package.rs".to_owned(),
            "crates/neume-cyclic/tests/global_realization.rs".to_owned(),
            "crates/neume-cyclic/tests/model_laws.rs".to_owned(),
            "book/src/tutorials/16-cyclic-interlocking/index.md".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep generic relationship claims, terminology, sources, limits, and executable witnesses aligned; reject tradition equivalence claims; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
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

/// Build the complete installable cyclic package.
pub fn cyclic_package_definition() -> Result<PackageDefinition, CyclicPackageError> {
    let mut definition = PackageDefinition::new(cyclic_package_contract()?);
    for component in CyclicComponent::ALL {
        definition = definition.with_component(*component);
    }
    Ok(definition)
}

/// Encode one checked application plan.
#[must_use]
pub fn encode_cyclic_package_plan(plan: &CyclicPackagePlan) -> PackageValue {
    encode_plan(plan)
}

/// Decode and revalidate one application plan.
pub fn decode_cyclic_package_plan(
    value: &PackageValue,
) -> Result<CyclicPackagePlan, CyclicPackageError> {
    decode_plan(value).map_err(|error| CyclicPackageError::Wire(error.detail))
}

#[derive(Clone, Copy)]
enum CyclicComponent {
    Cycle,
    Density,
    Section,
    Hierarchy,
    RoleTree,
    Role,
    BoundaryStroke,
    Boundary,
    SourceEvent,
    Capabilities,
    Plan,
    Transition,
    DensityTransform,
    SplitTransform,
    Analyze,
    TransitionAnalysis,
    Complementarity,
    TransitionAlignment,
    Policy,
    Realizer,
    Diagnostic,
}

impl CyclicComponent {
    const ALL: &'static [Self] = &[
        Self::Cycle,
        Self::Density,
        Self::Section,
        Self::Hierarchy,
        Self::RoleTree,
        Self::Role,
        Self::BoundaryStroke,
        Self::Boundary,
        Self::SourceEvent,
        Self::Capabilities,
        Self::Plan,
        Self::Transition,
        Self::DensityTransform,
        Self::SplitTransform,
        Self::Analyze,
        Self::TransitionAnalysis,
        Self::Complementarity,
        Self::TransitionAlignment,
        Self::Policy,
        Self::Realizer,
        Self::Diagnostic,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Cycle => CYCLE,
            Self::Density => DENSITY,
            Self::Section => SECTION,
            Self::Hierarchy => HIERARCHY,
            Self::RoleTree => ROLE_TREE,
            Self::Role => ROLE,
            Self::BoundaryStroke => BOUNDARY_STROKE,
            Self::Boundary => BOUNDARY,
            Self::SourceEvent => SOURCE_EVENT,
            Self::Capabilities => CAPABILITIES,
            Self::Plan => PLAN,
            Self::Transition => TRANSITION,
            Self::DensityTransform => DENSITY_TRANSFORM,
            Self::SplitTransform => SPLIT_TRANSFORM,
            Self::Analyze => ANALYZE,
            Self::TransitionAnalysis => TRANSITION_ANALYSIS,
            Self::Complementarity => COMPLEMENTARITY,
            Self::TransitionAlignment => TRANSITION_ALIGNMENT,
            Self::Policy => POLICY,
            Self::Realizer => REALIZER,
            Self::Diagnostic => DIAGNOSTIC,
        }
    }
}

impl ComponentImplementation for CyclicComponent {
    fn key(&self) -> StableKey {
        key_infallible(self.name())
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        validate_parameters(*self, request)?;
        match self {
            Self::Cycle => CycleForm::new(
                integer(parameter(request, "pulse_ticks")?, "pulse_ticks")?,
                integer_list(&request.input, "cycle groups")?,
                u32_value(parameter(request, "anchor")?, "anchor")?,
                decode_stroke_labels(parameter(request, "labels")?)?,
            )
            .map(|cycle| encode_cycle(&cycle))
            .map_err(component_error),
            Self::Density => DensityLevel::new(
                text(parameter(request, "name")?, "name")?,
                u32_value(&request.input, "numerator")?,
                u32_value(parameter(request, "over")?, "over")?,
            )
            .map(|density| encode_density(&density))
            .map_err(component_error),
            Self::Section => CycleSection::new(
                text(parameter(request, "name")?, "name")?,
                u32_value(parameter(request, "cycles")?, "cycles")?,
                decode_density(&request.input)?,
            )
            .map(|section| encode_section(&section))
            .map_err(component_error),
            Self::Hierarchy => {
                let sections = list(&request.input, "cycle sections")?
                    .iter()
                    .map(decode_section)
                    .collect::<Result<Vec<_>, _>>()?;
                CycleHierarchy::sections(text(parameter(request, "label")?, "label")?, sections)
                    .map(|form| encode_hierarchy(&form))
                    .map_err(component_error)
            }
            Self::RoleTree => {
                let roles = text_list(&request.input, "role names")?;
                EnsembleOp::scheme(text(parameter(request, "name")?, "name")?, roles)
                    .map(|tree| encode_role_tree(&tree))
                    .map_err(component_error)
            }
            Self::Role => ComplementaryRole::with_velocity_ratio(
                text(parameter(request, "name")?, "name")?,
                integer_list(&request.input, "role phases")?,
                u8_value(parameter(request, "channel")?, "channel")?,
                u16_value(
                    parameter(request, "velocity_numerator")?,
                    "velocity_numerator",
                )?,
                u16_value(
                    parameter(request, "velocity_denominator")?,
                    "velocity_denominator",
                )?,
            )
            .map(|role| encode_role(&role))
            .map_err(component_error),
            Self::BoundaryStroke => BoundaryStroke::new(
                text(parameter(request, "role")?, "role")?,
                u32_value(&request.input, "phase")?,
                u8_value(parameter(request, "level")?, "level")?,
                u8_value(parameter(request, "velocity")?, "velocity")?,
                u8_value(parameter(request, "pitch")?, "pitch")?,
                u8_value(parameter(request, "channel")?, "channel")?,
            )
            .map(|stroke| encode_boundary_stroke(&stroke))
            .map_err(component_error),
            Self::Boundary => Ok(variant(
                BOUNDARY_TAG,
                PackageValue::List(
                    list(&request.input, "boundary strokes")?
                        .iter()
                        .map(|value| {
                            decode_boundary_stroke(value)
                                .map(|stroke| encode_boundary_stroke(&stroke))
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            )),
            Self::SourceEvent => {
                let phase = integer(parameter(request, "phase")?, "phase")?;
                let pulse_ticks = integer(parameter(request, "pulse_ticks")?, "pulse_ticks")?;
                MidiEvent::new(
                    phase
                        .checked_mul(pulse_ticks)
                        .ok_or_else(|| component_error("source event timing overflow"))?,
                    integer(parameter(request, "duration_ticks")?, "duration_ticks")?,
                    u8_value(&request.input, "pitch")?,
                    u8_value(parameter(request, "velocity")?, "velocity")?,
                    u8_value(parameter(request, "channel")?, "channel")?,
                )
                .map(|event| encode_source_event(&event))
                .map_err(component_error)
            }
            Self::Capabilities => {
                let maximum_parts = u32_value(&request.input, "maximum_parts")?;
                if maximum_parts == 0 {
                    return Err(component_error("maximum_parts must be positive"));
                }
                Ok(variant(
                    CAPABILITIES_TAG,
                    PackageValue::Integer(i64::from(maximum_parts)),
                ))
            }
            Self::Plan => construct_plan(request),
            Self::Transition => Ok(variant(TRANSITION_TAG, request.input.clone())),
            Self::DensityTransform
            | Self::SplitTransform
            | Self::Complementarity
            | Self::Policy
            | Self::Realizer
            | Self::Diagnostic => decode_plan(&request.input).map(|plan| encode_plan(&plan)),
            Self::Analyze => {
                let plan = decode_plan(&request.input)?;
                Ok(record([
                    (
                        "anchor",
                        PackageValue::Integer(i64::from(plan.ensemble().cycle().anchor())),
                    ),
                    (
                        "pulses",
                        PackageValue::Integer(i64::from(plan.ensemble().cycle().pulse_count())),
                    ),
                    (
                        "roles",
                        PackageValue::Integer(
                            i64::try_from(plan.ensemble().roles().len())
                                .map_err(component_error)?,
                        ),
                    ),
                    (
                        "sections",
                        PackageValue::Integer(
                            i64::try_from(plan.ensemble().form().ordered_sections().len())
                                .map_err(component_error)?,
                        ),
                    ),
                ]))
            }
            Self::TransitionAnalysis | Self::TransitionAlignment => {
                tagged_value(&request.input, TRANSITION_TAG)?;
                Ok(request.input.clone())
            }
        }
    }
}

fn construct_plan(request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
    let cycle = decode_cycle(parameter(request, "cycle_form")?)?;
    let form = decode_hierarchy(parameter(request, "hierarchy")?)?;
    let role_tree = decode_role_tree(parameter(request, "role_tree")?)?;
    let roles = list(parameter(request, "roles")?, "roles")?
        .iter()
        .map(decode_role)
        .collect::<Result<Vec<_>, _>>()?;
    let boundary = decode_boundary(parameter(request, "boundary")?)?;
    let maximum_parts = decode_capabilities(parameter(request, "capabilities")?)?;
    let source = Pattern::from_events(
        list(&request.input, "source events")?
            .iter()
            .map(decode_source_event)
            .collect::<Result<Vec<_>, _>>()?,
        text(parameter(request, "source_name")?, "source_name")?,
    );
    let ensemble = CyclicEnsemblePlan::builder(cycle, source)
        .form(form)
        .roles(role_tree, roles)
        .boundary(boundary)
        .build()
        .map_err(component_error)?;
    if usize::try_from(maximum_parts).map_err(component_error)?
        < ensemble.roles().len() + ensemble.boundary().len()
    {
        return Err(component_error(
            "ensemble capacity is smaller than the global role assignment",
        ));
    }
    Ok(encode_plan(&CyclicPackagePlan {
        ensemble,
        maximum_parts,
    }))
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, CyclicPackageError> {
    let mut component = ComponentContract::new(
        key(name)?,
        kind,
        summary,
        input.map_or_else(
            || format!("Constructs cyclic structure of sort `{output}`."),
            |input| format!("Applies to `{input}` and produces `{output}`."),
        ),
        "Supply complete phase ownership, compatible role paths, boundary punctuation, and sufficient ensemble capacity.",
    )
    .with_output_sort(key(output)?)
    .with_parameters(component_parameters(name)?);
    if let Some(input) = input {
        component = component.with_input_sort(key(input)?);
    }
    Ok(component)
}

fn component_parameters(name: &str) -> Result<Vec<ComponentParameter>, CyclicPackageError> {
    let required = |name: &str, kind: ParameterValueKind, summary: &str| {
        Ok(ComponentParameter::required(key(name)?, kind, summary))
    };
    match name {
        CYCLE => Ok(vec![
            required("anchor", ParameterValueKind::Integer, "Marked phase.")?,
            required("labels", ParameterValueKind::Text, "List of group labels.")?,
            required(
                "pulse_ticks",
                ParameterValueKind::Integer,
                "Ticks per pulse.",
            )?,
        ]),
        DENSITY => Ok(vec![
            required("name", ParameterValueKind::Text, "Density identity.")?,
            required("over", ParameterValueKind::Integer, "Positive denominator.")?,
        ]),
        SECTION => Ok(vec![
            required("cycles", ParameterValueKind::Integer, "Complete cycles.")?,
            required("name", ParameterValueKind::Text, "Section identity.")?,
        ]),
        HIERARCHY => Ok(vec![required(
            "label",
            ParameterValueKind::Text,
            "Hierarchy node label.",
        )?]),
        ROLE_TREE => Ok(vec![required(
            "name",
            ParameterValueKind::Text,
            "Ensemble scheme identity.",
        )?]),
        ROLE => Ok(vec![
            required("channel", ParameterValueKind::Integer, "MIDI channel.")?,
            required("name", ParameterValueKind::Text, "Leaf role path.")?,
            required(
                "velocity_denominator",
                ParameterValueKind::Integer,
                "Velocity ratio denominator.",
            )?,
            required(
                "velocity_numerator",
                ParameterValueKind::Integer,
                "Velocity ratio numerator.",
            )?,
        ]),
        BOUNDARY_STROKE => Ok(vec![
            required("channel", ParameterValueKind::Integer, "MIDI channel.")?,
            required("level", ParameterValueKind::Integer, "Punctuation level.")?,
            required("pitch", ParameterValueKind::Integer, "MIDI pitch.")?,
            required("role", ParameterValueKind::Text, "Boundary role.")?,
            required("velocity", ParameterValueKind::Integer, "MIDI velocity.")?,
        ]),
        SOURCE_EVENT => Ok(vec![
            required("channel", ParameterValueKind::Integer, "MIDI channel.")?,
            required(
                "duration_ticks",
                ParameterValueKind::Integer,
                "Event duration.",
            )?,
            required("phase", ParameterValueKind::Integer, "Cycle phase.")?,
            required(
                "pulse_ticks",
                ParameterValueKind::Integer,
                "Ticks per phase.",
            )?,
            required("velocity", ParameterValueKind::Integer, "MIDI velocity.")?,
        ]),
        PLAN => Ok(vec![
            required(
                "boundary",
                ParameterValueKind::Sort(key(SORT_BOUNDARY)?),
                "Boundary plan.",
            )?,
            required(
                "capabilities",
                ParameterValueKind::Sort(key(SORT_CAPABILITIES)?),
                "Ensemble capabilities.",
            )?,
            required(
                "cycle_form",
                ParameterValueKind::Sort(key(SORT_CYCLE)?),
                "Pointed cycle.",
            )?,
            required(
                "hierarchy",
                ParameterValueKind::Sort(key(SORT_FORM)?),
                "Cycle hierarchy.",
            )?,
            required(
                "role_tree",
                ParameterValueKind::Sort(key(SORT_ROLE_TREE)?),
                "Ensemble role tree.",
            )?,
            required(
                "roles",
                ParameterValueKind::Text,
                "Complementary role list.",
            )?,
            required("source_name", ParameterValueKind::Text, "Source identity.")?,
        ]),
        BOUNDARY | CAPABILITIES | TRANSITION | DENSITY_TRANSFORM | SPLIT_TRANSFORM | ANALYZE
        | TRANSITION_ANALYSIS | COMPLEMENTARITY | TRANSITION_ALIGNMENT | POLICY | REALIZER
        | DIAGNOSTIC => Ok(Vec::new()),
        _ => Err(CyclicPackageError::Identity(format!(
            "component metadata missing for `{name}`"
        ))),
    }
}

fn encode_plan(plan: &CyclicPackagePlan) -> PackageValue {
    let ensemble = plan.ensemble();
    variant(
        PLAN_TAG,
        record([
            ("cycle", encode_cycle(ensemble.cycle())),
            ("hierarchy", encode_hierarchy(ensemble.form())),
            ("role_tree", encode_role_tree(ensemble.role_operation())),
            (
                "roles",
                PackageValue::List(ensemble.roles().iter().map(encode_role).collect()),
            ),
            (
                "boundary",
                variant(
                    BOUNDARY_TAG,
                    PackageValue::List(
                        ensemble
                            .boundary()
                            .iter()
                            .map(encode_boundary_stroke)
                            .collect(),
                    ),
                ),
            ),
            (
                "source",
                PackageValue::List(
                    ensemble
                        .source_cycle()
                        .events()
                        .iter()
                        .map(encode_source_event)
                        .collect(),
                ),
            ),
            (
                "source_name",
                PackageValue::Text(ensemble.source_cycle().name.clone()),
            ),
            (
                "maximum_parts",
                PackageValue::Integer(i64::from(plan.maximum_parts())),
            ),
        ]),
    )
}

fn decode_plan(value: &PackageValue) -> Result<CyclicPackagePlan, ComponentError> {
    let fields = tagged_record(value, PLAN_TAG)?;
    let ensemble = CyclicEnsemblePlan::builder(
        decode_cycle(field(fields, "cycle")?)?,
        Pattern::from_events(
            list(field(fields, "source")?, "source events")?
                .iter()
                .map(decode_source_event)
                .collect::<Result<Vec<_>, _>>()?,
            text(field(fields, "source_name")?, "source_name")?,
        ),
    )
    .form(decode_hierarchy(field(fields, "hierarchy")?)?)
    .roles(
        decode_role_tree(field(fields, "role_tree")?)?,
        list(field(fields, "roles")?, "roles")?
            .iter()
            .map(decode_role)
            .collect::<Result<Vec<_>, _>>()?,
    )
    .boundary(decode_boundary(field(fields, "boundary")?)?)
    .build()
    .map_err(component_error)?;
    let maximum_parts = u32_value(field(fields, "maximum_parts")?, "maximum_parts")?;
    if usize::try_from(maximum_parts).map_err(component_error)?
        < ensemble.roles().len() + ensemble.boundary().len()
    {
        return Err(component_error(
            "ensemble capacity is smaller than the global role assignment",
        ));
    }
    Ok(CyclicPackagePlan {
        ensemble,
        maximum_parts,
    })
}

fn encode_cycle(cycle: &CycleForm) -> PackageValue {
    variant(
        CYCLE_TAG,
        record([
            ("pulse_ticks", PackageValue::Integer(cycle.pulse_ticks())),
            (
                "groups",
                PackageValue::List(
                    cycle
                        .groups()
                        .iter()
                        .map(|value| PackageValue::Integer(i64::from(*value)))
                        .collect(),
                ),
            ),
            ("anchor", PackageValue::Integer(i64::from(cycle.anchor()))),
            (
                "labels",
                PackageValue::List(
                    cycle
                        .group_labels()
                        .iter()
                        .map(|label| PackageValue::Text(encode_stroke_label(label)))
                        .collect(),
                ),
            ),
        ]),
    )
}

fn decode_cycle(value: &PackageValue) -> Result<CycleForm, ComponentError> {
    let fields = tagged_record(value, CYCLE_TAG)?;
    CycleForm::new(
        integer(field(fields, "pulse_ticks")?, "pulse_ticks")?,
        integer_list(field(fields, "groups")?, "groups")?,
        u32_value(field(fields, "anchor")?, "anchor")?,
        decode_stroke_labels(field(fields, "labels")?)?,
    )
    .map_err(component_error)
}

fn encode_density(density: &DensityLevel) -> PackageValue {
    variant(
        DENSITY_TAG,
        record([
            ("name", PackageValue::Text(density.name().to_owned())),
            (
                "numerator",
                PackageValue::Integer(i64::from(density.numerator())),
            ),
            (
                "denominator",
                PackageValue::Integer(i64::from(density.denominator())),
            ),
        ]),
    )
}

fn decode_density(value: &PackageValue) -> Result<DensityLevel, ComponentError> {
    let fields = tagged_record(value, DENSITY_TAG)?;
    DensityLevel::new(
        text(field(fields, "name")?, "density name")?,
        u32_value(field(fields, "numerator")?, "density numerator")?,
        u32_value(field(fields, "denominator")?, "density denominator")?,
    )
    .map_err(component_error)
}

fn encode_section(section: &CycleSection) -> PackageValue {
    variant(
        SECTION_TAG,
        record([
            ("name", PackageValue::Text(section.name().to_owned())),
            ("cycles", PackageValue::Integer(i64::from(section.cycles()))),
            ("density", encode_density(section.density())),
        ]),
    )
}

fn decode_section(value: &PackageValue) -> Result<CycleSection, ComponentError> {
    let fields = tagged_record(value, SECTION_TAG)?;
    CycleSection::new(
        text(field(fields, "name")?, "section name")?,
        u32_value(field(fields, "cycles")?, "section cycles")?,
        decode_density(field(fields, "density")?)?,
    )
    .map_err(component_error)
}

fn encode_hierarchy(form: &CycleHierarchy) -> PackageValue {
    fn encode(node: &FreeHierarchy<CycleSection>) -> PackageValue {
        match node {
            FreeHierarchy::Leaf(section) => variant("leaf", encode_section(section)),
            FreeHierarchy::Node { label, children } => variant(
                "node",
                record([
                    ("label", PackageValue::Text(label.clone())),
                    (
                        "children",
                        PackageValue::List(children.iter().map(encode).collect()),
                    ),
                ]),
            ),
        }
    }
    variant(HIERARCHY_TAG, encode(form.as_hierarchy()))
}

fn decode_hierarchy(value: &PackageValue) -> Result<CycleHierarchy, ComponentError> {
    fn decode(value: &PackageValue) -> Result<FreeHierarchy<CycleSection>, ComponentError> {
        let PackageValue::Variant { tag, value } = value else {
            return Err(component_error("hierarchy node must be tagged"));
        };
        match tag.as_str() {
            "leaf" => Ok(FreeHierarchy::Leaf(decode_section(value)?)),
            "node" => {
                let fields = record_value(value, "hierarchy node")?;
                Ok(FreeHierarchy::Node {
                    label: text(field(fields, "label")?, "hierarchy label")?.to_owned(),
                    children: list(field(fields, "children")?, "hierarchy children")?
                        .iter()
                        .map(decode)
                        .collect::<Result<Vec<_>, _>>()?,
                })
            }
            other => Err(component_error(format!("unknown hierarchy node `{other}`"))),
        }
    }
    let body = tagged_value(value, HIERARCHY_TAG)?;
    CycleHierarchy::from_hierarchy(decode(body)?).map_err(component_error)
}

fn encode_role_tree(tree: &EnsembleOp) -> PackageValue {
    fn encode(tree: &EnsembleOp) -> PackageValue {
        match tree {
            EnsembleOp::Slot => variant("slot", PackageValue::Unit),
            EnsembleOp::Ensemble { name, roles } => variant(
                "ensemble",
                record([
                    ("name", PackageValue::Text(name.clone())),
                    (
                        "roles",
                        PackageValue::List(
                            roles
                                .iter()
                                .map(|role| {
                                    record([
                                        ("name", PackageValue::Text(role.name.clone())),
                                        ("body", encode(&role.body)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ]),
            ),
        }
    }
    variant(ROLE_TREE_TAG, encode(tree))
}

fn decode_role_tree(value: &PackageValue) -> Result<EnsembleOp, ComponentError> {
    fn decode(value: &PackageValue) -> Result<EnsembleOp, ComponentError> {
        let PackageValue::Variant { tag, value } = value else {
            return Err(component_error("role tree node must be tagged"));
        };
        match tag.as_str() {
            "slot" => Ok(EnsembleOp::Slot),
            "ensemble" => {
                let fields = record_value(value, "ensemble role tree")?;
                let mut names = std::collections::BTreeSet::new();
                let roles = list(field(fields, "roles")?, "role branches")?
                    .iter()
                    .map(|branch| {
                        let fields = record_value(branch, "role branch")?;
                        let name = text(field(fields, "name")?, "role branch name")?.to_owned();
                        if !names.insert(name.clone()) {
                            return Err(component_error(format!(
                                "duplicate ensemble role `{name}`"
                            )));
                        }
                        Ok(RoleBranch {
                            name,
                            body: Box::new(decode(field(fields, "body")?)?),
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(EnsembleOp::Ensemble {
                    name: text(field(fields, "name")?, "ensemble name")?.to_owned(),
                    roles,
                })
            }
            other => Err(component_error(format!("unknown role tree node `{other}`"))),
        }
    }
    decode(tagged_value(value, ROLE_TREE_TAG)?)
}

fn encode_role(role: &ComplementaryRole) -> PackageValue {
    variant(
        ROLE_TAG,
        record([
            ("name", PackageValue::Text(role.name().to_owned())),
            (
                "phases",
                PackageValue::List(
                    role.phases()
                        .iter()
                        .map(|phase| PackageValue::Integer(i64::from(*phase)))
                        .collect(),
                ),
            ),
            ("channel", PackageValue::Integer(i64::from(role.channel()))),
            (
                "velocity_numerator",
                PackageValue::Integer(i64::from(role.velocity_numerator())),
            ),
            (
                "velocity_denominator",
                PackageValue::Integer(i64::from(role.velocity_denominator())),
            ),
        ]),
    )
}

fn decode_role(value: &PackageValue) -> Result<ComplementaryRole, ComponentError> {
    let fields = tagged_record(value, ROLE_TAG)?;
    ComplementaryRole::with_velocity_ratio(
        text(field(fields, "name")?, "role name")?,
        integer_list(field(fields, "phases")?, "role phases")?,
        u8_value(field(fields, "channel")?, "role channel")?,
        u16_value(field(fields, "velocity_numerator")?, "velocity numerator")?,
        u16_value(
            field(fields, "velocity_denominator")?,
            "velocity denominator",
        )?,
    )
    .map_err(component_error)
}

fn encode_boundary_stroke(stroke: &BoundaryStroke) -> PackageValue {
    variant(
        BOUNDARY_STROKE_TAG,
        record([
            ("role", PackageValue::Text(stroke.role().to_owned())),
            ("phase", PackageValue::Integer(i64::from(stroke.phase()))),
            ("level", PackageValue::Integer(i64::from(stroke.level()))),
            (
                "velocity",
                PackageValue::Integer(i64::from(stroke.velocity())),
            ),
            ("pitch", PackageValue::Integer(i64::from(stroke.pitch()))),
            (
                "channel",
                PackageValue::Integer(i64::from(stroke.channel())),
            ),
        ]),
    )
}

fn decode_boundary_stroke(value: &PackageValue) -> Result<BoundaryStroke, ComponentError> {
    let fields = tagged_record(value, BOUNDARY_STROKE_TAG)?;
    BoundaryStroke::new(
        text(field(fields, "role")?, "boundary role")?,
        u32_value(field(fields, "phase")?, "boundary phase")?,
        u8_value(field(fields, "level")?, "boundary level")?,
        u8_value(field(fields, "velocity")?, "boundary velocity")?,
        u8_value(field(fields, "pitch")?, "boundary pitch")?,
        u8_value(field(fields, "channel")?, "boundary channel")?,
    )
    .map_err(component_error)
}

fn decode_boundary(value: &PackageValue) -> Result<Vec<BoundaryStroke>, ComponentError> {
    list(tagged_value(value, BOUNDARY_TAG)?, "boundary strokes")?
        .iter()
        .map(decode_boundary_stroke)
        .collect()
}

fn encode_source_event(event: &MidiEvent) -> PackageValue {
    variant(
        SOURCE_EVENT_TAG,
        record([
            ("start", PackageValue::Integer(event.start_tick())),
            ("duration", PackageValue::Integer(event.duration_ticks())),
            ("pitch", PackageValue::Integer(i64::from(event.pitch()))),
            (
                "velocity",
                PackageValue::Integer(i64::from(event.velocity())),
            ),
            ("channel", PackageValue::Integer(i64::from(event.channel()))),
        ]),
    )
}

fn decode_source_event(value: &PackageValue) -> Result<MidiEvent, ComponentError> {
    let fields = tagged_record(value, SOURCE_EVENT_TAG)?;
    MidiEvent::new(
        integer(field(fields, "start")?, "event start")?,
        integer(field(fields, "duration")?, "event duration")?,
        u8_value(field(fields, "pitch")?, "event pitch")?,
        u8_value(field(fields, "velocity")?, "event velocity")?,
        u8_value(field(fields, "channel")?, "event channel")?,
    )
    .map_err(component_error)
}

fn decode_capabilities(value: &PackageValue) -> Result<u32, ComponentError> {
    u32_value(tagged_value(value, CAPABILITIES_TAG)?, "maximum_parts")
}

fn encode_stroke_label(label: &StrokeClass) -> String {
    match label {
        StrokeClass::Anchor => "anchor".to_owned(),
        StrokeClass::Stressed => "stressed".to_owned(),
        StrokeClass::Unstressed => "unstressed".to_owned(),
        StrokeClass::Khali => "khali".to_owned(),
        StrokeClass::Open(name) => format!("open:{name}"),
    }
}

fn decode_stroke_labels(value: &PackageValue) -> Result<Vec<StrokeClass>, ComponentError> {
    text_list(value, "stroke labels")?
        .into_iter()
        .map(|label| match label.as_str() {
            "anchor" => Ok(StrokeClass::Anchor),
            "stressed" => Ok(StrokeClass::Stressed),
            "unstressed" => Ok(StrokeClass::Unstressed),
            "khali" => Ok(StrokeClass::Khali),
            _ if label.starts_with("open:") => Ok(StrokeClass::Open(label[5..].to_owned())),
            _ => Err(component_error(format!("unknown stroke label `{label}`"))),
        })
        .collect()
}

fn validate_parameters(
    component: CyclicComponent,
    request: &ComponentRequest,
) -> Result<(), ComponentError> {
    let expected: &[&str] = match component {
        CyclicComponent::Cycle => &["anchor", "labels", "pulse_ticks"],
        CyclicComponent::Density => &["name", "over"],
        CyclicComponent::Section => &["cycles", "name"],
        CyclicComponent::Hierarchy => &["label"],
        CyclicComponent::RoleTree => &["name"],
        CyclicComponent::Role => &[
            "channel",
            "name",
            "velocity_denominator",
            "velocity_numerator",
        ],
        CyclicComponent::BoundaryStroke => &["channel", "level", "pitch", "role", "velocity"],
        CyclicComponent::SourceEvent => &[
            "channel",
            "duration_ticks",
            "phase",
            "pulse_ticks",
            "velocity",
        ],
        CyclicComponent::Plan => &[
            "boundary",
            "capabilities",
            "cycle_form",
            "hierarchy",
            "role_tree",
            "roles",
            "source_name",
        ],
        CyclicComponent::Boundary
        | CyclicComponent::Capabilities
        | CyclicComponent::Transition
        | CyclicComponent::DensityTransform
        | CyclicComponent::SplitTransform
        | CyclicComponent::Analyze
        | CyclicComponent::TransitionAnalysis
        | CyclicComponent::Complementarity
        | CyclicComponent::TransitionAlignment
        | CyclicComponent::Policy
        | CyclicComponent::Realizer
        | CyclicComponent::Diagnostic => &[],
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

fn limit(key_name: &str, description: &str) -> Result<ModelingLimit, CyclicPackageError> {
    Ok(ModelingLimit {
        key: key(key_name)?,
        description: description.to_owned(),
    })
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

fn tagged_value<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a PackageValue, ComponentError> {
    let PackageValue::Variant { tag, value } = value else {
        return Err(component_error(format!(
            "expected tagged `{expected}` value"
        )));
    };
    if tag.as_str() == expected {
        Ok(value)
    } else {
        Err(component_error(format!(
            "expected tag `{expected}`, found `{tag}`"
        )))
    }
}

fn tagged_record<'a>(
    value: &'a PackageValue,
    expected: &str,
) -> Result<&'a BTreeMap<StableKey, PackageValue>, ComponentError> {
    record_value(tagged_value(value, expected)?, expected)
}

fn record_value<'a>(
    value: &'a PackageValue,
    name: &str,
) -> Result<&'a BTreeMap<StableKey, PackageValue>, ComponentError> {
    match value {
        PackageValue::Record(fields) => Ok(fields),
        _ => Err(component_error(format!("`{name}` must contain a record"))),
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

fn list<'a>(value: &'a PackageValue, name: &str) -> Result<&'a [PackageValue], ComponentError> {
    match value {
        PackageValue::List(values) => Ok(values),
        _ => Err(component_error(format!("{name} must be a list"))),
    }
}

fn integer(value: &PackageValue, name: &str) -> Result<i64, ComponentError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => Err(component_error(format!("{name} must be an integer"))),
    }
}

fn text<'a>(value: &'a PackageValue, name: &str) -> Result<&'a str, ComponentError> {
    match value {
        PackageValue::Text(value) => Ok(value),
        _ => Err(component_error(format!("{name} must be text"))),
    }
}

fn integer_list<T>(value: &PackageValue, name: &str) -> Result<Vec<T>, ComponentError>
where
    T: TryFrom<i64>,
{
    list(value, name)?
        .iter()
        .map(|value| {
            T::try_from(integer(value, name)?)
                .map_err(|_| component_error(format!("{name} contains an invalid integer")))
        })
        .collect()
}

fn text_list(value: &PackageValue, name: &str) -> Result<Vec<String>, ComponentError> {
    list(value, name)?
        .iter()
        .map(|value| text(value, name).map(str::to_owned))
        .collect()
}

fn u8_value(value: &PackageValue, name: &str) -> Result<u8, ComponentError> {
    u8::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u8")))
}

fn u16_value(value: &PackageValue, name: &str) -> Result<u16, ComponentError> {
    u16::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u16")))
}

fn u32_value(value: &PackageValue, name: &str) -> Result<u32, ComponentError> {
    u32::try_from(integer(value, name)?)
        .map_err(|_| component_error(format!("{name} is outside u32")))
}

fn key(value: &str) -> Result<StableKey, CyclicPackageError> {
    StableKey::new(value).map_err(identity_error)
}

fn key_infallible(value: &str) -> StableKey {
    StableKey::new(value).expect("built-in cyclic key is valid")
}

fn identity_error(error: impl ToString) -> CyclicPackageError {
    let detail = error.to_string();
    drop(error);
    CyclicPackageError::Identity(detail)
}

fn component_error(error: impl ToString) -> ComponentError {
    let detail = error.to_string();
    drop(error);
    ComponentError::new(
        key_infallible("neume.cyclic.diagnostic.invalid_request"),
        detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_package::{PackageRegistry, RegistryId};

    #[test]
    fn contract_is_explicit_about_sources_limits_and_capabilities() {
        let contract = cyclic_package_contract().unwrap();
        assert_eq!(contract.id.as_str(), CYCLIC_PACKAGE_ID);
        assert_eq!(contract.provenance.sources.len(), 4);
        assert_eq!(contract.modeling_limits.len(), 5);
        contract.review_record().expect("review record is complete");
        assert_eq!(contract.realizers.len(), 1);
        assert_eq!(contract.analyses.len(), 2);
        assert!(
            contract
                .vocabulary
                .object_sorts
                .iter()
                .any(|sort| { sort.key.as_str() == SORT_CAPABILITIES })
        );
        assert!(
            contract
                .vocabulary
                .object_sorts
                .iter()
                .all(|sort| { !sort.description.to_lowercase().contains("chord") })
        );
    }

    #[test]
    fn complete_definition_registers_every_declared_component() {
        let mut registry =
            PackageRegistry::new(RegistryId::new("test.neume.cyclic.package").unwrap());
        let snapshot = registry
            .register(cyclic_package_definition().unwrap())
            .expect("cyclic package registers");
        let contract = snapshot
            .package(&PackageId::new(CYCLIC_PACKAGE_ID).unwrap())
            .expect("cyclic package is installed");
        assert_eq!(contract.constructors.len(), 12);
        assert_eq!(contract.realizers.len(), 1);
    }
}
