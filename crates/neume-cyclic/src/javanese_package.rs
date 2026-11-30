//! Open package contract for the corpus-bounded Javanese teaching adapter.

use neume_package::{
    ComponentContract, ComponentKind, Consultation, CorrectionPolicy, Documentation,
    MaintainerResponsibility, ModelingLimit, ObjectSort, PackageContract, PackageDependency,
    PackageId, PackageReview, PackageVersion, Provenance, SourceReference, StableKey,
    TerminologyNote, Vocabulary,
};

use crate::{CYCLIC_PACKAGE_ID, CYCLIC_PACKAGE_VERSION};

/// Canonical identity of the scoped teaching package.
pub const JAVANESE_PATHET_PACKAGE_ID: &str = "org.neume.teaching.central_javanese_pathet";
/// Current prerelease contract version.
pub const JAVANESE_PATHET_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);
/// Required teaching-tuning identity, shared with `neume-modal` and `neume-synth`.
pub const JAVANESE_PATHET_TUNING_ID: &str = "neume_teaching_slendro_5";
/// Sole pathet identity admitted by this package.
pub const JAVANESE_PATHET_ID: &str = "central_javanese.slendro.sanga";
/// Sole source-corpus identity admitted by this package.
pub const JAVANESE_PATHET_CORPUS_ID: &str = "sukamso_drummond_gender_lessons.sanga_recognition.v1";
/// Scoped kendhang-led transition profile used by the third tutorial.
pub const JAVANESE_TRANSITION_ID: &str = "central_javanese.returning_light.expansion.v1";
/// Exact teaching corpus for the transition profile.
pub const JAVANESE_TRANSITION_CORPUS_ID: &str =
    "sumarsam_temporal_density.returning_light_teaching.v1";

const SORT_CONTEXT: &str = "neume.javanese.sort.scoped_pathet_context";
const SORT_ROUTE: &str = "neume.javanese.sort.directional_route";
const SORT_CLAIM: &str = "neume.javanese.sort.pathet_claim";
const SORT_EVIDENCE: &str = "neume.javanese.sort.pathet_evidence";
const SORT_TRANSITION: &str = "neume.javanese.sort.scoped_structural_transition";
const SORT_TRANSITION_EVIDENCE: &str = "neume.javanese.sort.structural_transition_evidence";

const CAP_TUNING: &str = "neume.javanese.capability.explicit_tuning_identity";
const CAP_PATHET: &str = "neume.javanese.capability.explicit_pathet_scope";
const CAP_CORPUS: &str = "neume.javanese.capability.explicit_corpus_scope";
const CAP_REGISTER: &str = "neume.javanese.capability.relative_register_function";
const CAP_DIRECTION: &str = "neume.javanese.capability.directional_route";
const CAP_EVIDENCE: &str = "neume.javanese.capability.bounded_claim_evidence";
const CAP_TRANSITION: &str = "neume.javanese.capability.scoped_structural_transition";
const CAP_TRANSITION_EVIDENCE: &str = "neume.javanese.capability.structural_transition_evidence";
const CAP_LEADERSHIP: &str = "neume.cyclic.capability.transition_leadership";

/// Scoped package-contract construction failure.
#[derive(Debug, thiserror::Error)]
pub enum JavanesePathetPackageError {
    /// A built-in stable identity was invalid.
    #[error("invalid Javanese pathet package identity: {0}")]
    Identity(String),
}

