//! Control-side validation and immutable registry snapshots.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

use neume_cat::registration::{DeclaredAvailability, RegistryReadyModel};

use crate::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    FailedModelEvidence, ModelEvidenceFingerprint, PackageContract, PackageDependency, PackageId,
    PackageReviewError, PackageReviewRecord, PackageValue, PackageVersion, ParameterValueKind,
    RegistryId, StableKey, ready_model_fingerprint,
};

/// Complete package implementation submitted to a registry.
///
/// A definition deliberately has no unchecked model-declaration entry point:
/// successful evidence must implement the sealed [`RegistryReadyModel`] trait.
pub struct PackageDefinition {
    contract: PackageContract,
    implementations: BTreeMap<StableKey, Arc<dyn ComponentImplementation>>,
    duplicate_implementations: BTreeSet<StableKey>,
    ready_models: Vec<Arc<dyn RegistryReadyModel>>,
    failed_models: Vec<FailedModelEvidence>,
}

impl PackageDefinition {
    /// Start a definition for a structural contract.
    #[must_use]
    pub fn new(contract: PackageContract) -> Self {
        Self {
            contract,
            implementations: BTreeMap::new(),
            duplicate_implementations: BTreeSet::new(),
            ready_models: Vec::new(),
            failed_models: Vec::new(),
        }
    }

    /// Install a package component through the public open dispatch trait.
    #[must_use]
    pub fn with_component(mut self, implementation: impl ComponentImplementation) -> Self {
        let key = implementation.key();
        if self
            .implementations
            .insert(key.clone(), Arc::new(implementation))
            .is_some()
        {
            self.duplicate_implementations.insert(key);
        }
        self
    }

    /// Attach sealed, control-certified model evidence.
    #[must_use]
    pub fn with_ready_model(mut self, model: impl RegistryReadyModel + 'static) -> Self {
        self.ready_models.push(Arc::new(model));
        self
    }

    /// Attach a failed control-side certification for structured rejection.
    #[must_use]
    pub fn with_failed_model(mut self, failure: FailedModelEvidence) -> Self {
        self.failed_models.push(failure);
        self
    }

    /// Borrow the structural contract.
    #[must_use]
    pub const fn contract(&self) -> &PackageContract {
        &self.contract
    }
}

/// Registered public component and its owning package.
#[derive(Clone)]
pub struct RegisteredComponent {
    /// Package supplying the implementation.
    pub owner: PackageId,
    /// Validated structural contract.
    pub contract: ComponentContract,
    implementation: Arc<dyn ComponentImplementation>,
}

impl RegisteredComponent {
    /// Invoke the package implementation.
    pub fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        self.implementation.invoke(request)
    }
}

impl fmt::Debug for RegisteredComponent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RegisteredComponent")
            .field("owner", &self.owner)
            .field("contract", &self.contract)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
struct RegisteredPackage {
    contract: PackageContract,
    models: Vec<ModelProjection>,
}

/// Theory-neutral model projection suitable for a later Panproto/olog bridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelProjection {
    /// Theory identity.
    pub theory: String,
    /// Model identity.
    pub model: String,
    /// Exact evidence fingerprint.
    pub evidence: ModelEvidenceFingerprint,
    /// Supported capabilities.
    pub capabilities: Vec<String>,
}

/// Theory-neutral component projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentProjection {
    /// Component identity.
    pub key: String,
    /// Stable component category.
    pub kind: String,
    /// Optional input sort.
    pub input_sort: Option<String>,
    /// Optional output sort.
    pub output_sort: Option<String>,
    /// Required capability keys.
    pub requires: Vec<String>,
    /// Provided capability keys.
    pub provides: Vec<String>,
    /// Composer-facing contract summary.
    pub summary: String,
    /// Package-authored applicability explanation.
    pub applicability: String,
    /// Package-authored corrective action.
    pub remediation: String,
}

