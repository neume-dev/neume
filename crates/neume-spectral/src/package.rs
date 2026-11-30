//! Open package contract and research provenance.

use neume_package::{
    ComponentContract, ComponentKind, ComponentParameter, Consultation, CorrectionPolicy,
    Documentation, MaintainerResponsibility, ModelingLimit, ObjectSort, PackageContract,
    PackageDefinition, PackageId, PackageReview, PackageVersion, ParameterValueKind, Provenance,
    SourceReference, StableKey, TerminologyNote, Vocabulary,
};

use crate::dsl::{
    ANALYZE_FREQUENCIES, CONSTRUCT_PARTIAL, CONSTRUCT_PLAN, CONSTRUCT_POINT, CONSTRUCT_RATIO,
    CONSTRUCT_SONORITY, CONSTRUCT_SPECTRUM, CONSTRUCT_TRAJECTORY, REALIZE_EXACT, REALIZE_MIDI,
    TRANSFORM_RETUNE, with_components,
};

/// Canonical ratio/spectral package id.
pub const SPECTRAL_PACKAGE_ID: &str = "org.neume.ratio_spectral";
/// Current package-contract version.
pub const SPECTRAL_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);

const SORT_LATTICE: &str = "neume.spectral.sort.free_abelian_lattice_sonority";
const SORT_RATIO: &str = "neume.spectral.sort.ratio_sonority";
const SORT_EXACT_RATIO: &str = "neume.spectral.sort.exact_ratio";
const SORT_PARTIAL: &str = "neume.spectral.sort.partial";
const SORT_SPECTRUM: &str = "neume.spectral.sort.partial_spectrum";
const SORT_POINT: &str = "neume.spectral.sort.retuning_point";
const SORT_TRAJECTORY: &str = "neume.spectral.sort.retuning_trajectory";
/// Package sort containing a checked exact spectral realization plan.
pub const SPECTRAL_REALIZATION_PLAN_SORT: &str = "neume.spectral.sort.realization_plan";
const SORT_EXACT_RESULT: &str = "neume.spectral.sort.exact_ratio_realization";
const SORT_MIDI_RESULT: &str = "neume.spectral.sort.midi_approximation";

/// Package-contract construction failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpectralPackageError {
    /// A built-in identity was malformed.
    #[error("invalid ratio/spectral package identity: {0}")]
    Identity(String),
    /// A structural package value failed exact decoding.
    #[error("invalid ratio/spectral package value: {0}")]
    Wire(String),
}

/// Build the complete installable spectral package definition.
pub fn spectral_package_definition() -> Result<PackageDefinition, SpectralPackageError> {
    Ok(with_components(PackageDefinition::new(
        spectral_package_contract()?,
    )))
}

