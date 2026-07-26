//! Structural package declarations.

use neume_cat::registration::StableKey;
use serde::{Deserialize, Serialize};

use crate::{ModelEvidenceRequirement, PackageId, PackageVersion};

/// Exact dependency on another package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageDependency {
    /// Required package.
    pub package: PackageId,
    /// Required exact version.
    pub version: PackageVersion,
}

/// Theory dependency and its package provider.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TheoryDependency {
    /// Stable theory key.
    pub theory: StableKey,
    /// Package expected to provide it.
    pub provider: PackageDependency,
}

/// Model dependency and required capabilities.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelDependency {
    /// Stable theory key.
    pub theory: StableKey,
    /// Stable model key.
    pub model: StableKey,
    /// Package expected to provide it.
    pub provider: PackageDependency,
    /// Capabilities that model must advertise as supported.
    pub required_capabilities: Vec<StableKey>,
}

/// Kind of public package component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    /// Constructor for a declared object sort.
    Constructor,
    /// Surface notation parser or renderer.
    Notation,
    /// Sort-preserving or sort-changing transformation.
    TypedTransform,
    /// Derived observation.
    Analysis,
    /// Admissibility predicate.
    Constraint,
    /// Deterministic choice policy.
    Policy,
    /// Lowering into realized events or another output representation.
    Realizer,
    /// Domain-specific diagnostic producer.
    Diagnostic,
}

impl ComponentKind {
    /// Stable projection name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Constructor => "constructor",
            Self::Notation => "notation",
            Self::TypedTransform => "typed_transform",
            Self::Analysis => "analysis",
            Self::Constraint => "constraint",
            Self::Policy => "policy",
            Self::Realizer => "realizer",
            Self::Diagnostic => "diagnostic",
        }
    }
}

/// Value shape accepted by a public component parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterValueKind {
    /// Boolean flag.
    Boolean,
    /// Signed integral value.
    Integer,
    /// UTF-8 text value.
    Text,
    /// Value inhabiting a package-declared sort.
    Sort(StableKey),
}

/// Composer-facing metadata for one named component parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentParameter {
    /// Stable parameter key as written in structured requests.
    pub key: StableKey,
    /// Accepted value shape.
    pub value_kind: ParameterValueKind,
    /// Whether the caller must supply the parameter.
    pub required: bool,
    /// Human-readable purpose and constraints.
    pub summary: String,
}

impl ComponentParameter {
    /// Construct required parameter metadata.
    #[must_use]
    pub fn required(
        key: StableKey,
        value_kind: ParameterValueKind,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            key,
            value_kind,
            required: true,
            summary: summary.into(),
        }
    }

    /// Construct optional parameter metadata.
    #[must_use]
    pub fn optional(
        key: StableKey,
        value_kind: ParameterValueKind,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            key,
            value_kind,
            required: false,
            summary: summary.into(),
        }
    }
}

/// One object sort introduced by a package vocabulary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectSort {
    /// Globally stable sort key.
    pub key: StableKey,
    /// Human-readable semantic description.
    pub description: String,
}

/// Open vocabulary introduced by a package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vocabulary {
    /// Novel object sorts.
    pub object_sorts: Vec<ObjectSort>,
}

/// Structural contract for one implemented extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentContract {
    /// Globally stable component key.
    pub key: StableKey,
    /// Extension category.
    pub kind: ComponentKind,
    /// Input sort, when the component consumes a value.
    pub input_sort: Option<StableKey>,
    /// Output sort, when the component produces a value.
    pub output_sort: Option<StableKey>,
    /// Capabilities required before this component can be registered.
    pub requires: Vec<StableKey>,
    /// Capabilities supplied by this component.
    pub provides: Vec<StableKey>,
    /// Typed named parameters exposed to composers and tooling.
    pub parameters: Vec<ComponentParameter>,
    /// Human-readable contract summary.
    pub summary: String,
    /// Composer-facing explanation of the musical situations and values to
    /// which this component applies.
    pub applicability: String,
    /// Package-authored action for correcting an inapplicable or rejected
    /// invocation.
    pub remediation: String,
}

impl ComponentContract {
    /// Construct a component contract.
    #[must_use]
    pub fn new(
        key: StableKey,
        kind: ComponentKind,
        summary: impl Into<String>,
        applicability: impl Into<String>,
        remediation: impl Into<String>,
    ) -> Self {
        Self {
            key,
            kind,
            input_sort: None,
            output_sort: None,
            requires: Vec::new(),
            provides: Vec::new(),
            parameters: Vec::new(),
            summary: summary.into(),
            applicability: applicability.into(),
            remediation: remediation.into(),
        }
    }

