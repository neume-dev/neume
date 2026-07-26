//! Open package contract, provenance, and modeling limits.

use neume_package::{
    ComponentContract, ComponentKind, Documentation, ModelingLimit, ObjectSort, PackageContract,
    PackageId, PackageVersion, Provenance, SourceReference, StableKey, Vocabulary,
};

/// Canonical package identity.
pub const CYCLIC_PACKAGE_ID: &str = "org.neume.structure.cyclic_interlocking";
/// Current prerelease package-contract version.
pub const CYCLIC_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);

const SORT_CYCLE: &str = "neume.cyclic.sort.pointed_cycle";
const SORT_FORM: &str = "neume.cyclic.sort.cycle_hierarchy";
const SORT_DENSITY: &str = "neume.cyclic.sort.density_level";
const SORT_ROLE_TREE: &str = "neume.cyclic.sort.ensemble_role_tree";
const SORT_BOUNDARY: &str = "neume.cyclic.sort.boundary_plan";
const SORT_PLAN: &str = "neume.cyclic.sort.ensemble_plan";
const SORT_RESULT: &str = "neume.cyclic.sort.realized_ensemble";
const SORT_TRANSITION: &str = "neume.cyclic.sort.structural_transition";
const SORT_TRANSITION_EVIDENCE: &str = "neume.cyclic.sort.transition_evidence";

/// Package-contract construction failure.
#[derive(Debug, thiserror::Error)]
pub enum CyclicPackageError {
    /// A built-in stable identity was invalid.
    #[error("invalid cyclic package identity: {0}")]
    Identity(String),
}

