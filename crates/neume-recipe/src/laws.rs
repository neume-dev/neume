//! Bridge from a Rust fibration impl to
//! [`panproto_gat::Model`] + [`panproto_gat::check_model`].

use panproto_gat::{
    CheckModelOptions, EquationViolation, GatError, Model, ModelValue, check_model_with_options,
};

use crate::theories::fibration;

/// Trait carrying the [`panproto_gat::ModelValue`] interop for a fibration's
/// `Genre` and `Bundle` sorts, plus the four operations the
/// [`crate::theories::fibration::theory`] expects (`lift`, `project`,
/// `pushout_genre`, `pushout_bundle`).
///
/// Every concrete fibration instance implements this; the
/// [`check_fibration_model`] free function turns the impl into a
/// `panproto_gat::Model` and runs `check_model_with_options(..unbounded..)`
/// over the carriers the caller supplies.
pub trait FibrationValueRoundTrip: Send + Sync + 'static {
    /// Carrier of the `Genre` sort.
    type Genre: Clone + Send + Sync + 'static;
    /// Carrier of the `Bundle` sort.
    type Bundle: Clone + Send + Sync + 'static;
    /// Failure raised when a base value cannot be resolved into its fibre.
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

    /// Cartesian lift from base to total category.
    fn lift(g: &Self::Genre) -> Result<Self::Bundle, Self::LiftError>;
    /// Forgetful projection from total category to base.
    fn project(b: &Self::Bundle) -> Self::Genre;
    /// Three-way pushout in the base.
    fn pushout_genre(a: &Self::Genre, b: &Self::Genre) -> Self::Genre;
    /// Three-way pushout in the total category.
    fn pushout_bundle(a: &Self::Bundle, b: &Self::Bundle) -> Self::Bundle;
}

/// Build a [`panproto_gat::Model`] for the fibration theory from a
/// [`FibrationValueRoundTrip`] impl and finite carriers for the two sorts.
pub fn fibration_model<F: FibrationValueRoundTrip>(
    name: impl Into<String>,
    genre_carrier: &[F::Genre],
    bundle_carrier: &[F::Bundle],
) -> Model {
    let mut model = Model::new(name);
    model.add_sort(
        fibration::GENRE,
        genre_carrier.iter().map(F::genre_to_value).collect(),
    );
    model.add_sort(
        fibration::BUNDLE,
        bundle_carrier.iter().map(F::bundle_to_value).collect(),
    );

    model.add_op(fibration::LIFT_OP, |args: &[ModelValue]| {
        let g = F::genre_from_value(&args[0]).map_err(GatError::ModelError)?;
        let bundle = F::lift(&g).map_err(|error| GatError::ModelError(error.to_string()))?;
        Ok(F::bundle_to_value(&bundle))
    });
    model.add_op(fibration::PROJECT_OP, |args: &[ModelValue]| {
        let b = F::bundle_from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(F::genre_to_value(&F::project(&b)))
    });
    model.add_op(fibration::PUSHOUT_OP, |args: &[ModelValue]| {
        let a = F::genre_from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = F::genre_from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(F::genre_to_value(&F::pushout_genre(&a, &b)))
    });
    model.add_op(fibration::PUSHOUT_BUNDLE_OP, |args: &[ModelValue]| {
        let a = F::bundle_from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = F::bundle_from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(F::bundle_to_value(&F::pushout_bundle(&a, &b)))
    });

    model
}

/// Run [`panproto_gat::check_model_with_options`] (unbounded enumeration)
/// against the [`crate::theories::fibration::theory`] for a concrete
/// fibration on the supplied finite carriers.
///
/// # Errors
///
/// Returns any [`GatError`] raised during type inference or model evaluation.
/// A successful return with an empty `Vec` means every fibration axiom held
/// on every assignment drawn from the carriers.
pub fn check_fibration_model<F: FibrationValueRoundTrip>(
    name: impl Into<String>,
    genre_carrier: &[F::Genre],
    bundle_carrier: &[F::Bundle],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = fibration::theory();
    let model = fibration_model::<F>(name, genre_carrier, bundle_carrier);
    let opts = CheckModelOptions { max_assignments: 0 };
    check_model_with_options(&model, &theory, &opts)
}
