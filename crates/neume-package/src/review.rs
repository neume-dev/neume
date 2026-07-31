//! Validation and immutable projection of package review records.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::{
    Consultation, CorrectionPolicy, MaintainerResponsibility, ModelingLimit, PackageContract,
    PackageId, PackageReview, PackageVersion, Provenance, SourceReference, TerminologyNote,
};

/// Complete immutable projection of one package review.
///
/// Collections are sorted canonically so equivalent contracts produce equal
/// records regardless of authoring order. The projection deliberately carries
/// the existing provenance and modeling-limit values instead of introducing a
/// parallel metadata authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageReviewRecord {
    /// Canonical package identity.
    pub package: PackageId,
    /// Exact reviewed package version.
    pub version: PackageVersion,
    /// Positive statement of the software model under review.
    pub model_scope: String,
    /// Existing package provenance, canonically ordered.
    pub provenance: Provenance,
    /// Existing package modeling limits, canonically ordered.
    pub modeling_limits: Vec<ModelingLimit>,
    /// Reviewed package-local terminology, canonically ordered.
    pub terminology: Vec<TerminologyNote>,
    /// Consultation evidence or an explicit statement that none is recorded.
    pub consultation: Consultation,
    /// Package implementation and bundled-data license.
    pub license: String,
    /// Executable witnesses, canonically ordered.
    pub fixtures: Vec<String>,
    /// Maintainer responsibilities, canonically ordered.
    pub maintainers: Vec<MaintainerResponsibility>,
    /// Correction and removal process.
    pub correction_policy: CorrectionPolicy,
}

impl PackageContract {
    /// Validate and project this contract's complete review record.
    ///
    /// The review reuses this contract's provenance and modeling limits. It
    /// cannot stand in for them, and it never represents complete cultural or
    /// scholarly authority.
    pub fn review_record(&self) -> Result<PackageReviewRecord, PackageReviewError> {
        let review = self
            .review
            .as_ref()
            .ok_or_else(|| PackageReviewError::MissingReview {
                package: self.id.clone(),
            })?;
        validate_contract_review(self, review)?;

        let mut provenance = self.provenance.clone();
        provenance.authors.sort();
        provenance.attribution.sort();
        provenance.sources.sort_by(|left, right| {
            (&left.key, &left.citation, &left.locator).cmp(&(
                &right.key,
                &right.citation,
                &right.locator,
            ))
        });
        let mut modeling_limits = self.modeling_limits.clone();
        modeling_limits.sort_by(|left, right| left.key.cmp(&right.key));
        let mut terminology = review.terminology.clone();
        terminology
            .sort_by(|left, right| (&left.term, &left.usage).cmp(&(&right.term, &right.usage)));
        let mut fixtures = review.fixtures.clone();
        fixtures.sort();
        let mut maintainers = review.maintainers.clone();
        maintainers.sort_by(|left, right| {
            (&left.maintainer, &left.responsibility)
                .cmp(&(&right.maintainer, &right.responsibility))
        });

        Ok(PackageReviewRecord {
            package: self.id.clone(),
            version: self.version,
            model_scope: review.model_scope.clone(),
            provenance,
            modeling_limits,
            terminology,
            consultation: review.consultation.clone(),
            license: review.license.clone(),
            fixtures,
            maintainers,
            correction_policy: review.correction_policy.clone(),
        })
    }
}

fn validate_contract_review(
    contract: &PackageContract,
    review: &PackageReview,
) -> Result<(), PackageReviewError> {
    require_text(&contract.id, "review model scope", &review.model_scope)?;
    require_nonempty(
        &contract.id,
        "provenance authors",
        &contract.provenance.authors,
    )?;
    validate_texts(
        &contract.id,
        "provenance author",
        &contract.provenance.authors,
    )?;
    require_nonempty(
        &contract.id,
        "provenance attribution",
        &contract.provenance.attribution,
    )?;
    validate_texts(
        &contract.id,
        "provenance attribution",
        &contract.provenance.attribution,
    )?;
    require_nonempty(
        &contract.id,
        "provenance sources",
        &contract.provenance.sources,
    )?;
    validate_sources(&contract.id, &contract.provenance.sources)?;
    require_nonempty(&contract.id, "modeling limits", &contract.modeling_limits)?;
    validate_limits(&contract.id, &contract.modeling_limits)?;
    require_nonempty(&contract.id, "review terminology", &review.terminology)?;
    validate_terminology(&contract.id, &review.terminology)?;
    validate_consultation(&contract.id, &review.consultation)?;
    require_text(&contract.id, "review license", &review.license)?;
    require_nonempty(&contract.id, "review fixtures", &review.fixtures)?;
    validate_unique_texts(&contract.id, "review fixture", &review.fixtures)?;
    require_nonempty(&contract.id, "review maintainers", &review.maintainers)?;
    validate_maintainers(&contract.id, &review.maintainers)?;
    require_text(
        &contract.id,
        "review correction route",
        &review.correction_policy.route,
    )?;
    require_text(
        &contract.id,
        "review correction process",
        &review.correction_policy.correction,
    )?;
    require_text(
        &contract.id,
        "review removal process",
        &review.correction_policy.removal,
    )?;
    Ok(())
}