/// Build the structural contract with explicit research and model boundaries.
pub fn cyclic_package_contract() -> Result<PackageContract, CyclicPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(CYCLIC_PACKAGE_ID).map_err(|error| identity_error(&error))?,
        CYCLIC_PACKAGE_VERSION,
        "Pointed cycle hierarchy, complementary ensemble roles, density levels, and global role-aware realization without chordal assumptions.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_CYCLE,
                "A finite grouped pulse ring with one marked phase; no meter, harmony, or tuning is implied.",
            ),
            (
                SORT_FORM,
                "A free hierarchy whose ordered leaves span complete cycles.",
            ),
            (
                SORT_DENSITY,
                "A named positive rational action within a fixed cycle.",
            ),
            (
                SORT_ROLE_TREE,
                "A nested operation in the existing ensemble operad, exposing collision-safe leaf-role paths.",
            ),
            (
                SORT_BOUNDARY,
                "Levelled punctuation roles attached to phases of the pointed cycle.",
            ),
            (
                SORT_PLAN,
                "A closed cycle hierarchy, role operation, complementary phase partition, boundary plan, and authored source cycle.",
            ),
            (
                SORT_RESULT,
                "Globally selected concrete role assignments, correspondence evidence, and backend-specific event layers.",
            ),
            (
                SORT_TRANSITION,
                "One identity coordinating temporal flow, staged density, role participation, punctuation behavior, leadership cues, and provenance.",
            ),
            (
                SORT_TRANSITION_EVIDENCE,
                "Cycle, hierarchy, role, boundary, capability, and provenance evidence for one coordinated transition.",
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
        (
            "neume.cyclic.constructor.pointed_cycle",
            SORT_CYCLE,
            "Construct a validated grouped cycle and anchor.",
        ),
        (
            "neume.cyclic.constructor.cycle_hierarchy",
            SORT_FORM,
            "Close an explicit hierarchy-operation template with complete-cycle sections.",
        ),
        (
            "neume.cyclic.constructor.density_level",
            SORT_DENSITY,
            "Construct a reduced positive rational density level.",
        ),
        (
            "neume.cyclic.constructor.role_tree",
            SORT_ROLE_TREE,
            "Compose nested named role schemes through the existing ensemble operad.",
        ),
        (
            "neume.cyclic.constructor.boundary_plan",
            SORT_BOUNDARY,
            "Bind levelled cycle phases to named punctuation roles.",
        ),
        (
            "neume.cyclic.constructor.ensemble_plan",
            SORT_PLAN,
            "Validate the complete theory-neutral cyclic ensemble value.",
        ),
        (
            "neume.cyclic.constructor.structural_transition",
            SORT_TRANSITION,
            "Construct a tradition-neutral coordinated transition with exact rational changes and retained provenance.",
        ),
    ]
    .into_iter()
    .map(|(name, output, summary)| {
        component(name, ComponentKind::Constructor, None, output, summary)
    })
    .collect::<Result<Vec<_>, _>>()?;
    contract.typed_transforms = [
        (
            "neume.cyclic.transform.density_within_cycle",
            SORT_PLAN,
            SORT_PLAN,
            "Apply the existing fixed-cycle rational density action while retaining cycle anchors.",
        ),
        (
            "neume.cyclic.transform.split_roles",
            SORT_PLAN,
            SORT_PLAN,
            "Derive complementary leaf parts through the existing role scheme.",
        ),
    ]
    .into_iter()
    .map(|(name, input, output, summary)| {
        component(
            name,
            ComponentKind::TypedTransform,
            Some(input),
            output,
            summary,
        )
    })
    .collect::<Result<Vec<_>, _>>()?;
    contract.analyses = vec![
        component(
            "neume.cyclic.analysis.boundary_and_density",
            ComponentKind::Analysis,
            Some(SORT_PLAN),
            SORT_BOUNDARY,
            "Report hierarchy length, density strata, anchor punctuation, and role onset ownership.",
        )?,
        component(
            "neume.cyclic.analysis.transition_evidence",
            ComponentKind::Analysis,
            Some(SORT_TRANSITION),
            SORT_TRANSITION_EVIDENCE,
            "Retain one transition identity across hierarchy density, pointed-cycle, role, punctuation, capability, and package provenance evidence.",
        )?,
    ];
    contract.constraints = vec![
        component(
            "neume.cyclic.constraint.complementarity",
            ComponentKind::Constraint,
            Some(SORT_PLAN),
            SORT_PLAN,
            "Require disjoint leaf-role onsets for every declared density and complete ownership of the base phase grid.",
        )?,
        component(
            "neume.cyclic.constraint.transition_alignment",
            ComponentKind::Constraint,
            Some(SORT_TRANSITION),
            SORT_TRANSITION,
            "Require a complete-cycle section boundary, hierarchy-compatible density arc, known ensemble and boundary roles, and an advertised leadership capability.",
        )?,
    ];
    contract.policies = vec![component(
        "neume.cyclic.policy.global_role_assignment",
        ComponentKind::Policy,
        Some(SORT_PLAN),
        SORT_RESULT,
        "Choose one capability-compatible assignment for all complementary and punctuation roles together.",
    )?];
    contract.realizers = vec![component(
        "neume.cyclic.realizer.ensemble",
        ComponentKind::Realizer,
        Some(SORT_PLAN),
        SORT_RESULT,
        "Split abstract composite and boundary entities through a standard realization correspondence before backend materialization.",
    )?];
    contract.diagnostics = vec![component(
        "neume.cyclic.diagnostic.plan",
        ComponentKind::Diagnostic,
        Some(SORT_PLAN),
        SORT_PLAN,
        "Name uncovered phases, role collisions, unpunctuated anchors, hierarchy gaps, and capability failures in cyclic vocabulary.",
    )?];
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "The package models reusable relational ideas: pointed cycles, hierarchical punctuation, density strata, and complementary role allocation. It does not identify those ideas with any one musical culture or claim that a phase partition constitutes a tradition's practice.".to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.cyclic.source.sumarsam_temporal_density")?,
                citation: "Sumarsam, “Temporal and Density Flow in Javanese Gamelan,” course notes for MUSC 451, Wesleyan University (rev. 2023).".to_owned(),
                locator: Some("https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.vitale_kotekan")?,
                citation: "Wayne Vitale, “Kotekan: The Technique of Interlocking Parts in Balinese Music,” Balungan 4/2, American Gamelan Institute.".to_owned(),
                locator: Some("https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.brinner_1995")?,
                citation: "Benjamin Brinner, Knowing Music, Making Music: Javanese Gamelan and the Theory of Musical Competence and Interaction (University of Chicago Press, 1995).".to_owned(),
                locator: Some("ISBN 9780226075099".to_owned()),
            },
            SourceReference {
                key: key("neume.cyclic.source.ensemble_operad")?,
                citation: "Neume's law-checked named ensemble operad and free hierarchy operad implementations.".to_owned(),
                locator: Some("crates/neume-cat/src/instances/ensemble_operad.rs".to_owned()),
            },
        ],
    };
    contract.documentation = Documentation {
        overview: "The universal carrier records cycle, form, roles, and correspondences. Package-specific adapters decide pitches, instruments, tuning, technique, and stylistic vocabulary.".to_owned(),
        tutorials: vec![
            "crates/neume-cyclic/README.md".to_owned(),
            "crates/neume-cyclic/examples/cycle_flower.rs".to_owned(),
        ],
        reference: vec![
            "crates/neume-cyclic/src/model.rs".to_owned(),
            "crates/neume-cyclic/src/realize.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        ModelingLimit {
            key: key("neume.cyclic.limit.no_tradition_equivalence")?,
            description: "Generic role paths, density ratios, and punctuation levels are not authenticated names or exhaustive models of Javanese, Balinese, African-diasporic, Turkish, South Asian, or other cyclic practices.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.cyclic.limit.complementary_onsets")?,
            description: "The built-in complementarity constraint concerns attack ownership. It does not model damping, resonance, shared attacks, embodiment, cueing, rehearsal, or interpersonal timing.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.cyclic.limit.density_ratio")?,
            description: "A rational fixed-cycle action records computational density only. A structural transition can coordinate that action with other dimensions, but neither carrier infers idiomatic elaboration, named irama, register, or melodic implication.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.cyclic.limit.midi_adapter")?,
            description: "MIDI pitch, velocity, and channel are optional concrete output coordinates; they are not part of the theory-neutral role or cycle carriers.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.cyclic.limit.finite_plan")?,
            description: "This package realizes finite authored cycle hierarchies. Open-ended live cueing and distributed performer negotiation require separate interaction models.".to_owned(),
        },
    ];
    Ok(contract)
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, CyclicPackageError> {
    let applicability = input.map_or_else(
        || format!("Constructs cyclic/interlocking structure of sort `{output}`."),
        |input| {
            format!(
                "Applies to cyclic/interlocking structure of sort `{input}` and produces `{output}`."
            )
        },
    );
    let remediation = input.map_or_else(
        || {
            "Supply a complete pointed cycle, hierarchy, density, role, or boundary description as documented."
                .to_owned()
        },
        |input| {
            format!(
                "Supply a valid `{input}` with complete phase ownership, compatible nested roles, and declared boundary punctuation."
            )
        },
    );
    let mut component =
        ComponentContract::new(key(name)?, kind, summary, applicability, remediation)
            .with_output_sort(key(output)?);
    if let Some(input) = input {
        component = component.with_input_sort(key(input)?);
    }
    Ok(component)
}

fn key(value: &str) -> Result<StableKey, CyclicPackageError> {
    StableKey::new(value).map_err(|error| CyclicPackageError::Identity(error.to_string()))
}

fn identity_error(error: &neume_package::PackageIdError) -> CyclicPackageError {
    CyclicPackageError::Identity(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_is_explicit_about_sources_and_limits() {
        let contract = cyclic_package_contract().unwrap();
        assert_eq!(contract.id.as_str(), CYCLIC_PACKAGE_ID);
        assert_eq!(contract.provenance.sources.len(), 4);
        assert_eq!(contract.modeling_limits.len(), 5);
        assert_eq!(contract.realizers.len(), 1);
        assert_eq!(contract.analyses.len(), 2);
        assert_eq!(contract.constraints.len(), 2);
        assert!(
            contract
                .vocabulary
                .object_sorts
                .iter()
                .all(|sort| !sort.description.to_lowercase().contains("chord"))
        );
    }
}
