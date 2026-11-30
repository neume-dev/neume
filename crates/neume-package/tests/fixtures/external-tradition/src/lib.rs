//! Public application assembly for the downstream package scaffold.

// The CLI acceptance suite also includes this standalone crate root as a
// private test module. Its exports remain public because downstream users
// compile the fixture as an ordinary crate.
#![allow(unreachable_pub)]

mod package;

pub use package::definition;

use neume_app::{ApplicationCompositionRoot, BundledPackage, CompositionRootError};
use neume_package::RegistryId;
use neume_pattern_transform::PatternTransformRegistry;

/// Assemble this downstream package through the same generic application root
/// used by first-party hosts.
pub fn application(
    realization: impl neume_dsl::StructuralRealizationBoundary + Send + Sync + 'static,
) -> Result<ApplicationCompositionRoot, CompositionRootError> {
    ApplicationCompositionRoot::assemble(
        RegistryId::new("org.example.echo.application").expect("fixture registry id is valid"),
        [BundledPackage::new(definition()).with_realization(realization)],
        std::sync::Arc::new(PatternTransformRegistry::default()),
    )
}

#[cfg(test)]
mod tests {
    use neume_package::{PackageId, PackageRegistry, RegistryId};

    use super::*;

    #[test]
    fn registers_as_a_real_downstream_crate() {
        let mut registry =
            PackageRegistry::new(RegistryId::new("fixture.registry").expect("valid id"));
        let snapshot = registry.register(definition()).expect("fixture registers");
        assert_eq!(snapshot.revision(), 1);
        assert_eq!(snapshot.review_records().unwrap().len(), 1);
    }

    #[test]
    fn assembles_through_the_public_application_root() {
        let root = application(|_program: &neume_dsl::ExpandedProgram| Ok(Vec::new()))
            .expect("fixture application assembles");
        assert_eq!(root.packages().revision(), 1);
        assert!(
            root.packages()
                .package(&PackageId::new("org.example.echo").expect("package id is valid"))
                .is_some()
        );
    }
}