fn validate_sources(
    package: &PackageId,
    sources: &[SourceReference],
) -> Result<(), PackageReviewError> {
    let mut seen = BTreeSet::new();
    for source in sources {
        require_text(package, "provenance source citation", &source.citation)?;
        if let Some(locator) = &source.locator {
            require_text(package, "provenance source locator", locator)?;
        }
        if !seen.insert(source.key.clone()) {
            return Err(PackageReviewError::DuplicateEntry {
                package: package.clone(),
                field: "provenance source key",
                value: source.key.as_str().to_owned(),
            });
        }
    }
    Ok(())
}

fn validate_limits(
    package: &PackageId,
    limits: &[ModelingLimit],
) -> Result<(), PackageReviewError> {
    let mut seen = BTreeSet::new();
    for limit in limits {
        require_text(package, "modeling limit description", &limit.description)?;
        if !seen.insert(limit.key.clone()) {
            return Err(PackageReviewError::DuplicateEntry {
                package: package.clone(),
                field: "modeling limit key",
                value: limit.key.as_str().to_owned(),
            });
        }
    }
    Ok(())
}

fn validate_terminology(
    package: &PackageId,
    terminology: &[TerminologyNote],
) -> Result<(), PackageReviewError> {
    let mut seen = BTreeSet::new();
    for note in terminology {
        require_text(package, "review terminology term", &note.term)?;
        require_text(package, "review terminology usage", &note.usage)?;
        if !seen.insert(note.term.trim()) {
            return Err(PackageReviewError::DuplicateEntry {
                package: package.clone(),
                field: "review terminology term",
                value: note.term.clone(),
            });
        }
    }
    Ok(())
}

fn validate_consultation(
    package: &PackageId,
    consultation: &Consultation,
) -> Result<(), PackageReviewError> {
    match consultation {
        Consultation::Unreviewed => Err(PackageReviewError::UnreviewedConsultation {
            package: package.clone(),
        }),
        Consultation::NotRecorded { rationale } => {
            require_text(package, "review consultation rationale", rationale)
        }
        Consultation::Documented { notes } => {
            require_nonempty(package, "review consultation notes", notes)?;
            validate_unique_texts(package, "review consultation note", notes)
        }
    }
}

fn validate_maintainers(
    package: &PackageId,
    maintainers: &[MaintainerResponsibility],
) -> Result<(), PackageReviewError> {
    let mut seen = BTreeSet::new();
    for responsibility in maintainers {
        require_text(package, "review maintainer", &responsibility.maintainer)?;
        require_text(
            package,
            "review maintainer responsibility",
            &responsibility.responsibility,
        )?;
        if !seen.insert(responsibility.maintainer.trim()) {
            return Err(PackageReviewError::DuplicateEntry {
                package: package.clone(),
                field: "review maintainer",
                value: responsibility.maintainer.clone(),
            });
        }
    }
    Ok(())
}

fn validate_texts(
    package: &PackageId,
    field: &'static str,
    values: &[String],
) -> Result<(), PackageReviewError> {
    for value in values {
        require_text(package, field, value)?;
    }
    Ok(())
}

fn validate_unique_texts(
    package: &PackageId,
    field: &'static str,
    values: &[String],
) -> Result<(), PackageReviewError> {
    let mut seen = BTreeSet::new();
    for value in values {
        require_text(package, field, value)?;
        if !seen.insert(value.trim()) {
            return Err(PackageReviewError::DuplicateEntry {
                package: package.clone(),
                field,
                value: value.clone(),
            });
        }
    }
    Ok(())
}

fn require_nonempty<T>(
    package: &PackageId,
    field: &'static str,
    values: &[T],
) -> Result<(), PackageReviewError> {
    if values.is_empty() {
        Err(PackageReviewError::MissingField {
            package: package.clone(),
            field,
        })
    } else {
        Ok(())
    }
}

fn require_text(
    package: &PackageId,
    field: &'static str,
    value: &str,
) -> Result<(), PackageReviewError> {
    if value.trim().is_empty() {
        Err(PackageReviewError::MissingField {
            package: package.clone(),
            field,
        })
    } else {
        Ok(())
    }
}

/// Failure to produce a complete package review record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageReviewError {
    /// The package has no declared review metadata.
    MissingReview {
        /// Package whose review is absent.
        package: PackageId,
    },
    /// A required review or contract field was absent or blank.
    MissingField {
        /// Package containing the incomplete record.
        package: PackageId,
        /// Missing field.
        field: &'static str,
    },
    /// Consultation was left in the default unreviewed state.
    UnreviewedConsultation {
        /// Package containing the incomplete consultation record.
        package: PackageId,
    },
    /// A field that must be unique contained the same value twice.
    DuplicateEntry {
        /// Package containing the duplicate.
        package: PackageId,
        /// Duplicate field.
        field: &'static str,
        /// Repeated value.
        value: String,
    },
}

impl fmt::Display for PackageReviewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingReview { package } => {
                write!(formatter, "package `{package}` has no review record")
            }
            Self::MissingField { package, field } => {
                write!(formatter, "package `{package}` review is missing `{field}`")
            }
            Self::UnreviewedConsultation { package } => write!(
                formatter,
                "package `{package}` review has no consultation decision"
            ),
            Self::DuplicateEntry {
                package,
                field,
                value,
            } => write!(
                formatter,
                "package `{package}` review repeats `{field}` value `{value}`"
            ),
        }
    }
}

impl Error for PackageReviewError {}
