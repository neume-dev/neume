//! Generic application composition for Neume package registries.
//!
//! This crate owns the single application root type. Applications select a
//! registry identity and complete package installations, then freeze that
//! selection with [`ApplicationCompositionRoot::assemble`]. The crate knows
//! no concrete musical package and has no live, audio, protocol, or UI stack.

#![doc(html_root_url = "https://docs.rs/neume-app/0.1.0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use neume_dsl::{
    ExpandedProgram, NamedMaterialization, Program, Schedule, ScheduleError,
    StructuralRealizationBoundary, TracedSchedule, schedule_traced_with_realization,
    schedule_with_realization,
};
use neume_package::{
    PackageDefinition, PackageId, PackageRegistry, PackageRegistryError, RegistryId,
    RegistrySnapshot,
};

/// Failure to assemble an immutable application package registry.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompositionRootError {
    /// A package could not be registered atomically.
    #[error("could not register application package: {0}")]
    PackageRegistry(#[from] PackageRegistryError),
    /// Two bundle entries claimed the same package identity.
    #[error("application package `{package}` was supplied more than once")]
    DuplicatePackage {
        /// Repeated package identity.
        package: PackageId,
    },
    /// A package declared realization components without an application adapter.
    #[error("application package `{package}` declares realizers but has no structural boundary")]
    MissingRealizationBoundary {
        /// Incomplete package identity.
        package: PackageId,
    },
}

type SharedRealizationBoundary = Arc<dyn StructuralRealizationBoundary + Send + Sync + 'static>;

/// One complete package installation selected by an application.
///
/// The package definition owns its public semantic contract. The optional
/// structural boundary adapts realized package values to the generic
/// scheduling carrier. Packages that declare a realizer must supply that
/// boundary.
pub struct BundledPackage {
    definition: PackageDefinition,
    realization: Option<SharedRealizationBoundary>,
}

impl BundledPackage {
    /// Start one application installation from a complete package definition.
    #[must_use]
    pub fn new(definition: PackageDefinition) -> Self {
        Self {
            definition,
            realization: None,
        }
    }

    /// Install the package's structural realization and materialization seam.
    #[must_use]
    pub fn with_realization(
        mut self,
        realization: impl StructuralRealizationBoundary + Send + Sync + 'static,
    ) -> Self {
        self.realization = Some(Arc::new(realization));
        self
    }
}

impl fmt::Debug for BundledPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BundledPackage")
            .field("package", &self.definition.contract().id)
            .field("version", &self.definition.contract().version)
            .field("has_realization", &self.realization.is_some())
            .finish()
    }
}

#[derive(Clone, Default)]
struct BundledRealizationBoundary {
    boundaries: BTreeMap<PackageId, SharedRealizationBoundary>,
}