/// Theory-neutral package projection record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageProjection {
    /// Canonical package identity.
    pub id: String,
    /// Exact version triplet.
    pub version: (u64, u64, u64),
    /// Exact dependencies as `(id, major, minor, patch)`.
    pub dependencies: Vec<(String, u64, u64, u64)>,
    /// Theory dependencies as `(theory, provider, major, minor, patch)`.
    pub theory_dependencies: Vec<(String, String, u64, u64, u64)>,
    /// Model dependencies.
    pub model_dependencies: Vec<ModelDependencyProjection>,
    /// Introduced object-sort keys.
    pub object_sorts: Vec<String>,
    /// Public extension components.
    pub components: Vec<ComponentProjection>,
    /// Certified models.
    pub models: Vec<ModelProjection>,
    /// Source citations.
    pub sources: Vec<(String, String, Option<String>)>,
    /// Modeling limits.
    pub modeling_limits: Vec<(String, String)>,
}

/// Theory-neutral exact model-dependency projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDependencyProjection {
    /// Theory identity.
    pub theory: String,
    /// Model identity.
    pub model: String,
    /// Provider package identity.
    pub provider: String,
    /// Exact provider version.
    pub version: (u64, u64, u64),
    /// Required supported capabilities.
    pub required_capabilities: Vec<String>,
}

/// Canonical immutable projection of a registry snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryProjection {
    /// Registry lineage.
    pub registry: String,
    /// Monotonic successful-registration revision.
    pub revision: u64,
    /// Packages sorted by canonical package identity.
    pub packages: Vec<PackageProjection>,
}

/// Immutable registry state safe to share with real-time consumers.
#[derive(Clone)]
pub struct RegistrySnapshot {
    id: RegistryId,
    revision: u64,
    packages: Arc<BTreeMap<PackageId, RegisteredPackage>>,
    components: Arc<BTreeMap<StableKey, RegisteredComponent>>,
}

impl RegistrySnapshot {
    /// Registry identity.
    #[must_use]
    pub const fn id(&self) -> &RegistryId {
        &self.id
    }

    /// Monotonic successful-registration revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Find an installed package contract.
    #[must_use]
    pub fn package(&self, id: &PackageId) -> Option<&PackageContract> {
        self.packages.get(id).map(|package| &package.contract)
    }

    /// Iterate installed package contracts in canonical package-id order.
    pub fn packages(&self) -> impl ExactSizeIterator<Item = &PackageContract> {
        self.packages.values().map(|package| &package.contract)
    }

    /// Find a public component by its open stable key.
    #[must_use]
    pub fn component(&self, key: &StableKey) -> Option<&RegisteredComponent> {
        self.components.get(key)
    }

    /// Invoke a component without registry mutation or discovery.
    pub fn invoke(
        &self,
        key: &StableKey,
        request: &ComponentRequest,
    ) -> Result<PackageValue, PackageRegistryError> {
        self.component(key)
            .ok_or_else(|| PackageRegistryError::UnknownComponent { key: key.clone() })?
            .invoke(request)
            .map_err(|source| PackageRegistryError::ComponentInvocation {
                key: key.clone(),
                source,
            })
    }

    /// Produce the canonical, implementation-free bridge record.
    #[must_use]
    pub fn projection(&self) -> RegistryProjection {
        RegistryProjection {
            registry: self.id.as_str().to_owned(),
            revision: self.revision,
            packages: self
                .packages
                .values()
                .map(|package| project_package(&package.contract, package.models.clone()))
                .collect(),
        }
    }

    /// Validate and project review records for every installed package.
    ///
    /// Package order is the snapshot's canonical package-id order. This is an
    /// exhaustive view: one missing or incomplete record rejects the entire
    /// projection instead of silently omitting that package.
    pub fn review_records(&self) -> Result<Vec<PackageReviewRecord>, PackageReviewError> {
        self.packages()
            .map(PackageContract::review_record)
            .collect()
    }
}