/// Build the public ratio/spectral package contract.
pub fn spectral_package_contract() -> Result<PackageContract, SpectralPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(SPECTRAL_PACKAGE_ID)
            .map_err(|error| SpectralPackageError::Identity(error.to_string()))?,
        SPECTRAL_PACKAGE_VERSION,
        "Exact free-abelian ratio lattices, partial spectra, capability-sensitive tuning realization, and explicit lossy approximation.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_LATTICE,
                "A finite sonority of prime-exponent points in an existing free-abelian group.",
            ),
            (
                SORT_EXACT_RATIO,
                "One reduced positive rational frequency or linear amplitude value.",
            ),
            (
                SORT_RATIO,
                "A canonical finite set of exact positive frequency ratios.",
            ),
            (
                SORT_PARTIAL,
                "One indexed partial with exact frequency and amplitude ratios.",
            ),
            (
                SORT_SPECTRUM,
                "Explicitly indexed harmonic or inharmonic partials with exact amplitudes.",
            ),
            (
                SORT_POINT,
                "One tick-indexed exact sonority in a retuning process.",
            ),
            (
                SORT_TRAJECTORY,
                "A cardinality-stable sequence of exact ratio sonorities in continuous time.",
            ),
            (
                SPECTRAL_REALIZATION_PLAN_SORT,
                "An exact spectrum or sonority, reference pitch, approximation criterion, amplitudes, and optional retuning trajectory.",
            ),
            (
                SORT_EXACT_RESULT,
                "Per-entity exact-ratio events and optional retuning controls.",
            ),
            (
                SORT_MIDI_RESULT,
                "Fixed MIDI notes with retained source ratios, criterion, and signed error.",
            ),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, SpectralPackageError>>()?,
    };
    contract.constructors.extend([
        component(
            CONSTRUCT_RATIO,
            ComponentKind::Constructor,
            None,
            SORT_EXACT_RATIO,
            "Construct one reduced exact positive ratio.",
        )?,
        component(
            CONSTRUCT_SONORITY,
            ComponentKind::Constructor,
            None,
            SORT_RATIO,
            "Construct a canonical exact ratio sonority.",
        )?,
        component(
            CONSTRUCT_PARTIAL,
            ComponentKind::Constructor,
            Some(SORT_EXACT_RATIO),
            SORT_PARTIAL,
            "Construct one indexed partial with exact frequency and amplitude.",
        )?,
        component(
            CONSTRUCT_SPECTRUM,
            ComponentKind::Constructor,
            None,
            SORT_SPECTRUM,
            "Construct indexed exact harmonic or inharmonic partial data.",
        )?,
        component(
            CONSTRUCT_POINT,
            ComponentKind::Constructor,
            None,
            SORT_POINT,
            "Construct one exact tick-indexed retuning point.",
        )?,
        component(
            CONSTRUCT_TRAJECTORY,
            ComponentKind::Constructor,
            None,
            SORT_TRAJECTORY,
            "Construct a cardinality-stable exact retuning trajectory.",
        )?,
        component(
            CONSTRUCT_PLAN,
            ComponentKind::Constructor,
            Some(SORT_SPECTRUM),
            SPECTRAL_REALIZATION_PLAN_SORT,
            "Construct an exact spectral realization plan from a spectrum or ratio sonority.",
        )?,
    ]);
    contract.analyses.push(component(
        ANALYZE_FREQUENCIES,
        ComponentKind::Analysis,
        Some(SORT_SPECTRUM),
        SORT_RATIO,
        "Project partial frequency ratios while retaining the source spectrum.",
    )?);
    contract.typed_transforms.push(component(
        TRANSFORM_RETUNE,
        ComponentKind::TypedTransform,
        Some(SPECTRAL_REALIZATION_PLAN_SORT),
        SPECTRAL_REALIZATION_PLAN_SORT,
        "Attach cardinality-stable exact per-entity retuning to a plan.",
    )?);
    contract.realizers.extend([
        component(
            REALIZE_EXACT,
            ComponentKind::Realizer,
            Some(SPECTRAL_REALIZATION_PLAN_SORT),
            SORT_EXACT_RESULT,
            "Realize exact ratios when the selected instrument supports independent tuning.",
        )?,
        component(
            REALIZE_MIDI,
            ComponentKind::Realizer,
            Some(SPECTRAL_REALIZATION_PLAN_SORT),
            SORT_MIDI_RESULT,
            "Apply the named nearest-12-EDO bridge and retain signed error evidence.",
        )?,
    ]);
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "Just-intonation lattice and spectral-composition models are package-specific analytical tools; no universal tuning or cultural ownership is claimed.".to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.spectral.source.grisey_2000")?,
                citation: "Gérard Grisey, “Did You Say Spectral?”, translated by Joshua Fineberg, Contemporary Music Review 19/3 (2000), 1-3.".to_owned(),
                locator: Some("https://doi.org/10.1080/07494460000640311".to_owned()),
            },
            SourceReference {
                key: key("neume.spectral.source.sethares_1993")?,
                citation: "William A. Sethares, “Local Consonance and the Relationship Between Timbre and Scale,” Journal of the Acoustical Society of America 94/3 (1993), 1218-1228.".to_owned(),
                locator: Some("https://doi.org/10.1121/1.408175".to_owned()),
            },
            SourceReference {
                key: key("neume.spectral.source.free_abelian")?,
                citation: "Neume's law-checked free-abelian Z^n instance, with octave quotient explicitly excluded from the bare carrier.".to_owned(),
                locator: Some("crates/neume-cat/src/instances/free_abelian.rs".to_owned()),
            },
        ],
    };
    contract.documentation = Documentation {
        overview: "Exact ratios remain structural through candidate selection. Instrument capabilities decide whether the exact or explicitly approximated target is reachable.".to_owned(),
        tutorials: vec!["book/src/tutorials/14-spectral/index.md".to_owned()],
        reference: vec![
            "crates/neume-spectral/src/ratio.rs".to_owned(),
            "crates/neume-spectral/src/spectrum.rs".to_owned(),
            "crates/neume-spectral/src/realize.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        ModelingLimit {
            key: key("neume.spectral.limit.no_perceptual_equivalence")?,
            description: "Ratio equality is mathematical; the package does not claim perceptual equivalence, consonance, or tuning preference.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.spectral.limit.finite_u64_ratio")?,
            description: "Exact realized numerator and denominator values are bounded by the existing u64 TuningRatio carrier; overflow is diagnosed.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.spectral.limit.midi_bridge")?,
            description: "MIDI appears only in a named nearest-12-EDO approximation bridge whose criterion and signed error are mandatory evidence.".to_owned(),
        },
        ModelingLimit {
            key: key("neume.spectral.limit.partial_amplitude")?,
            description: "Partial amplitudes are exact positive linear ratios; phase, noise, bandwidth, envelopes, and room acoustics are outside this package.".to_owned(),
        },
    ];
    contract.review = Some(PackageReview {
        model_scope: "The exact finite ratio-lattice, partial-spectrum, cardinality-stable retuning, capability-sensitive realization, and named nearest-12-EDO approximation model declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "spectral".to_owned(),
                usage: "The package's finite exact partial and ratio structures informed by the cited sources, not a complete definition of spectral composition or perception.".to_owned(),
            },
            TerminologyNote {
                term: "exact ratio".to_owned(),
                usage: "Mathematical equality in the package carrier; it does not assert perceptual equivalence, consonance, or tuning preference.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct composer, acoustician, or practitioner consultation is represented by this review. The model remains bounded to cited publications, law-checked carriers, executable fixtures, and stated limits.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-spectral/tests/spectral_package.rs".to_owned(),
            "crates/neume-spectral/tests/realization.rs".to_owned(),
            "crates/neume-spectral/tests/editable_views.rs".to_owned(),
            "book/src/tutorials/14-spectral/index.md".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep mathematical claims, terminology, citations, capability boundaries, approximation evidence, limits, and executable witnesses aligned; evaluate corrections; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, categorical checks, and executable witnesses together after review under PACKAGE_REVIEW.md.".to_owned(),
        removal: "Remove the package from the bundled assembly when material harm, unsupported claims, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: Option<&str>,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, SpectralPackageError> {
    let applicability = input.map_or_else(
        || format!("Constructs exact ratio/spectral material of sort `{output}`."),
        |input| {
            format!(
                "Applies to exact ratio/spectral material of sort `{input}` and produces `{output}`."
            )
        },
    );
    let remediation = input.map_or_else(
        || "Supply the documented exact ratios, prime exponents, or partial data.".to_owned(),
        |input| {
            format!(
                "Supply a structurally valid `{input}` value and an explicit target capability or approximation policy when required."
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

fn component_parameters(component: &str) -> Result<Vec<ComponentParameter>, SpectralPackageError> {
    let required = |name: &str,
                    value_kind: ParameterValueKind,
                    summary: &str|
     -> Result<ComponentParameter, SpectralPackageError> {
        Ok(ComponentParameter::required(
            key(name)?,
            value_kind,
            summary,
        ))
    };
    match component {
        CONSTRUCT_RATIO => Ok(vec![required(
            "over",
            ParameterValueKind::Integer,
            "Positive denominator; the primary integer input is the numerator.",
        )?]),
        CONSTRUCT_PARTIAL => Ok(vec![
            required(
                "amplitude",
                ParameterValueKind::Sort(key(SORT_EXACT_RATIO)?),
                "Exact positive linear amplitude ratio.",
            )?,
            required(
                "index",
                ParameterValueKind::Integer,
                "Positive stable partial index.",
            )?,
        ]),
        CONSTRUCT_POINT => Ok(vec![required(
            "tick",
            ParameterValueKind::Integer,
            "Absolute process tick for this exact sonority.",
        )?]),
        CONSTRUCT_PLAN => Ok(vec![required(
            "reference_midi",
            ParameterValueKind::Integer,
            "MIDI reference used only by the named lossy approximation bridge.",
        )?]),
        TRANSFORM_RETUNE => Ok(vec![required(
            "trajectory",
            ParameterValueKind::Sort(key(SORT_TRAJECTORY)?),
            "Exact cardinality-stable retuning trajectory beginning at the source sonority.",
        )?]),
        CONSTRUCT_SONORITY | CONSTRUCT_SPECTRUM | CONSTRUCT_TRAJECTORY | ANALYZE_FREQUENCIES
        | REALIZE_EXACT | REALIZE_MIDI => Ok(Vec::new()),
        _ => Err(SpectralPackageError::Identity(format!(
            "completion metadata missing for `{component}`"
        ))),
    }
}

fn key(value: &str) -> Result<StableKey, SpectralPackageError> {
    StableKey::new(value).map_err(|error| SpectralPackageError::Identity(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_names_exact_and_approximate_realizers_separately() {
        let contract = spectral_package_contract().unwrap();
        assert_eq!(contract.id.as_str(), SPECTRAL_PACKAGE_ID);
        assert_eq!(contract.realizers.len(), 2);
        assert!(
            contract.realizers.iter().any(|component| {
                component.key.as_str() == "neume.spectral.realizer.exact_ratio"
            })
        );
        assert!(contract.realizers.iter().any(|component| {
            component.key.as_str() == "neume.spectral.realizer.midi_approximation"
        }));
        assert_eq!(contract.provenance.sources.len(), 3);
        assert_eq!(contract.modeling_limits.len(), 4);
        contract.review_record().expect("review record is complete");
    }
}