impl fmt::Debug for BundledRealizationBoundary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BundledRealizationBoundary")
            .field("packages", &self.boundaries.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl StructuralRealizationBoundary for BundledRealizationBoundary {
    fn realize(&self, program: &ExpandedProgram) -> Result<Vec<NamedMaterialization>, Box<str>> {
        let mut materializations = Vec::new();
        for (package, boundary) in &self.boundaries {
            let realized = boundary.realize(program).map_err(|error| {
                format!("application package `{package}` realization failed: {error}")
                    .into_boxed_str()
            })?;
            materializations.extend(realized);
        }
        Ok(materializations)
    }
}

/// Immutable package and realization assembly used by an application.
///
/// Assembly performs package certification and registry validation on the
/// control thread. Clones share the same frozen registry data.
#[derive(Clone, Debug)]
pub struct ApplicationCompositionRoot {
    packages: RegistrySnapshot,
    realization: BundledRealizationBoundary,
}

impl ApplicationCompositionRoot {
    /// Certify and freeze a caller-selected deterministic package bundle.
    ///
    /// Definitions are installed in stable dependency order, independent of
    /// caller iteration order. Duplicate packages, incomplete component
    /// definitions, unsatisfied dependencies, and missing realization
    /// boundaries are rejected before scheduling.
    pub fn assemble(
        registry_id: RegistryId,
        bundled: impl IntoIterator<Item = BundledPackage>,
    ) -> Result<Self, CompositionRootError> {
        let mut pending = BTreeMap::new();
        for package in bundled {
            let id = package.definition.contract().id.clone();
            if pending.insert(id.clone(), package).is_some() {
                return Err(CompositionRootError::DuplicatePackage { package: id });
            }
        }
        for (id, package) in &pending {
            if !package.definition.contract().realizers.is_empty() && package.realization.is_none()
            {
                return Err(CompositionRootError::MissingRealizationBoundary {
                    package: id.clone(),
                });
            }
        }

        let mut registry = PackageRegistry::new(registry_id);
        let mut installed = BTreeSet::new();
        let mut boundaries = BTreeMap::new();
        while !pending.is_empty() {
            let ready = pending
                .iter()
                .find(|(_, package)| {
                    package
                        .definition
                        .contract()
                        .dependencies
                        .iter()
                        .all(|dependency| {
                            installed.contains(&dependency.package)
                                || !pending.contains_key(&dependency.package)
                        })
                })
                .map_or_else(
                    || {
                        pending
                            .keys()
                            .next()
                            .expect("non-empty pending bundle has a first package")
                            .clone()
                    },
                    |(id, _)| id.clone(),
                );
            let package = pending
                .remove(&ready)
                .expect("selected application package remains pending");
            let BundledPackage {
                definition,
                realization,
            } = package;
            registry.register(definition)?;
            installed.insert(ready.clone());
            if let Some(realization) = realization {
                boundaries.insert(ready, realization);
            }
        }

        Ok(Self {
            packages: registry.snapshot(),
            realization: BundledRealizationBoundary { boundaries },
        })
    }

    /// Borrow the frozen public package registry.
    #[must_use]
    pub const fn packages(&self) -> &RegistrySnapshot {
        &self.packages
    }

    /// Elaborate against the selected packages, realize typed structure, and
    /// produce the generic event schedule.
    pub fn schedule(&self, program: &Program) -> Result<Schedule, ScheduleError> {
        schedule_with_realization(program, &self.packages, &self.realization)
    }

    /// Schedule while retaining the deterministic semantic render trace.
    pub fn schedule_traced(&self, program: &Program) -> Result<TracedSchedule, ScheduleError> {
        schedule_traced_with_realization(program, &self.packages, &self.realization)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use neume_package::{
        ComponentContract, ComponentKind, PackageContract, PackageDependency, PackageVersion,
        StableKey,
    };

    use super::*;

    fn package_id(value: &str) -> PackageId {
        PackageId::new(value).expect("test package id is valid")
    }

    fn registry_id(value: &str) -> RegistryId {
        RegistryId::new(value).expect("test registry id is valid")
    }

    fn empty_package(id: &str) -> PackageDefinition {
        PackageDefinition::new(PackageContract::new(
            package_id(id),
            PackageVersion::new(1, 0, 0),
            "Test application package",
        ))
    }

    fn dependent_package(id: &str, dependency: &str) -> PackageDefinition {
        let mut contract = PackageContract::new(
            package_id(id),
            PackageVersion::new(1, 0, 0),
            "Test dependent application package",
        );
        contract.dependencies.push(PackageDependency {
            package: package_id(dependency),
            version: PackageVersion::new(1, 0, 0),
        });
        PackageDefinition::new(contract)
    }

    #[test]
    fn clones_share_one_immutable_registry_snapshot() {
        let root = ApplicationCompositionRoot::assemble(
            registry_id("test.application.snapshot"),
            [BundledPackage::new(empty_package("org.example.snapshot"))],
        )
        .expect("application assembles");
        let clone = root.clone();

        assert_eq!(root.packages().projection(), clone.packages().projection());
        assert_eq!(root.packages().revision(), 1);
        assert_eq!(clone.packages().revision(), 1);
    }

    #[test]
    fn bundle_order_is_dependency_stable_and_not_input_order() {
        let first = || {
            ApplicationCompositionRoot::assemble(
                registry_id("test.application.order"),
                [
                    BundledPackage::new(dependent_package(
                        "org.example.application.second",
                        "org.example.application.first",
                    )),
                    BundledPackage::new(empty_package("org.example.application.first")),
                ],
            )
            .expect("dependency-sorted bundle assembles")
        };
        let second = ApplicationCompositionRoot::assemble(
            registry_id("test.application.order"),
            [
                BundledPackage::new(empty_package("org.example.application.first")),
                BundledPackage::new(dependent_package(
                    "org.example.application.second",
                    "org.example.application.first",
                )),
            ],
        )
        .expect("reverse bundle assembles identically");

        assert_eq!(
            first().packages().projection(),
            second.packages().projection()
        );
        assert_eq!(
            second
                .packages()
                .packages()
                .map(|package| package.id.as_str())
                .collect::<Vec<_>>(),
            [
                "org.example.application.first",
                "org.example.application.second"
            ]
        );
    }

    #[test]
    fn duplicates_and_missing_boundaries_fail_during_assembly() {
        let duplicate = ApplicationCompositionRoot::assemble(
            registry_id("test.application.duplicate"),
            [
                BundledPackage::new(empty_package("org.example.application")),
                BundledPackage::new(empty_package("org.example.application")),
            ],
        )
        .expect_err("duplicate packages fail before scheduling");
        assert!(matches!(
            duplicate,
            CompositionRootError::DuplicatePackage { .. }
        ));

        let mut incomplete_contract = PackageContract::new(
            package_id("org.example.incomplete"),
            PackageVersion::new(1, 0, 0),
            "Incomplete realizer package",
        );
        incomplete_contract.realizers.push(ComponentContract::new(
            StableKey::new("org.example.realize").expect("component key is valid"),
            ComponentKind::Realizer,
            "Fixture realizer",
            "Fixture values",
            "Supply a boundary",
        ));
        let incomplete = ApplicationCompositionRoot::assemble(
            registry_id("test.application.incomplete"),
            [BundledPackage::new(PackageDefinition::new(
                incomplete_contract,
            ))],
        )
        .expect_err("realizer packages require an application boundary");
        assert!(matches!(
            incomplete,
            CompositionRootError::MissingRealizationBoundary { .. }
        ));
    }

    #[test]
    fn same_root_scheduling_invokes_selected_boundaries() {
        let invoked = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&invoked);
        let root = ApplicationCompositionRoot::assemble(
            registry_id("test.application.schedule"),
            [
                BundledPackage::new(empty_package("org.example.application")).with_realization(
                    move |_program: &ExpandedProgram| {
                        observed.store(true, Ordering::SeqCst);
                        Ok(Vec::new())
                    },
                ),
            ],
        )
        .expect("test package assembles");
        let program =
            neume_dsl::parse("bus synth : synth 'default'\nvoice lead on synth = \"60 62\"\n")
                .expect("fixture parses");

        let through_root = root.schedule(&program).expect("root schedules");
        let generic = neume_dsl::schedule(&program).expect("generic scheduler accepts fixture");

        assert!(invoked.load(Ordering::SeqCst));
        assert_eq!(through_root, generic);
    }

    #[test]
    fn traced_scheduling_is_stable_on_the_same_root() {
        let root = ApplicationCompositionRoot::assemble(
            registry_id("test.application.trace"),
            std::iter::empty(),
        )
        .expect("empty application assembles");
        let program =
            neume_dsl::parse("bus synth : synth 'default'\nvoice lead on synth = \"60 62\"\n")
                .expect("fixture parses");

        let first = root
            .schedule_traced(&program)
            .expect("first trace schedules");
        let second = root
            .schedule_traced(&program)
            .expect("second trace schedules");

        assert_eq!(first, second);
        assert_eq!(
            first.schedule,
            root.schedule(&program).expect("root schedules")
        );
    }
}
