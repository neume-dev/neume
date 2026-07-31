//! Certified, open package contracts for neume.
//!
//! A package is data plus public extension implementations. Its [`PackageContract`]
//! declares every musical object sort and extension point, while
//! [`PackageDefinition`] supplies implementations and sealed categorical
//! certificates. [`PackageRegistry`] validates the complete definition on its
//! control thread and publishes an immutable [`RegistrySnapshot`].
//! Reviewed packages retain scope, terminology, consultation status, license,
//! fixtures, maintainer responsibility, correction policy, existing
//! provenance, and existing modeling limits in one [`PackageContract`].
//!
//! The registry has no built-in list of traditions and no central dispatch
//! match. A downstream crate can introduce a vocabulary, constructors,
//! notation, transforms, analyses, constraints, policies, realizers, and
//! diagnostics without changing this crate.
//!
//! # Registration
//!
//! ```
//! use neume_package::{
//!     PackageContract, PackageDefinition, PackageId, PackageRegistry,
//!     PackageVersion, RegistryId,
//! };
//!
//! let contract = PackageContract::new(
//!     PackageId::new("org.example.empty")?,
//!     PackageVersion::new(1, 0, 0),
//!     "An intentionally empty package",
//! );
//! let definition = PackageDefinition::new(contract);
//! let mut registry = PackageRegistry::new(RegistryId::new("example.registry")?);
//! let snapshot = registry.register(definition)?;
//! assert!(snapshot.package(&PackageId::new("org.example.empty")?).is_some());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod completion;
mod contract;
mod evidence;
mod identity;
mod registry;
mod review;
mod runtime;

pub use completion::{CompletionApplicability, CompletionItem, CompletionQuery, completion_items};
pub use contract::{
    ComponentContract, ComponentKind, ComponentParameter, Consultation, CorrectionPolicy,
    Documentation, MaintainerResponsibility, ModelDependency, ModelingLimit, ObjectSort,
    PackageContract, PackageDependency, PackageReview, ParameterValueKind, Provenance,
    SourceReference, TerminologyNote, TheoryDependency, Vocabulary,
};
pub use evidence::{
    FailedModelEvidence, ModelEvidenceFingerprint, ModelEvidenceRequirement,
    ready_model_fingerprint, ready_model_requirement,
};
pub use identity::{PackageId, PackageIdError, PackageVersion, RegistryId};
pub use neume_cat::registration::{RegistryReadyModel, StableKey, StableKeyError};
pub use registry::{
    ComponentProjection, ModelDependencyProjection, ModelProjection, PackageDefinition,
    PackageProjection, PackageRegistry, PackageRegistryError, RegisteredComponent,
    RegistryProjection, RegistrySnapshot,
};
pub use review::{PackageReviewError, PackageReviewRecord};
pub use runtime::{
    ComponentError, ComponentImplementation, ComponentRequest, PackageDiagnostic, PackageValue,
    RealizedEvent,
};