impl fmt::Debug for RegistrySnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RegistrySnapshot")
            .field("id", &self.id)
            .field("revision", &self.revision)
            .field("packages", &self.packages.keys().collect::<Vec<_>>())
            .field("components", &self.components.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// Control-thread package registry.
///
/// The `Rc` marker deliberately makes this type neither `Send` nor `Sync`.
/// Construct and mutate it during control-side preparation, then distribute
/// only immutable [`RegistrySnapshot`] values to audio workers.
pub struct PackageRegistry {
    id: RegistryId,
    revision: u64,
    packages: BTreeMap<PackageId, RegisteredPackage>,
    components: BTreeMap<StableKey, RegisteredComponent>,
    _control_thread_only: PhantomData<Rc<()>>,
}

impl PackageRegistry {
    /// Create an empty control-side registry.
    #[must_use]
    pub fn new(id: RegistryId) -> Self {
        Self {
            id,
            revision: 0,
            packages: BTreeMap::new(),
            components: BTreeMap::new(),
            _control_thread_only: PhantomData,
        }
    }

    /// Validate and atomically register one complete package.
    ///
    /// Dependencies must already be installed. Package and component ordering
    /// is canonical (`BTreeMap` order), identical package ids never replace
    /// one another, exact dependency versions are required, and global sort or
    /// component conflicts reject the entire registration.
    pub fn register(
        &mut self,
        definition: PackageDefinition,
    ) -> Result<RegistrySnapshot, PackageRegistryError> {
        let validated = self.validate(definition)?;
        let id = validated.package.contract.id.clone();
        self.components.extend(validated.components);
        self.packages.insert(id, validated.package);
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(PackageRegistryError::RevisionOverflow)?;
        Ok(self.snapshot())
    }

    /// Capture the current immutable registry state.
    #[must_use]
    pub fn snapshot(&self) -> RegistrySnapshot {
        RegistrySnapshot {
            id: self.id.clone(),
            revision: self.revision,
            packages: Arc::new(self.packages.clone()),
            components: Arc::new(self.components.clone()),
        }
    }

    fn validate(
        &self,
        definition: PackageDefinition,
    ) -> Result<ValidatedPackage, PackageRegistryError> {
        let PackageDefinition {
            contract,
            implementations,
            duplicate_implementations,
            ready_models,
            failed_models,
        } = definition;
        if let Some(existing) = self.packages.get(&contract.id) {
            return Err(PackageRegistryError::PackageConflict {
                id: contract.id,
                installed: existing.contract.version,
                submitted: contract.version,
            });
        }
        validate_text("package summary", &contract.summary)?;
        if contract.review.is_some() {
            contract.review_record().map_err(|source| {
                PackageRegistryError::InvalidPackageReview {
                    package: contract.id.clone(),
                    source,
                }
            })?;
        }
        validate_dependencies(&contract, &self.packages)?;
        validate_component_shape(&contract)?;
        if let Some(key) = duplicate_implementations.into_iter().next() {
            return Err(PackageRegistryError::DuplicateImplementation { key });
        }

        if let Some(failure) = failed_models.into_iter().next() {
            return Err(PackageRegistryError::FailedModelEvidence {
                theory: failure.theory,
                model: failure.model,
                diagnostics: failure.diagnostics,
            });
        }

        let models = validate_evidence(&contract, &ready_models)?;
        validate_model_dependencies(&contract, &self.packages)?;
        validate_capabilities(&contract, &self.packages, &models)?;
        validate_sorts(&contract, &self.packages)?;

        let declared: BTreeSet<_> = contract
            .components()
            .map(|component| component.key.clone())
            .collect();
        for key in implementations.keys() {
            if !declared.contains(key) {
                return Err(PackageRegistryError::UndeclaredImplementation { key: key.clone() });
            }
        }
        let mut components = BTreeMap::new();
        for component in contract.components() {
            if self.components.contains_key(&component.key) {
                return Err(PackageRegistryError::ComponentConflict {
                    key: component.key.clone(),
                });
            }
            let implementation = implementations.get(&component.key).ok_or_else(|| {
                PackageRegistryError::MissingImplementation {
                    key: component.key.clone(),
                }
            })?;
            if implementation.key() != component.key {
                return Err(PackageRegistryError::ImplementationKeyMismatch {
                    declared: component.key.clone(),
                    implementation: implementation.key(),
                });
            }
            components.insert(
                component.key.clone(),
                RegisteredComponent {
                    owner: contract.id.clone(),
                    contract: component.clone(),
                    implementation: Arc::clone(implementation),
                },
            );
        }
        Ok(ValidatedPackage {
            package: RegisteredPackage { contract, models },
            components,
        })
    }
}

struct ValidatedPackage {
    package: RegisteredPackage,
    components: BTreeMap<StableKey, RegisteredComponent>,
}

fn validate_text(field: &'static str, text: &str) -> Result<(), PackageRegistryError> {
    if text.trim().is_empty() {
        Err(PackageRegistryError::EmptyText { field })
    } else {
        Ok(())
    }
}

fn validate_dependencies(
    contract: &PackageContract,
    packages: &BTreeMap<PackageId, RegisteredPackage>,
) -> Result<(), PackageRegistryError> {
    let mut seen = BTreeSet::new();
    for dependency in &contract.dependencies {
        if !seen.insert(dependency.package.clone()) {
            return Err(PackageRegistryError::DuplicateDependency {
                id: dependency.package.clone(),
            });
        }
        validate_dependency(dependency, packages)?;
    }
    let mut seen_theories = BTreeSet::new();
    for dependency in &contract.theory_dependencies {
        if !seen_theories.insert((
            dependency.theory.clone(),
            dependency.provider.package.clone(),
        )) {
            return Err(PackageRegistryError::DuplicateTheoryDependency {
                theory: dependency.theory.clone(),
                provider: dependency.provider.package.clone(),
            });
        }
        validate_dependency(&dependency.provider, packages)?;
        if !contract.dependencies.contains(&dependency.provider) {
            return Err(PackageRegistryError::ImplicitDependency {
                id: dependency.provider.package.clone(),
            });
        }
        let provider = &packages[&dependency.provider.package];
        if !provider
            .models
            .iter()
            .any(|model| model.theory == dependency.theory.as_str())
        {
            return Err(PackageRegistryError::MissingTheoryDependency {
                theory: dependency.theory.clone(),
                provider: dependency.provider.package.clone(),
            });
        }
    }
    Ok(())
}

fn validate_dependency(
    dependency: &PackageDependency,
    packages: &BTreeMap<PackageId, RegisteredPackage>,
) -> Result<(), PackageRegistryError> {
    let package = packages.get(&dependency.package).ok_or_else(|| {
        PackageRegistryError::MissingPackageDependency {
            id: dependency.package.clone(),
            version: dependency.version,
        }
    })?;
    if package.contract.version != dependency.version {
        return Err(PackageRegistryError::DependencyVersionMismatch {
            id: dependency.package.clone(),
            required: dependency.version,
            installed: package.contract.version,
        });
    }
    Ok(())
}

fn validate_model_dependencies(
    contract: &PackageContract,
    packages: &BTreeMap<PackageId, RegisteredPackage>,
) -> Result<(), PackageRegistryError> {
    let mut seen = BTreeSet::new();
    for dependency in &contract.model_dependencies {
        if !seen.insert((
            dependency.theory.clone(),
            dependency.model.clone(),
            dependency.provider.package.clone(),
        )) {
            return Err(PackageRegistryError::DuplicateModelDependency {
                theory: dependency.theory.clone(),
                model: dependency.model.clone(),
                provider: dependency.provider.package.clone(),
            });
        }
        validate_dependency(&dependency.provider, packages)?;
        if !contract.dependencies.contains(&dependency.provider) {
            return Err(PackageRegistryError::ImplicitDependency {
                id: dependency.provider.package.clone(),
            });
        }
        let provider = &packages[&dependency.provider.package];
        let model = provider.models.iter().find(|model| {
            model.theory == dependency.theory.as_str() && model.model == dependency.model.as_str()
        });
        let Some(model) = model else {
            return Err(PackageRegistryError::MissingModelDependency {
                theory: dependency.theory.clone(),
                model: dependency.model.clone(),
                provider: dependency.provider.package.clone(),
            });
        };
        for capability in &dependency.required_capabilities {
            if !model
                .capabilities
                .iter()
                .any(|provided| provided == capability.as_str())
            {
                return Err(PackageRegistryError::MissingModelCapability {
                    model: dependency.model.clone(),
                    capability: capability.clone(),
                });
            }
        }
    }
    Ok(())
}

fn validate_component_shape(contract: &PackageContract) -> Result<(), PackageRegistryError> {
    let groups = [
        (ComponentKind::Constructor, &contract.constructors),
        (ComponentKind::Notation, &contract.notation),
        (ComponentKind::TypedTransform, &contract.typed_transforms),
        (ComponentKind::Analysis, &contract.analyses),
        (ComponentKind::Constraint, &contract.constraints),
        (ComponentKind::Policy, &contract.policies),
        (ComponentKind::Realizer, &contract.realizers),
        (ComponentKind::Diagnostic, &contract.diagnostics),
    ];
    let mut seen = BTreeSet::new();
    for (expected, components) in groups {
        for component in components {
            validate_text("component summary", &component.summary)?;
            validate_text("component applicability", &component.applicability)?;
            validate_text("component remediation", &component.remediation)?;
            let mut parameter_keys = BTreeSet::new();
            for parameter in &component.parameters {
                validate_text("component parameter summary", &parameter.summary)?;
                if !parameter_keys.insert(parameter.key.clone()) {
                    return Err(PackageRegistryError::DuplicateComponentParameter {
                        component: component.key.clone(),
                        parameter: parameter.key.clone(),
                    });
                }
            }
            if component.kind != expected {
                return Err(PackageRegistryError::ComponentKindMismatch {
                    key: component.key.clone(),
                    expected,
                    actual: component.kind,
                });
            }
            if !seen.insert(component.key.clone()) {
                return Err(PackageRegistryError::DuplicateComponent {
                    key: component.key.clone(),
                });
            }
            validate_unique_capabilities(component, &component.requires, "requires")?;
            validate_unique_capabilities(component, &component.provides, "provides")?;
        }
    }
    Ok(())
}

fn validate_unique_capabilities(
    component: &ComponentContract,
    capabilities: &[StableKey],
    list: &'static str,
) -> Result<(), PackageRegistryError> {
    let mut seen = BTreeSet::new();
    for capability in capabilities {
        if !seen.insert(capability) {
            return Err(PackageRegistryError::DuplicateComponentCapability {
                component: component.key.clone(),
                capability: capability.clone(),
                list,
            });
        }
    }
    Ok(())
}

fn validate_evidence(
    contract: &PackageContract,
    ready: &[Arc<dyn RegistryReadyModel>],
) -> Result<Vec<ModelProjection>, PackageRegistryError> {
    let mut supplied = BTreeMap::new();
    for model in ready {
        let declaration = model.certified_declaration();
        let key = (
            declaration.theory_key.clone(),
            declaration.model_key.clone(),
        );
        if supplied.insert(key.clone(), Arc::clone(model)).is_some() {
            return Err(PackageRegistryError::DuplicateModelEvidence {
                theory: key.0,
                model: key.1,
            });
        }
    }
    let mut required = BTreeSet::new();
    let mut projected = Vec::new();
    for requirement in &contract.model_evidence {
        let key = (requirement.theory.clone(), requirement.model.clone());
        if !required.insert(key.clone()) {
            return Err(PackageRegistryError::DuplicateModelRequirement {
                theory: key.0,
                model: key.1,
            });
        }
        let model =
            supplied
                .get(&key)
                .ok_or_else(|| PackageRegistryError::MissingModelEvidence {
                    theory: key.0.clone(),
                    model: key.1.clone(),
                })?;
        let actual = ready_model_fingerprint(model.as_ref());
        if actual != requirement.fingerprint {
            return Err(PackageRegistryError::StaleModelEvidence {
                theory: key.0,
                model: key.1,
                required: requirement.fingerprint,
                supplied: actual,
            });
        }
        let capabilities = model
            .certified_declaration()
            .capabilities
            .iter()
            .filter(|capability| matches!(capability.availability, DeclaredAvailability::Supported))
            .map(|capability| capability.key.as_str().to_owned())
            .collect();
        projected.push(ModelProjection {
            theory: requirement.theory.as_str().to_owned(),
            model: requirement.model.as_str().to_owned(),
            evidence: actual,
            capabilities,
        });
    }
    if let Some(((theory, model), _)) = supplied.iter().find(|(key, _)| !required.contains(*key)) {
        return Err(PackageRegistryError::UndeclaredModelEvidence {
            theory: theory.clone(),
            model: model.clone(),
        });
    }
    projected
        .sort_by(|left, right| (&left.theory, &left.model).cmp(&(&right.theory, &right.model)));
    Ok(projected)
}

fn validate_capabilities(
    contract: &PackageContract,
    packages: &BTreeMap<PackageId, RegisteredPackage>,
    models: &[ModelProjection],
) -> Result<(), PackageRegistryError> {
    let mut available = BTreeSet::new();
    for dependency in &contract.dependencies {
        if let Some(package) = packages.get(&dependency.package) {
            for component in package.contract.components() {
                available.extend(component.provides.iter().cloned());
            }
            for model in &package.models {
                for capability in &model.capabilities {
                    available.insert(
                        StableKey::new(capability.clone())
                            .expect("certified capability was already a stable key"),
                    );
                }
            }
        }
    }
    for model in models {
        for capability in &model.capabilities {
            available.insert(
                StableKey::new(capability.clone())
                    .expect("certified capability was already a stable key"),
            );
        }
    }
    for component in contract.components() {
        available.extend(component.provides.iter().cloned());
    }
    for component in contract.components() {
        for requirement in &component.requires {
            if !available.contains(requirement) {
                return Err(PackageRegistryError::MissingCapability {
                    component: component.key.clone(),
                    capability: requirement.clone(),
                });
            }
        }
    }
    Ok(())
}

fn validate_sorts(
    contract: &PackageContract,
    packages: &BTreeMap<PackageId, RegisteredPackage>,
) -> Result<(), PackageRegistryError> {
    let mut local = BTreeSet::new();
    for sort in &contract.vocabulary.object_sorts {
        validate_text("object sort description", &sort.description)?;
        if !local.insert(sort.key.clone()) {
            return Err(PackageRegistryError::DuplicateObjectSort {
                key: sort.key.clone(),
            });
        }
        if packages.values().any(|package| {
            package
                .contract
                .vocabulary
                .object_sorts
                .iter()
                .any(|existing| existing.key == sort.key)
        }) {
            return Err(PackageRegistryError::ObjectSortConflict {
                key: sort.key.clone(),
            });
        }
    }
    let dependencies: BTreeSet<_> = contract
        .dependencies
        .iter()
        .flat_map(|dependency| {
            packages
                .get(&dependency.package)
                .into_iter()
                .flat_map(|package| &package.contract.vocabulary.object_sorts)
                .map(|sort| sort.key.clone())
        })
        .collect();
    for component in contract.components() {
        let parameter_sorts = component.parameters.iter().filter_map(|parameter| {
            if let ParameterValueKind::Sort(sort) = &parameter.value_kind {
                Some(sort)
            } else {
                None
            }
        });
        for sort in [&component.input_sort, &component.output_sort]
            .into_iter()
            .flatten()
            .chain(parameter_sorts)
        {
            if !local.contains(sort) && !dependencies.contains(sort) {
                return Err(PackageRegistryError::UnknownObjectSort {
                    component: component.key.clone(),
                    sort: sort.clone(),
                });
            }
        }
    }
    Ok(())
}

fn project_package(
    contract: &PackageContract,
    mut models: Vec<ModelProjection>,
) -> PackageProjection {
    let mut dependencies = contract
        .dependencies
        .iter()
        .map(|dependency| {
            (
                dependency.package.as_str().to_owned(),
                dependency.version.major,
                dependency.version.minor,
                dependency.version.patch,
            )
        })
        .collect::<Vec<_>>();
    dependencies.sort();
    let mut object_sorts = contract
        .vocabulary
        .object_sorts
        .iter()
        .map(|sort| sort.key.as_str().to_owned())
        .collect::<Vec<_>>();
    object_sorts.sort();
    let mut theory_dependencies = contract
        .theory_dependencies
        .iter()
        .map(|dependency| {
            (
                dependency.theory.as_str().to_owned(),
                dependency.provider.package.as_str().to_owned(),
                dependency.provider.version.major,
                dependency.provider.version.minor,
                dependency.provider.version.patch,
            )
        })
        .collect::<Vec<_>>();
    theory_dependencies.sort();
    let mut model_dependencies = contract
        .model_dependencies
        .iter()
        .map(|dependency| ModelDependencyProjection {
            theory: dependency.theory.as_str().to_owned(),
            model: dependency.model.as_str().to_owned(),
            provider: dependency.provider.package.as_str().to_owned(),
            version: (
                dependency.provider.version.major,
                dependency.provider.version.minor,
                dependency.provider.version.patch,
            ),
            required_capabilities: sorted_keys(&dependency.required_capabilities),
        })
        .collect::<Vec<_>>();
    model_dependencies.sort_by(|left, right| {
        (&left.theory, &left.model, &left.provider).cmp(&(
            &right.theory,
            &right.model,
            &right.provider,
        ))
    });
    let mut components = contract
        .components()
        .map(|component| ComponentProjection {
            key: component.key.as_str().to_owned(),
            kind: component.kind.as_str().to_owned(),
            input_sort: component
                .input_sort
                .as_ref()
                .map(|key| key.as_str().to_owned()),
            output_sort: component
                .output_sort
                .as_ref()
                .map(|key| key.as_str().to_owned()),
            requires: sorted_keys(&component.requires),
            provides: sorted_keys(&component.provides),
            summary: component.summary.clone(),
            applicability: component.applicability.clone(),
            remediation: component.remediation.clone(),
        })
        .collect::<Vec<_>>();
    components.sort_by(|left, right| left.key.cmp(&right.key));
    models.sort_by(|left, right| (&left.theory, &left.model).cmp(&(&right.theory, &right.model)));
    let mut sources = contract
        .provenance
        .sources
        .iter()
        .map(|source| {
            (
                source.key.as_str().to_owned(),
                source.citation.clone(),
                source.locator.clone(),
            )
        })
        .collect::<Vec<_>>();
    sources.sort();
    let mut modeling_limits = contract
        .modeling_limits
        .iter()
        .map(|limit| (limit.key.as_str().to_owned(), limit.description.clone()))
        .collect::<Vec<_>>();
    modeling_limits.sort();
    PackageProjection {
        id: contract.id.as_str().to_owned(),
        version: (
            contract.version.major,
            contract.version.minor,
            contract.version.patch,
        ),
        dependencies,
        theory_dependencies,
        model_dependencies,
        object_sorts,
        components,
        models,
        sources,
        modeling_limits,
    }
}

fn sorted_keys(keys: &[StableKey]) -> Vec<String> {
    let mut keys = keys
        .iter()
        .map(|key| key.as_str().to_owned())
        .collect::<Vec<_>>();
    keys.sort();
    keys
}

/// Deterministic package-registration failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageRegistryError {
    /// A required human-readable field was blank.
    EmptyText {
        /// Field name.
        field: &'static str,
    },
    /// A declared package review was incomplete or internally inconsistent.
    InvalidPackageReview {
        /// Package containing the invalid review.
        package: PackageId,
        /// Exact review failure.
        source: PackageReviewError,
    },
    /// A package id was already installed; replacement is never implicit.
    PackageConflict {
        /// Conflicting identity.
        id: PackageId,
        /// Installed version.
        installed: PackageVersion,
        /// Submitted version.
        submitted: PackageVersion,
    },
    /// One package dependency was repeated.
    DuplicateDependency {
        /// Repeated package.
        id: PackageId,
    },
    /// One theory dependency edge was repeated.
    DuplicateTheoryDependency {
        /// Repeated theory.
        theory: StableKey,
        /// Repeated provider.
        provider: PackageId,
    },
    /// One model dependency edge was repeated.
    DuplicateModelDependency {
        /// Repeated theory.
        theory: StableKey,
        /// Repeated model.
        model: StableKey,
        /// Repeated provider.
        provider: PackageId,
    },
    /// A typed theory/model dependency was not listed as an ordinary dependency.
    ImplicitDependency {
        /// Missing ordinary dependency.
        id: PackageId,
    },
    /// Exact dependency was absent.
    MissingPackageDependency {
        /// Required package.
        id: PackageId,
        /// Required version.
        version: PackageVersion,
    },
    /// Installed dependency had a different exact version.
    DependencyVersionMismatch {
        /// Dependency identity.
        id: PackageId,
        /// Required version.
        required: PackageVersion,
        /// Installed version.
        installed: PackageVersion,
    },
    /// Dependency did not provide the named theory.
    MissingTheoryDependency {
        /// Required theory.
        theory: StableKey,
        /// Expected provider.
        provider: PackageId,
    },
    /// Dependency did not provide the named model.
    MissingModelDependency {
        /// Required theory.
        theory: StableKey,
        /// Required model.
        model: StableKey,
        /// Expected provider.
        provider: PackageId,
    },
    /// Model lacked a required capability.
    MissingModelCapability {
        /// Required model.
        model: StableKey,
        /// Missing capability.
        capability: StableKey,
    },
    /// Component was placed in the wrong structural contract collection.
    ComponentKindMismatch {
        /// Component key.
        key: StableKey,
        /// Collection's kind.
        expected: ComponentKind,
        /// Component's declared kind.
        actual: ComponentKind,
    },
    /// Component key occurred more than once.
    DuplicateComponent {
        /// Repeated key.
        key: StableKey,
    },
    /// A component repeated one named parameter.
    DuplicateComponentParameter {
        /// Component declaring the parameter.
        component: StableKey,
        /// Repeated parameter key.
        parameter: StableKey,
    },
    /// A component capability list repeated a key.
    DuplicateComponentCapability {
        /// Component key.
        component: StableKey,
        /// Repeated capability.
        capability: StableKey,
        /// Name of the repeated list.
        list: &'static str,
    },
    /// Component key conflicts with an installed package.
    ComponentConflict {
        /// Conflicting key.
        key: StableKey,
    },
    /// A declared component had no runtime implementation.
    MissingImplementation {
        /// Missing key.
        key: StableKey,
    },
    /// Runtime implementation key was installed more than once.
    DuplicateImplementation {
        /// Repeated key.
        key: StableKey,
    },
    /// Runtime implementation was not declared.
    UndeclaredImplementation {
        /// Unexpected key.
        key: StableKey,
    },
    /// Runtime implementation reported a different key.
    ImplementationKeyMismatch {
        /// Declared key.
        declared: StableKey,
        /// Implementation key.
        implementation: StableKey,
    },
    /// Required component capability was unavailable.
    MissingCapability {
        /// Dependent component.
        component: StableKey,
        /// Missing capability.
        capability: StableKey,
    },
    /// Object sort was repeated inside one package.
    DuplicateObjectSort {
        /// Repeated key.
        key: StableKey,
    },
    /// Object sort conflicts with an installed package.
    ObjectSortConflict {
        /// Conflicting key.
        key: StableKey,
    },
    /// Component names a sort outside its package/dependency vocabulary.
    UnknownObjectSort {
        /// Component key.
        component: StableKey,
        /// Unknown sort.
        sort: StableKey,
    },
    /// Evidence requirement was repeated.
    DuplicateModelRequirement {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
    },
    /// Successful evidence was submitted more than once.
    DuplicateModelEvidence {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
    },
    /// Required sealed certificate was absent.
    MissingModelEvidence {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
    },
    /// Certificate no longer matches the contract fingerprint.
    StaleModelEvidence {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
        /// Contract fingerprint.
        required: ModelEvidenceFingerprint,
        /// Supplied fingerprint.
        supplied: ModelEvidenceFingerprint,
    },
    /// Ready evidence had no matching contract requirement.
    UndeclaredModelEvidence {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
    },
    /// Certification failed before registry readiness.
    FailedModelEvidence {
        /// Theory key.
        theory: StableKey,
        /// Model key.
        model: StableKey,
        /// Control-side diagnostics.
        diagnostics: Vec<String>,
    },
    /// Component lookup failed.
    UnknownComponent {
        /// Requested key.
        key: StableKey,
    },
    /// Component implementation returned an error.
    ComponentInvocation {
        /// Invoked key.
        key: StableKey,
        /// Implementation error.
        source: ComponentError,
    },
    /// Registry revision could not advance.
    RevisionOverflow,
}

impl fmt::Display for PackageRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl Error for PackageRegistryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ComponentInvocation { source, .. } => Some(source),
            Self::InvalidPackageReview { source, .. } => Some(source),
            _ => None,
        }
    }
}
