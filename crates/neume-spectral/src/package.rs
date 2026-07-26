//! Open package contract and research provenance.

use neume_package::{
    ComponentContract, ComponentKind, Documentation, ModelingLimit, ObjectSort, PackageContract,
    PackageId, PackageVersion, Provenance, SourceReference, StableKey, Vocabulary,
};

/// Canonical ratio/spectral package id.
pub const SPECTRAL_PACKAGE_ID: &str = "org.neume.ratio-spectral";
/// Current package-contract version.
pub const SPECTRAL_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);

const SORT_LATTICE: &str = "neume.spectral.sort.free_abelian_lattice_sonority";
const SORT_RATIO: &str = "neume.spectral.sort.ratio_sonority";
const SORT_SPECTRUM: &str = "neume.spectral.sort.partial_spectrum";
const SORT_TRAJECTORY: &str = "neume.spectral.sort.retuning_trajectory";
const SORT_EXACT_RESULT: &str = "neume.spectral.sort.exact_ratio_realization";
const SORT_MIDI_RESULT: &str = "neume.spectral.sort.midi_approximation";

/// Package-contract construction failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpectralPackageError {
    /// A built-in identity was malformed.
    #[error("invalid ratio/spectral package identity: {0}")]
    Identity(String),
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
                SORT_RATIO,
                "A canonical finite set of exact positive frequency ratios.",
            ),
            (
                SORT_SPECTRUM,
                "Explicitly indexed harmonic or inharmonic partials with exact amplitudes.",
            ),
            (
                SORT_TRAJECTORY,
                "A cardinality-stable sequence of exact ratio sonorities in continuous time.",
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
            "neume.spectral.constructor.lattice_sonority",
            ComponentKind::Constructor,
            None,
            SORT_LATTICE,
            "Construct a prime-basis sonority without quotienting or temperament.",
        )?,
        component(
            "neume.spectral.constructor.partial_spectrum",
            ComponentKind::Constructor,
            None,
            SORT_SPECTRUM,
            "Construct indexed exact harmonic or inharmonic partial data.",
        )?,
    ]);
    contract.analyses.push(component(
        "neume.spectral.analysis.partial_frequencies",
        ComponentKind::Analysis,
        Some(SORT_SPECTRUM),
        SORT_RATIO,
        "Project partial frequency ratios while retaining the source spectrum.",
    )?);
    contract.typed_transforms.push(component(
        "neume.spectral.transform.retune",
        ComponentKind::TypedTransform,
        Some(SORT_RATIO),
        SORT_TRAJECTORY,
        "Describe cardinality-stable exact per-entity retuning.",
    )?);
    contract.realizers.extend([
        component(
            "neume.spectral.realizer.exact_ratio",
            ComponentKind::Realizer,
            Some(SORT_RATIO),
            SORT_EXACT_RESULT,
            "Realize exact ratios when the selected instrument supports independent tuning.",
        )?,
        component(
            "neume.spectral.realizer.midi_approximation",
            ComponentKind::Realizer,
            Some(SORT_RATIO),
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
                citation: "Gérard Grisey, “Did You Say Spectral?”, translated by Joshua Fineberg, Contemporary Music Review 19/3 (2000), 1–3.".to_owned(),
                locator: Some("https://doi.org/10.1080/07494460000640311".to_owned()),
            },
            SourceReference {
                key: key("neume.spectral.source.sethares_1993")?,
                citation: "William A. Sethares, “Local Consonance and the Relationship Between Timbre and Scale,” Journal of the Acoustical Society of America 94/3 (1993), 1218–1228.".to_owned(),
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
        tutorials: vec!["book/src/tutorials/spectral.md".to_owned()],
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
    Ok(contract)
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
    Ok(component)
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
    }
}
