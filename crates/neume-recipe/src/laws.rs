//! Bridge from a Rust bundle-section merge impl to
//! [`panproto_gat::Model`] + [`panproto_gat::check_model`].

use panproto_gat::{
    CheckModelOptions, EquationViolation, GatError, Model, ModelValue, check_model_with_options,
};

use crate::theories::section_merge;

/// Trait carrying [`panproto_gat::ModelValue`] interop for a bundle section's
/// `Genre` and `Bundle` sorts, plus the four operations the
/// [`crate::theories::section_merge::theory`] expects (`lift`, `project`,
/// `merge_genre`, `merge_bundle`).
///
/// Every concrete bundle-section merge instance implements this; the
/// [`check_section_merge_model`] free function turns the impl into a
/// `panproto_gat::Model` and runs `check_model_with_options(..unbounded..)`
/// over the carriers the caller supplies.
pub trait BundleSectionMerge: Send + Sync + 'static {
    /// Carrier of the `Genre` sort.
    type Genre: Clone + Send + Sync + 'static;
    /// Carrier of the `Bundle` sort.
    type Bundle: Clone + Send + Sync + 'static;
    /// Failure raised when genre metadata cannot be resolved into a bundle.
    type LiftError: std::fmt::Display + Send + Sync + 'static;

    /// Project a `Genre` value to a [`panproto_gat::ModelValue`].
    fn genre_to_value(g: &Self::Genre) -> ModelValue;
    /// Recover a `Genre` value from a [`panproto_gat::ModelValue`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `v` is not a valid encoding.
    fn genre_from_value(v: &ModelValue) -> Result<Self::Genre, String>;

    /// Project a `Bundle` value to a [`panproto_gat::ModelValue`].
    fn bundle_to_value(b: &Self::Bundle) -> ModelValue;
    /// Recover a `Bundle` value from a [`panproto_gat::ModelValue`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `v` is not a valid encoding.
    fn bundle_from_value(v: &ModelValue) -> Result<Self::Bundle, String>;

    /// Construct a resolved bundle from genre metadata.
    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError>;
    /// Project a bundle back to its genre metadata.
    fn project(b: &Self::Bundle) -> Self::Genre;
    /// Merge genre metadata.
    fn merge_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre;
    /// Merge resolved bundles.
    fn merge_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle;
}

/// Build a [`panproto_gat::Model`] for the bundle-section merge theory from a
/// [`BundleSectionMerge`] impl and finite carriers for the two sorts.
pub fn section_merge_model<F: BundleSectionMerge>(
    name: impl Into<String>,
    genre_carrier: &[F::Genre],
    bundle_carrier: &[F::Bundle],
) -> Model {
    let mut model = Model::new(name);
    model.add_sort(
        section_merge::GENRE,
        genre_carrier.iter().map(F::genre_to_value).collect(),
    );
    model.add_sort(
        section_merge::BUNDLE,
        bundle_carrier.iter().map(F::bundle_to_value).collect(),
    );

    model.add_op(section_merge::LIFT_OP, |args: &[ModelValue]| {
        let g = F::genre_from_value(&args[0]).map_err(GatError::ModelError)?;
        let bundle = F::lift(&g).map_err(|error| GatError::ModelError(error.to_string()))?;
        Ok(F::bundle_to_value(&bundle))
    });
    model.add_op(section_merge::PROJECT_OP, |args: &[ModelValue]| {
        let b = F::bundle_from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(F::genre_to_value(&F::project(&b)))
    });
    model.add_op(section_merge::MERGE_GENRE_OP, |args: &[ModelValue]| {
        let a = F::genre_from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = F::genre_from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(F::genre_to_value(&F::merge_genre(&a, &b)))
    });
    model.add_op(section_merge::MERGE_BUNDLE_OP, |args: &[ModelValue]| {
        let a = F::bundle_from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = F::bundle_from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(F::bundle_to_value(&F::merge_bundle(&a, &b)))
    });

    model
}

/// Run [`panproto_gat::check_model_with_options`] (unbounded enumeration)
/// against the [`crate::theories::section_merge::theory`] for a concrete
/// bundle-section merge on the supplied finite carriers.
///
/// # Errors
///
/// Returns any [`GatError`] raised during type inference or model evaluation.
/// A successful return with an empty `Vec` means both named equations held on
/// every assignment drawn from the supplied carriers. This is a global proof
/// only when both slices are complete finite carriers; otherwise it is a
/// bounded check.
pub fn check_section_merge_model<F: BundleSectionMerge>(
    name: impl Into<String>,
    genre_carrier: &[F::Genre],
    bundle_carrier: &[F::Bundle],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = section_merge::theory();
    let model = section_merge_model::<F>(name, genre_carrier, bundle_carrier);
    let opts = CheckModelOptions { max_assignments: 0 };
    check_model_with_options(&model, &theory, &opts)
}