    /// Declare an input sort.
    #[must_use]
    pub fn with_input_sort(mut self, sort: StableKey) -> Self {
        self.input_sort = Some(sort);
        self
    }

    /// Declare an output sort.
    #[must_use]
    pub fn with_output_sort(mut self, sort: StableKey) -> Self {
        self.output_sort = Some(sort);
        self
    }

    /// Declare required capabilities.
    #[must_use]
    pub fn requiring(mut self, capabilities: impl Into<Vec<StableKey>>) -> Self {
        self.requires = capabilities.into();
        self
    }

    /// Declare provided capabilities.
    #[must_use]
    pub fn providing(mut self, capabilities: impl Into<Vec<StableKey>>) -> Self {
        self.provides = capabilities.into();
        self
    }

    /// Declare composer-facing named parameters.
    #[must_use]
    pub fn with_parameters(mut self, parameters: impl Into<Vec<ComponentParameter>>) -> Self {
        self.parameters = parameters.into();
        self
    }
}

/// Package documentation entry points.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Documentation {
    /// Short package overview.
    pub overview: String,
    /// Tutorial references.
    pub tutorials: Vec<String>,
    /// Reference-documentation links or paths.
    pub reference: Vec<String>,
}

/// One explicit boundary of the package's model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelingLimit {
    /// Stable limit key.
    pub key: StableKey,
    /// What is not represented or guaranteed.
    pub description: String,
}

/// Bibliographic or archival source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceReference {
    /// Stable source identity.
    pub key: StableKey,
    /// Human-readable citation.
    pub citation: String,
    /// Optional locator such as DOI, URL, or shelf mark.
    pub locator: Option<String>,
}

/// Package provenance and interpretive responsibility.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenance {
    /// Package authors or maintainers.
    pub authors: Vec<String>,
    /// Cultural/community attribution.
    pub attribution: Vec<String>,
    /// Sources supporting the model.
    pub sources: Vec<SourceReference>,
}

/// Complete structural package contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageContract {
    /// Canonical package identity.
    pub id: PackageId,
    /// Exact package version.
    pub version: PackageVersion,
    /// Human-readable purpose.
    pub summary: String,
    /// Exact ordinary package dependencies.
    pub dependencies: Vec<PackageDependency>,
    /// Required theories.
    pub theory_dependencies: Vec<TheoryDependency>,
    /// Required models and capabilities.
    pub model_dependencies: Vec<ModelDependency>,
    /// Open package vocabulary.
    pub vocabulary: Vocabulary,
    /// Constructors.
    pub constructors: Vec<ComponentContract>,
    /// Surface notation components.
    pub notation: Vec<ComponentContract>,
    /// Typed transforms.
    pub typed_transforms: Vec<ComponentContract>,
    /// Analyses.
    pub analyses: Vec<ComponentContract>,
    /// Constraints.
    pub constraints: Vec<ComponentContract>,
    /// Policies.
    pub policies: Vec<ComponentContract>,
    /// Realizers.
    pub realizers: Vec<ComponentContract>,
    /// Diagnostics.
    pub diagnostics: Vec<ComponentContract>,
    /// Required categorical evidence.
    pub model_evidence: Vec<ModelEvidenceRequirement>,
    /// Provenance and sources.
    pub provenance: Provenance,
    /// Documentation entry points.
    pub documentation: Documentation,
    /// Explicit modeling limitations.
    pub modeling_limits: Vec<ModelingLimit>,
}

impl PackageContract {
    /// Construct an empty, extensible contract.
    #[must_use]
    pub fn new(id: PackageId, version: PackageVersion, summary: impl Into<String>) -> Self {
        Self {
            id,
            version,
            summary: summary.into(),
            dependencies: Vec::new(),
            theory_dependencies: Vec::new(),
            model_dependencies: Vec::new(),
            vocabulary: Vocabulary::default(),
            constructors: Vec::new(),
            notation: Vec::new(),
            typed_transforms: Vec::new(),
            analyses: Vec::new(),
            constraints: Vec::new(),
            policies: Vec::new(),
            realizers: Vec::new(),
            diagnostics: Vec::new(),
            model_evidence: Vec::new(),
            provenance: Provenance::default(),
            documentation: Documentation::default(),
            modeling_limits: Vec::new(),
        }
    }

    /// Iterate over every component in deterministic category order.
    pub fn components(&self) -> impl Iterator<Item = &ComponentContract> {
        self.constructors
            .iter()
            .chain(&self.notation)
            .chain(&self.typed_transforms)
            .chain(&self.analyses)
            .chain(&self.constraints)
            .chain(&self.policies)
            .chain(&self.realizers)
            .chain(&self.diagnostics)
    }
}