/// Build the executable package contract for one bounded teaching corpus.
///
/// The contract deliberately exposes the exact tuning, pathet, and corpus in
/// its summary and remediation. It depends on Neume's generic cyclic package,
/// while pitch-direction and register validation are supplied by the
/// `neume-modal` adapter named in the documentation.
///
/// # Errors
///
/// Returns an error if a built-in package, sort, component, source, limit, or
/// capability identity is invalid.
pub fn javanese_pathet_teaching_package_contract()
-> Result<PackageContract, JavanesePathetPackageError> {
    let mut contract = PackageContract::new(
        package_id(JAVANESE_PATHET_PACKAGE_ID)?,
        JAVANESE_PATHET_PACKAGE_VERSION,
        format!(
            "Corpus-bounded teaching adapter requiring tuning `{JAVANESE_PATHET_TUNING_ID}`, pathet `{JAVANESE_PATHET_ID}`, and corpus `{JAVANESE_PATHET_CORPUS_ID}`."
        ),
    );
    contract.dependencies = vec![PackageDependency {
        package: package_id(CYCLIC_PACKAGE_ID)?,
        version: CYCLIC_PACKAGE_VERSION,
    }];
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_CONTEXT,
                "An exact software tuning identity, pathet identity, source corpus, relative register functions, sources, and modeling limits.",
            ),
            (
                SORT_ROUTE,
                "A register-aware modal route whose movements retain directional constraints and a corpus-local name.",
            ),
            (
                SORT_CLAIM,
                "An enumerated teaching claim accompanied by exact tuning, pathet, and corpus identities.",
            ),
            (
                SORT_EVIDENCE,
                "Accepted bounded evidence retaining source keys and modeling-limit keys.",
            ),
            (
                SORT_TRANSITION,
                "The single Returning Light teaching transition coordinating temporal flow, density, role participation, punctuation, leadership, sources, and limits.",
            ),
            (
                SORT_TRANSITION_EVIDENCE,
                "Cycle, hierarchy, ensemble capability, scheduling, and provenance evidence retaining one transition identity.",
            ),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, JavanesePathetPackageError>>()?,
    };

    contract.constructors = vec![
        component(
            "neume.javanese.constructor.slendro_sanga_teaching_context",
            ComponentKind::Constructor,
            None,
            SORT_CONTEXT,
            "Construct the one documented slendro sanga teaching context with exact identities and limits.",
            "Use only for the named teaching corpus and its software tuning coordinate.",
            "Select the exact tuning, pathet, and corpus named by the contract, or register another researched package.",
        )?
        .providing(keys(&[
            CAP_TUNING,
            CAP_PATHET,
            CAP_CORPUS,
            CAP_REGISTER,
            CAP_DIRECTION,
        ])?),
        component(
            "neume.javanese.constructor.directional_teaching_route",
            ComponentKind::Constructor,
            Some(SORT_CONTEXT),
            SORT_ROUTE,
            "Construct the finite source-named teaching route without erasing register or direction.",
            "Use for the route `sanga.teaching.descent.to.5` in the declared corpus.",
            "Author a route with a distinct name and package when extending the corpus.",
        )?
        .requiring(keys(&[CAP_TUNING, CAP_PATHET, CAP_CORPUS, CAP_DIRECTION])?),
        component(
            "neume.javanese.constructor.returning_light_transition",
            ComponentKind::Constructor,
            Some(SORT_CONTEXT),
            SORT_TRANSITION,
            "Construct the scoped Returning Light teaching transition with one shared identity.",
            "Use only for the exact Sumarsam-based teaching corpus named by this component.",
            "Register another sourced package instead of relabeling this transition as a named irama or authenticated kendhang practice.",
        )?
        .requiring(keys(&[CAP_CORPUS])?)
        .providing(keys(&[CAP_TRANSITION, CAP_LEADERSHIP])?),
    ];
    contract.constraints = vec![
        component(
            "neume.javanese.constraint.exact_context_scope",
            ComponentKind::Constraint,
            Some(SORT_CLAIM),
            SORT_CLAIM,
            "Reject claims whose tuning, pathet, corpus, or enumerated subject falls outside the declared teaching context.",
            "Applies before any pathet evidence is issued.",
            "Name the supported context exactly, narrow the claim, or use a different researched package.",
        )?
        .requiring(keys(&[CAP_TUNING, CAP_PATHET, CAP_CORPUS])?),
        component(
            "neume.javanese.constraint.transition_scope_and_alignment",
            ComponentKind::Constraint,
            Some(SORT_TRANSITION),
            SORT_TRANSITION,
            "Require the exact transition corpus plus generic cycle, hierarchy-density, role, boundary, and leadership-capability certification.",
            "Applies to the Returning Light teaching profile at its authored complete-cycle section boundary.",
            "Correct the transition profile and role bindings, or use a separately sourced package.",
        )?
        .requiring(keys(&[CAP_TRANSITION, CAP_LEADERSHIP])?),
    ];
    contract.analyses = vec![
        component(
            "neume.javanese.analysis.bounded_pathet_evidence",
            ComponentKind::Analysis,
            Some(SORT_CLAIM),
            SORT_EVIDENCE,
            "Return evidence with source and modeling-limit identities still attached.",
            "Applies only after exact scope and directional-route validation.",
            "Inspect the scope diagnostic instead of treating rejected claims as absent data.",
        )?
        .requiring(keys(&[
            CAP_TUNING,
            CAP_PATHET,
            CAP_CORPUS,
            CAP_REGISTER,
            CAP_DIRECTION,
        ])?)
        .providing(keys(&[CAP_EVIDENCE])?),
        component(
            "neume.javanese.analysis.returning_light_transition_evidence",
            ComponentKind::Analysis,
            Some(SORT_TRANSITION),
            SORT_TRANSITION_EVIDENCE,
            "Prove that tempo, density, role, punctuation, and leadership scheduling retain one transition identity and unchanged package provenance.",
            "Applies after generic cyclic and scheduler evidence both validate the scoped profile.",
            "Treat any identity or provenance divergence as an invalid realization.",
        )?
        .requiring(keys(&[CAP_TRANSITION, CAP_LEADERSHIP])?)
        .providing(keys(&[CAP_TRANSITION_EVIDENCE])?),
    ];
    contract.diagnostics = vec![component(
        "neume.javanese.diagnostic.scope_or_route",
        ComponentKind::Diagnostic,
        Some(SORT_CLAIM),
        SORT_CLAIM,
        "Name the mismatched tuning, pathet, corpus, unsupported claim, or modal route diagnostic.",
        "Applies whenever context or route validation rejects a request.",
        "Correct the named identity or supply a separately sourced package rather than broadening this one.",
    )?];

    contract.provenance = Provenance {
        authors: vec!["The neume contributors".into()],
        attribution: vec![
            "The software model is a narrow teaching aid based chiefly on Barry Drummond's account of lessons with Sukamso. It does not authenticate a composition or stand in for study with practitioners.".into(),
        ],
        sources: vec![
            source(
                "neume.javanese.source.drummond_sukamso_2005",
                "Barry Drummond, Beginning Central Javanese Gender, based on lessons with Sukamso, 2005 edition.",
                "https://www.gamelan.org/library/sukamso_gender.pdf",
            )?,
            source(
                "neume.javanese.source.hastanto_1985",
                "Sri Hastanto, The Concept of Pathet in Central Javanese Gamelan Music, doctoral thesis, Durham University, 1985.",
                "http://etheses.dur.ac.uk/10680/",
            )?,
            source(
                "neume.javanese.source.ishida_2008",
                "Noriko Ishida, The Textures of Central Javanese Gamelan Music: Pre-notation and Its Discontents, Bijdragen tot de Taal-, Land- en Volkenkunde 164(4), 2008.",
                "https://www.jstor.org/stable/27868560",
            )?,
            source(
                "neume.javanese.source.sumarsam_theorizing",
                "Sumarsam, Theorizing About Music, Wesleyan University course notes, revised 2023.",
                "https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf",
            )?,
            source(
                "neume.javanese.source.sumarsam_temporal_density",
                "Sumarsam, Temporal and Density Flow in Javanese Gamelan, Wesleyan University course notes, revised 2023.",
                "https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf",
            )?,
        ],
    };
    contract.documentation = Documentation {
        overview: format!(
            "Use `{JAVANESE_PATHET_TUNING_ID}` with `{JAVANESE_PATHET_ID}` and `{JAVANESE_PATHET_CORPUS_ID}`. The implementation is in `neume-modal::javanese`; the example combines it with generic cyclic structure."
        ),
        tutorials: vec![
            "book/src/tutorials/07-javanese-gamelan/01-point-the-cycle.md".into(),
            "book/src/tutorials/07-javanese-gamelan/03-tempo-density-and-irama.md".into(),
            "examples/book/javanese/01-colotomic-cycle.neu".into(),
            "examples/book/javanese/03-cycle-and-tempo-study.neu".into(),
        ],
        reference: vec![
            "crates/neume-modal/src/javanese.rs".into(),
            "crates/neume-synth/src/tuning.rs".into(),
        ],
    };
    contract.modeling_limits = [
        (
            "neume.javanese.limit.no_standard_tuning",
            "The cents table is a Neume teaching coordinate, not a measurement of Sukamso's instruments, the Mills College ensemble, or a standard slendro tuning.",
        ),
        (
            "neume.javanese.limit.recognition_not_grammar",
            "The 2 1 6 5 mnemonic and tone tendencies are elementary recognition aids, not necessary or sufficient universal rules for slendro sanga.",
        ),
        (
            "neume.javanese.limit.no_complete_garap",
            "The package does not infer cengkok, instrument-specific garap, named irama, damping, full ensemble interaction, or contextual seleh interpretation.",
        ),
        (
            "neume.javanese.limit.relative_register_only",
            "Low, central, and high register functions are relative teaching regions, not orchestration prescriptions or measured instrument ranges.",
        ),
        (
            "neume.javanese.limit.finite_teaching_corpus",
            "Only enumerated claims and the source-named teaching route belong to this corpus. Other pathet, ensembles, repertoires, and performance claims are rejected.",
        ),
        (
            "neume.javanese.limit.transition_no_irama_equivalence",
            "The Returning Light transition is an original electronic teaching profile. Its coordinated ratios and cues are not equivalent to a named irama level.",
        ),
        (
            "neume.javanese.limit.transition_no_kendhang_idiom",
            "Leadership evidence proves that authored cue onsets coordinate software changes. It does not generate or authenticate kendhang technique, vocabulary, timing, or authority.",
        ),
        (
            "neume.javanese.limit.transition_electronic_roles",
            "Role entry, density, and punctuation changes apply to electronic stand-ins and do not prescribe Central Javanese instrumental behavior.",
        ),
    ]
    .into_iter()
    .map(|(name, description)| {
        Ok(ModelingLimit {
            key: key(name)?,
            description: description.into(),
        })
    })
    .collect::<Result<Vec<_>, JavanesePathetPackageError>>()?;
    contract.review = Some(PackageReview {
        model_scope: "Only the named slendro sanga teaching coordinate, finite Sukamso and Drummond source corpus, directional teaching route, and original Returning Light electronic transition declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "pathet".to_owned(),
                usage: "Used only as the exact cited teaching identity `central_javanese.slendro.sanga`; the package rejects claims outside its finite corpus.".to_owned(),
            },
            TerminologyNote {
                term: "slendro".to_owned(),
                usage: "Names the package's explicit software tuning coordinate and cited scope, not a standard tuning or measured instrument set.".to_owned(),
            },
            TerminologyNote {
                term: "Returning Light".to_owned(),
                usage: "An original electronic teaching-transition label internal to Neume, not a named irama level or authenticated kendhang practice.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct practitioner or community consultation is represented by this review. Attribution remains with the named authors and teachers in the cited publications, and the software model remains open to evidence-backed correction or removal.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-cyclic/src/javanese_package.rs".to_owned(),
            "crates/neume-book-tests/tests/javanese_transition_tutorial.rs".to_owned(),
            "book/src/tutorials/07-javanese-gamelan/01-point-the-cycle.md".to_owned(),
            "book/src/tutorials/07-javanese-gamelan/03-tempo-density-and-irama.md".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep the exact corpus, terminology, attribution, citations, scope rejections, modeling limits, and executable witnesses aligned; prioritize evidence-backed correction; remove the package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, and executable witnesses together after review under PACKAGE_REVIEW.md, and identify any affected attribution or terminology explicitly.".to_owned(),
        removal: "Remove the package from bundled use when material harm, unsupported claims, inadequate attribution, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
    applicability: &str,
    remediation: &str,
) -> Result<ComponentContract, JavanesePathetPackageError> {
    let mut contract =
        ComponentContract::new(key(name)?, kind, summary, applicability, remediation)
            .with_output_sort(key(output)?);
    if let Some(input) = input {
        contract = contract.with_input_sort(key(input)?);
    }
    Ok(contract)
}

fn source(
    name: &str,
    citation: &str,
    locator: &str,
) -> Result<SourceReference, JavanesePathetPackageError> {
    Ok(SourceReference {
        key: key(name)?,
        citation: citation.into(),
        locator: Some(locator.into()),
    })
}

fn keys(values: &[&str]) -> Result<Vec<StableKey>, JavanesePathetPackageError> {
    values.iter().map(|value| key(value)).collect()
}

fn key(value: &str) -> Result<StableKey, JavanesePathetPackageError> {
    StableKey::new(value).map_err(|error| JavanesePathetPackageError::Identity(error.to_string()))
}

fn package_id(value: &str) -> Result<PackageId, JavanesePathetPackageError> {
    PackageId::new(value).map_err(|error| JavanesePathetPackageError::Identity(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_requires_exact_context_and_preserves_research_boundaries() {
        let contract = javanese_pathet_teaching_package_contract().unwrap();
        assert_eq!(contract.id.as_str(), JAVANESE_PATHET_PACKAGE_ID);
        assert_eq!(
            contract.dependencies,
            vec![PackageDependency {
                package: PackageId::new(CYCLIC_PACKAGE_ID).unwrap(),
                version: CYCLIC_PACKAGE_VERSION,
            }]
        );
        assert!(contract.summary.contains(JAVANESE_PATHET_TUNING_ID));
        assert!(contract.summary.contains(JAVANESE_PATHET_ID));
        assert!(contract.summary.contains(JAVANESE_PATHET_CORPUS_ID));
        assert_eq!(contract.provenance.sources.len(), 5);
        assert_eq!(contract.modeling_limits.len(), 8);
        contract.review_record().expect("review record is complete");
    }

    #[test]
    fn evidence_requires_every_scope_and_structure_capability() {
        let contract = javanese_pathet_teaching_package_contract().unwrap();
        let evidence = &contract.analyses[0];
        for capability in [
            CAP_TUNING,
            CAP_PATHET,
            CAP_CORPUS,
            CAP_REGISTER,
            CAP_DIRECTION,
        ] {
            assert!(
                evidence
                    .requires
                    .iter()
                    .any(|required| required.as_str() == capability)
            );
        }
        assert!(
            evidence
                .provides
                .iter()
                .any(|provided| provided.as_str() == CAP_EVIDENCE)
        );
    }

    #[test]
    fn every_component_has_actionable_scope_and_remediation() {
        let contract = javanese_pathet_teaching_package_contract().unwrap();
        assert!(contract.components().all(|component| {
            !component.applicability.is_empty() && !component.remediation.is_empty()
        }));
    }

    #[test]
    fn transition_component_requires_leadership_and_preserves_scope() {
        let contract = javanese_pathet_teaching_package_contract().unwrap();
        let transition = &contract.constructors[2];
        assert!(
            transition
                .provides
                .iter()
                .any(|capability| capability.as_str() == CAP_LEADERSHIP)
        );
        let evidence = &contract.analyses[1];
        assert!(
            evidence
                .provides
                .iter()
                .any(|capability| capability.as_str() == CAP_TRANSITION_EVIDENCE)
        );
        assert!(
            contract
                .documentation
                .overview
                .contains(JAVANESE_PATHET_CORPUS_ID)
        );
    }
}
