//! Bridge from Rust trait impls to [`panproto_gat::Model`] + [`panproto_gat::check_model`].
//!
//! Every [`crate::traits::Group`] implementation can be registered as a
//! [`panproto_gat::Model`] of [`crate::theories::group::theory`] by enumerating its
//! finite carrier and wrapping its operations as closures. [`check_group_model`]
//! returns the list of [`panproto_gat::EquationViolation`] produced by
//! [`panproto_gat::check_model`]; an empty list means the impl satisfies every
//! group axiom on the supplied sample.
//!
//! For finite groups (such as [`crate::instances::zn::Zn`]), passing the full
//! carrier produces a complete mathematical verification: there are no untested
//! variable assignments. For infinite or open-ended carriers we sample a finite
//! sub-carrier; the resulting check is sound (any violation is a true violation)
//! but not complete (no violation does not prove the axiom holds everywhere).

use std::sync::Arc;

use panproto_gat::{
    CheckModelOptions, EquationViolation, GatError, Model, ModelValue, check_model_with_options,
};

use crate::law_test::{LawTestViolation, WitnessBinding};

impl LawTestViolation for EquationViolation {
    fn law_name(&self) -> &str {
        &self.equation
    }

    fn witness(&self) -> Vec<WitnessBinding> {
        let mut bindings = self
            .assignment
            .iter()
            .map(|(name, value)| WitnessBinding::new(name.as_ref(), format!("{value:?}")))
            .collect::<Vec<_>>();
        bindings.sort_by(|left, right| left.name.cmp(&right.name));
        bindings
    }

    fn assignment_indices(&self) -> Vec<usize> {
        Vec::new()
    }

    fn detail(&self) -> String {
        format!("lhs {:?} != rhs {:?}", self.lhs_value, self.rhs_value)
    }
}

/// Run `check_model` with an unbounded assignment limit. Use for finite
/// carriers where full enumeration is the mathematically complete check.
fn check_unbounded(
    model: &Model,
    theory: &panproto_gat::Theory,
) -> Result<Vec<EquationViolation>, GatError> {
    let opts = CheckModelOptions { max_assignments: 0 };
    check_model_with_options(model, theory, &opts)
}

use crate::instances::sieve::SieveNormal;
use crate::theories::{
    applicative, boolean_algebra, category, coalgebra, comonad, cyclic_tower, default_merge,
    ensemble_operad, functor, gis, group, group_action, groupoid, lattice, monad, query_pattern,
    signal, temporal_media_algebra, weighted_path,
};
use crate::traits::{
    AbelianGroup, Category, DistributiveWeightedPathAlgebra, Gis, Group, GroupAction, Groupoid,
    UnderlyingCategory, WeightedPathAlgebra,
};

/// Build the complete finite model used to certify query locality and
/// periodicity.
///
/// Query `0` is silence and query `1` emits one event in each of two adjacent
/// unit spans. Span `2` is their join, event observations are two-bit masks,
/// and the sole shift represents an integer multiple of the declared period.
#[must_use]
pub fn query_pattern_model(name: impl Into<String>) -> Model {
    let mut model = Model::new(name);
    model.add_sort(
        query_pattern::QUERY,
        vec![ModelValue::Int(0), ModelValue::Int(1)],
    );
    model.add_sort(query_pattern::ADJACENT_PAIR, vec![ModelValue::Int(0)]);
    model.add_sort(
        query_pattern::SPAN,
        vec![ModelValue::Int(0), ModelValue::Int(1), ModelValue::Int(2)],
    );
    model.add_sort(
        query_pattern::EVENTS,
        (0..=3).map(ModelValue::Int).collect(),
    );
    model.add_sort(query_pattern::SHIFT, vec![ModelValue::Int(0)]);
    model.add_op(query_pattern::QUERY_OP, |args| {
        let [ModelValue::Int(query), ModelValue::Int(span)] = args else {
            return Err(GatError::ModelError(
                "query expects integer query and span".into(),
            ));
        };
        let events = if *query == 0 {
            0
        } else {
            match span {
                0 => 1,
                1 => 2,
                2 => 3,
                _ => return Err(GatError::ModelError("unknown span".into())),
            }
        };
        Ok(ModelValue::Int(events))
    });
    model.add_op(query_pattern::LEFT_OP, |_| Ok(ModelValue::Int(0)));
    model.add_op(query_pattern::RIGHT_OP, |_| Ok(ModelValue::Int(1)));
    model.add_op(query_pattern::JOIN_OP, |_| Ok(ModelValue::Int(2)));
    model.add_op(query_pattern::EVENTS_CONCAT_OP, |args| {
        let [ModelValue::Int(left), ModelValue::Int(right)] = args else {
            return Err(GatError::ModelError(
                "events_concat expects integer masks".into(),
            ));
        };
        Ok(ModelValue::Int(left | right))
    });
    model.add_op(query_pattern::SHIFT_SPAN_OP, |args| {
        let [span, ModelValue::Int(0)] = args else {
            return Err(GatError::ModelError(
                "shift_span expects the certified period shift".into(),
            ));
        };
        Ok(span.clone())
    });
    model.add_op(query_pattern::SHIFT_EVENTS_OP, |args| {
        let [events, ModelValue::Int(0)] = args else {
            return Err(GatError::ModelError(
                "shift_events expects the certified period shift".into(),
            ));
        };
        Ok(events.clone())
    });
    model
}

/// Exhaustively certify the bundled finite query-pattern carrier.
///
/// # Errors
///
/// Returns any model-construction or equation-checking error.
pub fn check_query_pattern_model(
    name: impl Into<String>,
) -> Result<Vec<EquationViolation>, GatError> {
    check_unbounded(&query_pattern_model(name), &query_pattern::theory())
}

/// Build the finite model used to certify pointwise signal operations.
///
/// The carrier is the closed three-value lattice `Z/3Z`, interpreted as
/// constant signals and their samples. Two tick observations witness that
/// the laws are pointwise rather than tied to one distinguished tick.
#[must_use]
pub fn signal_model(name: impl Into<String>) -> Model {
    let mut model = Model::new(name);
    let lattice = (0..3).map(ModelValue::Int).collect::<Vec<_>>();
    model.add_sort(signal::SIGNAL, lattice.clone());
    model.add_sort(signal::VALUE, lattice);
    model.add_sort(signal::TICK, vec![ModelValue::Int(0), ModelValue::Int(1)]);
    model.add_op(signal::ZERO_OP, |_| Ok(ModelValue::Int(0)));
    model.add_op(signal::ONE_OP, |_| Ok(ModelValue::Int(1)));
    model.add_op(signal::SUM_OP, mod_three_binary("signal_sum", |a, b| a + b));
    model.add_op(
        signal::PRODUCT_OP,
        mod_three_binary("signal_product", |a, b| a * b),
    );
    model.add_op(signal::SAMPLE_OP, |args| {
        let [ModelValue::Int(value), ModelValue::Int(_tick)] = args else {
            return Err(GatError::ModelError(
                "sample expects integer signal and tick".into(),
            ));
        };
        Ok(ModelValue::Int(*value))
    });
    model.add_op(
        signal::VALUE_SUM_OP,
        mod_three_binary("value_sum", |a, b| a + b),
    );
    model.add_op(
        signal::VALUE_PRODUCT_OP,
        mod_three_binary("value_product", |a, b| a * b),
    );
    model
}

/// Exhaustively certify the bundled finite pointwise-signal carrier.
///
/// # Errors
///
/// Returns any model-construction or equation-checking error.
pub fn check_signal_model(name: impl Into<String>) -> Result<Vec<EquationViolation>, GatError> {
    check_unbounded(&signal_model(name), &signal::theory())
}

fn mod_three_binary(
    name: &'static str,
    operation: impl Fn(i64, i64) -> i64 + Send + Sync + 'static,
) -> impl Fn(&[ModelValue]) -> Result<ModelValue, GatError> + Send + Sync + 'static {
    move |args| {
        let [ModelValue::Int(left), ModelValue::Int(right)] = args else {
            return Err(GatError::ModelError(format!(
                "{name} expects two integer values"
            )));
        };
        Ok(ModelValue::Int(operation(*left, *right).rem_euclid(3)))
    }
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::group::theory`] from a
/// Rust [`Group`] impl and a finite sub-carrier.
///
/// The carrier supplied here is the universe over which `check_model` will
/// enumerate variable assignments. For finite groups it should be the entire
/// carrier; for infinite groups, the model only certifies the axioms on the
/// chosen sub-carrier.
pub fn group_model<G: Group>(name: impl Into<String>, carrier: &[G]) -> Model {
    let mut model = Model::new(name);

    let carrier_values: Vec<ModelValue> = carrier.iter().map(Group::to_value).collect();
    model.add_sort(group::CARRIER, carrier_values);

    model.add_op(group::ID_OP, |_args: &[ModelValue]| {
        Ok(G::identity().to_value())
    });

    model.add_op(group::OP_OP, |args: &[ModelValue]| {
        if args.len() != 2 {
            return Err(GatError::ModelError(format!(
                "op expects 2 args, got {}",
                args.len()
            )));
        }
        let a = G::from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = G::from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(a.op(&b).to_value())
    });

    model.add_op(group::INV_OP, |args: &[ModelValue]| {
        if args.len() != 1 {
            return Err(GatError::ModelError(format!(
                "inverse expects 1 arg, got {}",
                args.len()
            )));
        }
        let a = G::from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(a.inverse().to_value())
    });

    model
}

/// Run [`panproto_gat::check_model`] against the canonical group theory.
///
/// # Errors
///
/// Returns any [`GatError`] raised during sort inference or model evaluation.
/// A successful return with an empty `Vec` means every group axiom held on
/// every assignment drawn from the supplied carrier.
pub fn check_group_model<G: Group>(
    name: impl Into<String>,
    carrier: &[G],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = group::theory();
    let model = group_model::<G>(name, carrier);
    check_unbounded(&model, &theory)
}

/// Build a model of [`crate::theories::boolean_algebra::theory`] backed by
/// canonical sieve normal forms.
///
/// The supplied carrier must be closed under union, intersection, and
/// complement. [`SieveNormal::period_six_carrier`] is the complete
/// 64-element carrier used by the bundled certification.
pub fn boolean_algebra_model(name: impl Into<String>, carrier: &[SieveNormal]) -> Model {
    let mut model = Model::new(name);
    model.add_sort(
        boolean_algebra::CARRIER,
        carrier.iter().map(SieveNormal::to_model_value).collect(),
    );
    model.add_op(boolean_algebra::EMPTY_OP, |_args: &[ModelValue]| {
        Ok(SieveNormal::empty().to_model_value())
    });
    model.add_op(boolean_algebra::FULL_OP, |_args: &[ModelValue]| {
        Ok(SieveNormal::full().to_model_value())
    });
    model.add_op(boolean_algebra::UNION_OP, |args: &[ModelValue]| {
        let [left, right] = args else {
            return Err(GatError::ModelError(format!(
                "union expects 2 args, got {}",
                args.len()
            )));
        };
        let left = SieveNormal::from_model_value(left).map_err(GatError::ModelError)?;
        let right = SieveNormal::from_model_value(right).map_err(GatError::ModelError)?;
        left.union(&right)
            .map(|value| value.to_model_value())
            .map_err(|error| GatError::ModelError(error.to_string()))
    });
    model.add_op(boolean_algebra::INTER_OP, |args: &[ModelValue]| {
        let [left, right] = args else {
            return Err(GatError::ModelError(format!(
                "inter expects 2 args, got {}",
                args.len()
            )));
        };
        let left = SieveNormal::from_model_value(left).map_err(GatError::ModelError)?;
        let right = SieveNormal::from_model_value(right).map_err(GatError::ModelError)?;
        left.intersection(&right)
            .map(|value| value.to_model_value())
            .map_err(|error| GatError::ModelError(error.to_string()))
    });
    model.add_op(boolean_algebra::COMPL_OP, |args: &[ModelValue]| {
        let [value] = args else {
            return Err(GatError::ModelError(format!(
                "compl expects 1 arg, got {}",
                args.len()
            )));
        };
        SieveNormal::from_model_value(value)
            .map(|value| value.complement().to_model_value())
            .map_err(GatError::ModelError)
    });
    model
}

/// Exhaustively check canonical sieve normal forms against the Boolean-algebra
/// theory on a finite closed carrier.
///
/// # Errors
///
/// Returns any model-construction or evaluation error from
/// [`panproto_gat::check_model`].
pub fn check_boolean_algebra_model(
    name: impl Into<String>,
    carrier: &[SieveNormal],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = boolean_algebra::theory();
    let model = boolean_algebra_model(name, carrier);
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::group_action::theory`].
///
/// The `group_carrier` populates the `Carrier` sort; the `space_carrier` populates
/// the `X` sort. Both should be finite (or finite samples) for `check_model` to
/// terminate.
pub fn group_action_model<G, X>(
    name: impl Into<String>,
    group_carrier: &[G],
    space_carrier: &[X],
) -> Model
where
    G: Group,
    X: GroupAction<G> + ValueRoundTrip,
{
    let mut model = group_model::<G>(name, group_carrier);

    let space_values: Vec<ModelValue> = space_carrier.iter().map(X::to_modelvalue).collect();
    model
        .sort_interp
        .insert(group_action::X_SORT.to_owned(), space_values);

    model.add_op(group_action::ACT_OP, |args: &[ModelValue]| {
        if args.len() != 2 {
            return Err(GatError::ModelError(format!(
                "act expects 2 args, got {}",
                args.len()
            )));
        }
        let x = X::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let g = G::from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(x.act(&g).to_modelvalue())
    });

    model
}

/// Run [`panproto_gat::check_model`] against the group-action theory.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_group_action_model<G, X>(
    name: impl Into<String>,
    group_carrier: &[G],
    space_carrier: &[X],
) -> Result<Vec<EquationViolation>, GatError>
where
    G: Group,
    X: GroupAction<G> + ValueRoundTrip,
{
    let theory = group_action::theory();
    let model = group_action_model::<G, X>(name, group_carrier, space_carrier);
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::gis::theory`].
pub fn gis_model<X>(name: impl Into<String>, space_carrier: &[X]) -> Model
where
    X: Gis + ValueRoundTrip,
    X::G: Group,
{
    // The GIS theory extends GroupAction; the carrier for the group is derived
    // from the GIS by enumerating intervals between every (a, b) pair. For
    // simply transitive actions this yields the entire group; for finite spaces
    // it is complete.
    let mut group_carrier_set: Vec<X::G> = Vec::new();
    for a in space_carrier {
        for b in space_carrier {
            let g = X::interval(a, b);
            if !group_carrier_set.iter().any(|x| x == &g) {
                group_carrier_set.push(g);
            }
        }
    }

    let mut model = group_action_model::<X::G, X>(name, &group_carrier_set, space_carrier);

    model.add_op(gis::INTERVAL_OP, |args: &[ModelValue]| {
        if args.len() != 2 {
            return Err(GatError::ModelError(format!(
                "interval expects 2 args, got {}",
                args.len()
            )));
        }
        let a = X::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let b = X::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(<X::G as Group>::to_value(&X::interval(&a, &b)))
    });

    model
}

/// Run [`panproto_gat::check_model`] against the GIS theory.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_gis_model<X>(
    name: impl Into<String>,
    space_carrier: &[X],
) -> Result<Vec<EquationViolation>, GatError>
where
    X: Gis + ValueRoundTrip,
    X::G: Group,
{
    let theory = gis::theory();
    let model = gis_model::<X>(name, space_carrier);
    check_unbounded(&model, &theory)
}

/// Helper trait carrying [`panproto_gat::ModelValue`] interop for action spaces.
///
/// [`Group`] requires this surface as part of its trait (because the group is
/// the canonical use site); action spaces have an analogous obligation here so
/// the action carrier can flow through `check_model`. We avoid a blanket impl
/// over `Group` to prevent coherence conflicts with other action carriers.
pub trait ValueRoundTrip: Clone + 'static {
    /// Project to a [`panproto_gat::ModelValue`].
    fn to_modelvalue(&self) -> ModelValue;

    /// Recover from a [`panproto_gat::ModelValue`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `v` is not a valid encoding of `Self`.
    fn from_modelvalue(v: &ModelValue) -> Result<Self, String>;
}

// Blanket impl: every Group is its own action space (the regular action).
impl<G: Group> ValueRoundTrip for G {
    fn to_modelvalue(&self) -> ModelValue {
        Group::to_value(self)
    }

    fn from_modelvalue(v: &ModelValue) -> Result<Self, String> {
        <G as Group>::from_value(v)
    }
}

/// Round-trip for plain `i64`.
impl ValueRoundTrip for i64 {
    fn to_modelvalue(&self) -> ModelValue {
        ModelValue::Int(*self)
    }

    fn from_modelvalue(v: &ModelValue) -> Result<Self, String> {
        match v {
            ModelValue::Int(n) => Ok(*n),
            other => Err(format!("i64::from_modelvalue: expected Int, got {other:?}")),
        }
    }
}

/// Round-trip for `Option<i64>`.
impl ValueRoundTrip for Option<i64> {
    fn to_modelvalue(&self) -> ModelValue {
        match self {
            None => ModelValue::Null,
            Some(n) => ModelValue::Int(*n),
        }
    }

    fn from_modelvalue(v: &ModelValue) -> Result<Self, String> {
        match v {
            ModelValue::Null => Ok(None),
            ModelValue::Int(n) => Ok(Some(*n)),
            other => Err(format!(
                "Option<i64>::from_modelvalue: expected Int/Null, got {other:?}"
            )),
        }
    }
}

/// Run [`panproto_gat::check_model`] against the abelian-group theory.
///
/// Identical to [`check_group_model`] but the theory carries the extra
/// commutativity equation. A passing check certifies the impl is abelian on
/// the supplied sample.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_abelian_group_model<G: AbelianGroup>(
    name: impl Into<String>,
    carrier: &[G],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = lattice::theory();
    let model = group_model::<G>(name, carrier);
    check_unbounded(&model, &theory)
}

/// [`ModelValue`] interop for the object and morphism sorts of a
/// [`Category`].
///
/// Implementations must be injective on each supplied finite carrier so that
/// law failures identify the exact Rust values that produced them.
pub trait CategoryValueRoundTrip: Category {
    /// Project an object to a Panproto model value.
    fn obj_to_value(object: &Self::Obj) -> ModelValue;

    /// Recover an object from its model representation.
    ///
    /// # Errors
    ///
    /// Returns an error when `value` is not a valid object encoding.
    fn obj_from_value(value: &ModelValue) -> Result<Self::Obj, String>;

    /// Project a morphism to a Panproto model value.
    fn mor_to_value(morphism: &Self::Mor) -> ModelValue;

    /// Recover a morphism from its model representation.
    ///
    /// # Errors
    ///
    /// Returns an error when `value` is not a valid morphism encoding.
    fn mor_from_value(value: &ModelValue) -> Result<Self::Mor, String>;
}

/// Let any checked groupoid model inhabit its underlying ordinary category.
impl<G> CategoryValueRoundTrip for UnderlyingCategory<G>
where
    G: GroupoidValueRoundTrip,
{
    fn obj_to_value(object: &Self::Obj) -> ModelValue {
        G::obj_to_value(object)
    }

    fn obj_from_value(value: &ModelValue) -> Result<Self::Obj, String> {
        G::obj_from_value(value)
    }

    fn mor_to_value(morphism: &Self::Mor) -> ModelValue {
        G::mor_to_value(morphism)
    }

    fn mor_from_value(value: &ModelValue) -> Result<Self::Mor, String> {
        G::mor_from_value(value)
    }
}

/// Build a finite Panproto model of [`crate::theories::category::theory`].
///
/// The model exposes the total parts of the signature directly. Calling its
/// `compose` operation with non-composable morphisms returns a typed model
/// error; [`check_category_model`] applies the composability predicate before
/// evaluating category equations.
#[must_use]
pub fn category_model<C>(name: impl Into<String>, objects: &[C::Obj], morphisms: &[C::Mor]) -> Model
where
    C: CategoryValueRoundTrip + Default,
{
    let mut model = Model::new(name);
    model.add_sort(category::OBJ, objects.iter().map(C::obj_to_value).collect());
    model.add_sort(
        category::MOR,
        morphisms.iter().map(C::mor_to_value).collect(),
    );
    model.add_op(category::SRC_OP, |args: &[ModelValue]| {
        let morphism = C::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(C::obj_to_value(&C::default().src(&morphism)))
    });
    model.add_op(category::TGT_OP, |args: &[ModelValue]| {
        let morphism = C::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(C::obj_to_value(&C::default().tgt(&morphism)))
    });
    model.add_op(category::ID_OP, |args: &[ModelValue]| {
        let object = C::obj_from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(C::mor_to_value(&C::default().id(&object)))
    });
    model.add_op(category::COMPOSE_OP, |args: &[ModelValue]| {
        let first = C::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        let second = C::mor_from_value(&args[1]).map_err(GatError::ModelError)?;
        let composed = C::default().compose(&first, &second).ok_or_else(|| {
            GatError::ModelError("compose received non-composable morphisms".to_owned())
        })?;
        Ok(C::mor_to_value(&composed))
    });
    model
}

/// Exhaustively check an ordinary category on complete finite carriers.
///
/// In addition to the category equations, this checks carrier closure and the
/// dependent typing judgment that composition is defined exactly for pairs
/// satisfying `tgt(f) == src(g)`. Passing complete carriers is therefore a
/// complete finite verification, not a random sample.
///
/// # Errors
///
/// Returns a Panproto model error only if a supplied value cannot be converted
/// through its declared [`CategoryValueRoundTrip`] representation.
pub fn check_category_model<C>(
    _name: impl Into<String>,
    objects: &[C::Obj],
    morphisms: &[C::Mor],
) -> Result<Vec<EquationViolation>, GatError>
where
    C: CategoryValueRoundTrip + Default,
{
    let category = C::default();
    let object_values: Vec<ModelValue> = objects.iter().map(C::obj_to_value).collect();
    let morphism_values: Vec<ModelValue> = morphisms.iter().map(C::mor_to_value).collect();
    let mut violations = Vec::new();
    let mut record = |equation: &str,
                      values: Vec<(&str, ModelValue)>,
                      lhs_value: ModelValue,
                      rhs_value: ModelValue| {
        violations.push(EquationViolation {
            equation: Arc::from(equation),
            assignment: values
                .into_iter()
                .map(|(name, value)| (Arc::from(name), value))
                .collect(),
            lhs_value,
            rhs_value,
        });
    };

    for object in objects {
        let object_value = C::obj_to_value(object);
        let identity = category.id(object);
        let identity_value = C::mor_to_value(&identity);
        if !morphism_values.contains(&identity_value) {
            record(
                "id_in_carrier",
                vec![("a", object_value.clone())],
                identity_value.clone(),
                ModelValue::Str("member of Mor".to_owned()),
            );
        }
        let source = C::obj_to_value(&category.src(&identity));
        let target = C::obj_to_value(&category.tgt(&identity));
        if source != object_value {
            record(
                "id_src",
                vec![("a", object_value.clone())],
                source,
                object_value.clone(),
            );
        }
        if target != object_value {
            record(
                "id_tgt",
                vec![("a", object_value.clone())],
                target,
                object_value,
            );
        }
    }

    for morphism in morphisms {
        let morphism_value = C::mor_to_value(morphism);
        let source = category.src(morphism);
        let target = category.tgt(morphism);
        let source_value = C::obj_to_value(&source);
        let target_value = C::obj_to_value(&target);
        if !object_values.contains(&source_value) {
            record(
                "src_in_carrier",
                vec![("f", morphism_value.clone())],
                source_value,
                ModelValue::Str("member of Obj".to_owned()),
            );
        }
        if !object_values.contains(&target_value) {
            record(
                "tgt_in_carrier",
                vec![("f", morphism_value.clone())],
                target_value,
                ModelValue::Str("member of Obj".to_owned()),
            );
        }

        for (equation, actual) in [
            ("left_id", category.compose(&category.id(&source), morphism)),
            (
                "right_id",
                category.compose(morphism, &category.id(&target)),
            ),
        ] {
            if actual.as_ref() != Some(morphism) {
                record(
                    equation,
                    vec![("f", morphism_value.clone())],
                    actual.as_ref().map_or(ModelValue::Null, C::mor_to_value),
                    morphism_value.clone(),
                );
            }
        }
    }

    for first in morphisms {
        for second in morphisms {
            let composable = category.tgt(first) == category.src(second);
            let actual = category.compose(first, second);
            if actual.is_some() != composable {
                record(
                    "compose_defined",
                    vec![
                        ("f", C::mor_to_value(first)),
                        ("g", C::mor_to_value(second)),
                    ],
                    actual.as_ref().map_or(ModelValue::Null, C::mor_to_value),
                    if composable {
                        ModelValue::Str("defined".to_owned())
                    } else {
                        ModelValue::Null
                    },
                );
            }

            let Some(composed) = actual else {
                continue;
            };
            if !composable {
                continue;
            }

            let composed_value = C::mor_to_value(&composed);
            if !morphism_values.contains(&composed_value) {
                record(
                    "compose_in_carrier",
                    vec![
                        ("f", C::mor_to_value(first)),
                        ("g", C::mor_to_value(second)),
                    ],
                    composed_value.clone(),
                    ModelValue::Str("member of Mor".to_owned()),
                );
            }
            let actual_source = C::obj_to_value(&category.src(&composed));
            let expected_source = C::obj_to_value(&category.src(first));
            if actual_source != expected_source {
                record(
                    "compose_src",
                    vec![
                        ("f", C::mor_to_value(first)),
                        ("g", C::mor_to_value(second)),
                    ],
                    actual_source,
                    expected_source,
                );
            }
            let actual_target = C::obj_to_value(&category.tgt(&composed));
            let expected_target = C::obj_to_value(&category.tgt(second));
            if actual_target != expected_target {
                record(
                    "compose_tgt",
                    vec![
                        ("f", C::mor_to_value(first)),
                        ("g", C::mor_to_value(second)),
                    ],
                    actual_target,
                    expected_target,
                );
            }

            for third in morphisms {
                if category.tgt(second) != category.src(third) {
                    continue;
                }
                let left = category
                    .compose(first, second)
                    .and_then(|prefix| category.compose(&prefix, third));
                let right = category
                    .compose(second, third)
                    .and_then(|suffix| category.compose(first, &suffix));
                if left != right {
                    record(
                        "assoc",
                        vec![
                            ("f", C::mor_to_value(first)),
                            ("g", C::mor_to_value(second)),
                            ("h", C::mor_to_value(third)),
                        ],
                        left.as_ref().map_or(ModelValue::Null, C::mor_to_value),
                        right.as_ref().map_or(ModelValue::Null, C::mor_to_value),
                    );
                }
            }
        }
    }

    Ok(violations)
}

/// [`ModelValue`] interop for a [`WeightedPathAlgebra`] weight carrier.
///
/// Implementations must be injective on the supplied bounded carrier and must
/// round-trip values produced by all four algebra operations. Unlike a
/// finite-carrier index encoding, a structural encoding permits intermediate
/// sequential sums to fall outside the input sample while remaining
/// evaluable. The checker can therefore exhaustively test every assignment
/// from a useful finite bound without pretending that an infinite additive
/// carrier is finite and closed.
pub trait WeightedPathValueRoundTrip: WeightedPathAlgebra {
    /// Encode a weight for Panproto.
    fn weight_to_value(weight: &Self::Weight) -> ModelValue;

    /// Decode a weight produced by [`Self::weight_to_value`].
    ///
    /// # Errors
    ///
    /// Returns an error when `value` is not a valid weight representation.
    fn weight_from_value(value: &ModelValue) -> Result<Self::Weight, String>;
}

/// Build a bounded Panproto model of weighted-path operations.
///
/// Variables range over `carrier`. Intermediate results remain structurally
/// encoded and need not occur in that input carrier, which is essential for
/// exact unbounded natural costs.
#[must_use]
pub fn weighted_path_model<A>(name: impl Into<String>, carrier: &[A::Weight], algebra: A) -> Model
where
    A: WeightedPathValueRoundTrip,
{
    let mut model = Model::new(name);
    model.add_sort(
        weighted_path::WEIGHT,
        carrier.iter().map(A::weight_to_value).collect(),
    );

    let zero_algebra = algebra.clone();
    model.add_op(weighted_path::ZERO_OP, move |args: &[ModelValue]| {
        if !args.is_empty() {
            return Err(GatError::ModelError(format!(
                "zero expects 0 args, got {}",
                args.len()
            )));
        }
        Ok(A::weight_to_value(&zero_algebra.zero()))
    });

    let one_algebra = algebra.clone();
    model.add_op(weighted_path::ONE_OP, move |args: &[ModelValue]| {
        if !args.is_empty() {
            return Err(GatError::ModelError(format!(
                "one expects 0 args, got {}",
                args.len()
            )));
        }
        Ok(A::weight_to_value(&one_algebra.one()))
    });

    let sequential_algebra = algebra.clone();
    model.add_op(
        weighted_path::SEQUENTIAL_OP,
        move |args: &[ModelValue]| {
            let [left, right] = args else {
                return Err(GatError::ModelError(format!(
                    "sequential expects 2 args, got {}",
                    args.len()
                )));
            };
            let left = A::weight_from_value(left).map_err(GatError::ModelError)?;
            let right = A::weight_from_value(right).map_err(GatError::ModelError)?;
            Ok(A::weight_to_value(
                &sequential_algebra.sequential(&left, &right),
            ))
        },
    );

    model.add_op(
        weighted_path::ALTERNATIVE_OP,
        move |args: &[ModelValue]| {
            let [left, right] = args else {
                return Err(GatError::ModelError(format!(
                    "alternative expects 2 args, got {}",
                    args.len()
                )));
            };
            let left = A::weight_from_value(left).map_err(GatError::ModelError)?;
            let right = A::weight_from_value(right).map_err(GatError::ModelError)?;
            Ok(A::weight_to_value(&algebra.alternative(&left, &right)))
        },
    );
    model
}

/// Exhaustively check the base weighted-path laws on a bounded input carrier.
///
/// The returned result is complete for all assignments drawn from `carrier`.
/// It is not a proof over the entire infinite exact-cost carrier. In addition
/// to the equations, the checker records `zero_distinct_from_one` when hard
/// infeasibility is collapsed into the reachable empty path.
///
/// # Errors
///
/// Returns a Panproto model error if a supplied or derived weight fails its
/// declared round trip.
pub fn check_weighted_path_model<A>(
    name: impl Into<String>,
    carrier: &[A::Weight],
    algebra: A,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: WeightedPathValueRoundTrip,
{
    check_weighted_path_against(name, carrier, algebra, &weighted_path::theory())
}

/// Exhaustively check the idempotent-semiring laws on a bounded input carrier.
///
/// The stronger trait bound is the implementation's global claim that its
/// policy order is translation invariant. This checker tests that claim,
/// including both distributive laws, for all assignments in `carrier`.
///
/// # Errors
///
/// As [`check_weighted_path_model`].
pub fn check_weighted_path_semiring_model<A>(
    name: impl Into<String>,
    carrier: &[A::Weight],
    algebra: A,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: WeightedPathValueRoundTrip + DistributiveWeightedPathAlgebra,
{
    check_weighted_path_against(name, carrier, algebra, &weighted_path::semiring_theory())
}

fn check_weighted_path_against<A>(
    name: impl Into<String>,
    carrier: &[A::Weight],
    algebra: A,
    theory: &panproto_gat::Theory,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: WeightedPathValueRoundTrip,
{
    let zero = algebra.zero();
    let one = algebra.one();
    let mut violations = check_unbounded(&weighted_path_model(name, carrier, algebra), theory)?;
    if zero == one {
        violations.push(EquationViolation {
            equation: Arc::from("zero_distinct_from_one"),
            assignment: [].into_iter().collect(),
            lhs_value: A::weight_to_value(&zero),
            rhs_value: A::weight_to_value(&one),
        });
    }
    Ok(violations)
}

/// Helper trait carrying [`panproto_gat::ModelValue`] interop for groupoid
/// objects and morphisms. Analogous to [`ValueRoundTrip`] but for two sorts.
pub trait GroupoidValueRoundTrip: Groupoid {
    /// Project an object to a [`panproto_gat::ModelValue`].
    fn obj_to_value(o: &Self::Obj) -> ModelValue;

    /// Recover an object from a [`panproto_gat::ModelValue`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `v` is not a valid encoding of `Self::Obj`.
    fn obj_from_value(v: &ModelValue) -> Result<Self::Obj, String>;

    /// Project a morphism to a [`panproto_gat::ModelValue`].
    fn mor_to_value(m: &Self::Mor) -> ModelValue;

    /// Recover a morphism from a [`panproto_gat::ModelValue`].
    ///
    /// # Errors
    ///
    /// Returns an error string if `v` is not a valid encoding of `Self::Mor`.
    fn mor_from_value(v: &ModelValue) -> Result<Self::Mor, String>;
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::groupoid::theory`].
///
/// `objects` and `morphisms` are the finite carriers of the two sorts.
pub fn groupoid_model<Gd>(
    name: impl Into<String>,
    objects: &[Gd::Obj],
    morphisms: &[Gd::Mor],
) -> Model
where
    Gd: GroupoidValueRoundTrip + Default,
{
    let mut model = Model::new(name);

    model.add_sort(
        groupoid::OBJ,
        objects.iter().map(Gd::obj_to_value).collect(),
    );
    model.add_sort(
        groupoid::MOR,
        morphisms.iter().map(Gd::mor_to_value).collect(),
    );

    model.add_op(groupoid::SRC_OP, |args: &[ModelValue]| {
        let f = Gd::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        let g = Gd::default();
        Ok(Gd::obj_to_value(&g.src(&f)))
    });
    model.add_op(groupoid::TGT_OP, |args: &[ModelValue]| {
        let f = Gd::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        let g = Gd::default();
        Ok(Gd::obj_to_value(&g.tgt(&f)))
    });
    model.add_op(groupoid::ID_OP, |args: &[ModelValue]| {
        let a = Gd::obj_from_value(&args[0]).map_err(GatError::ModelError)?;
        let g = Gd::default();
        Ok(Gd::mor_to_value(&g.id(&a)))
    });
    model.add_op(groupoid::COMPOSE_OP, |args: &[ModelValue]| {
        let f = Gd::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        let h = Gd::mor_from_value(&args[1]).map_err(GatError::ModelError)?;
        let g = Gd::default();
        let composed = g.compose(&f, &h).ok_or_else(|| {
            GatError::ModelError("compose received non-composable morphisms".to_owned())
        })?;
        Ok(Gd::mor_to_value(&composed))
    });
    model.add_op(groupoid::INVERSE_OP, |args: &[ModelValue]| {
        let f = Gd::mor_from_value(&args[0]).map_err(GatError::ModelError)?;
        let g = Gd::default();
        Ok(Gd::mor_to_value(&g.inverse(&f)))
    });

    model
}

/// Check the groupoid laws over finite object and morphism carriers.
///
/// Composition equations are evaluated only on assignments satisfying the
/// source/target typing predicate. The checker also verifies that implementations
/// return `None` for non-composable pairs and `Some` for composable pairs.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_groupoid_model<Gd>(
    _name: impl Into<String>,
    objects: &[Gd::Obj],
    morphisms: &[Gd::Mor],
) -> Result<Vec<EquationViolation>, GatError>
where
    Gd: GroupoidValueRoundTrip + Default,
{
    let groupoid = Gd::default();
    let mut violations = Vec::new();
    let mut record = |equation: &str,
                      values: Vec<(&str, ModelValue)>,
                      lhs_value: ModelValue,
                      rhs_value: ModelValue| {
        violations.push(EquationViolation {
            equation: Arc::from(equation),
            assignment: values
                .into_iter()
                .map(|(name, value)| (Arc::from(name), value))
                .collect(),
            lhs_value,
            rhs_value,
        });
    };

    for object in objects {
        let identity = groupoid.id(object);
        let object_value = Gd::obj_to_value(object);
        let src_value = Gd::obj_to_value(&groupoid.src(&identity));
        let tgt_value = Gd::obj_to_value(&groupoid.tgt(&identity));
        if src_value != object_value {
            record(
                "id_src",
                vec![("a", object_value.clone())],
                src_value,
                object_value.clone(),
            );
        }
        if tgt_value != object_value {
            record(
                "id_tgt",
                vec![("a", object_value.clone())],
                tgt_value,
                object_value,
            );
        }
    }

    for f in morphisms {
        let f_value = Gd::mor_to_value(f);
        let src = groupoid.src(f);
        let tgt = groupoid.tgt(f);
        let inverse = groupoid.inverse(f);

        let inverse_src = Gd::obj_to_value(&groupoid.src(&inverse));
        let inverse_tgt = Gd::obj_to_value(&groupoid.tgt(&inverse));
        let expected_inverse_src = Gd::obj_to_value(&tgt);
        let expected_inverse_tgt = Gd::obj_to_value(&src);
        if inverse_src != expected_inverse_src {
            record(
                "inv_src",
                vec![("f", f_value.clone())],
                inverse_src,
                expected_inverse_src,
            );
        }
        if inverse_tgt != expected_inverse_tgt {
            record(
                "inv_tgt",
                vec![("f", f_value.clone())],
                inverse_tgt,
                expected_inverse_tgt,
            );
        }

        let expected = Some(f.clone());
        for (equation, actual) in [
            ("left_id", groupoid.compose(&groupoid.id(&src), f)),
            ("right_id", groupoid.compose(f, &groupoid.id(&tgt))),
        ] {
            if actual != expected {
                record(
                    equation,
                    vec![("f", f_value.clone())],
                    actual.as_ref().map_or(ModelValue::Null, Gd::mor_to_value),
                    f_value.clone(),
                );
            }
        }

        for (equation, actual, identity) in [
            ("left_inv", groupoid.compose(&inverse, f), groupoid.id(&tgt)),
            (
                "right_inv",
                groupoid.compose(f, &inverse),
                groupoid.id(&src),
            ),
        ] {
            if actual.as_ref() != Some(&identity) {
                record(
                    equation,
                    vec![("f", f_value.clone())],
                    actual.as_ref().map_or(ModelValue::Null, Gd::mor_to_value),
                    Gd::mor_to_value(&identity),
                );
            }
        }
    }

    for f in morphisms {
        for g in morphisms {
            let composable = groupoid.tgt(f) == groupoid.src(g);
            let actual = groupoid.compose(f, g);
            if actual.is_some() != composable {
                record(
                    "compose_defined",
                    vec![("f", Gd::mor_to_value(f)), ("g", Gd::mor_to_value(g))],
                    actual.as_ref().map_or(ModelValue::Null, Gd::mor_to_value),
                    if composable {
                        ModelValue::Str("defined".to_owned())
                    } else {
                        ModelValue::Null
                    },
                );
            }

            if !composable {
                continue;
            }
            for h in morphisms {
                if groupoid.tgt(g) != groupoid.src(h) {
                    continue;
                }
                let fg = groupoid.compose(f, g);
                let gh = groupoid.compose(g, h);
                let lhs = fg
                    .as_ref()
                    .and_then(|composed| groupoid.compose(composed, h));
                let rhs = gh
                    .as_ref()
                    .and_then(|composed| groupoid.compose(f, composed));
                if lhs != rhs {
                    record(
                        "assoc",
                        vec![
                            ("f", Gd::mor_to_value(f)),
                            ("g", Gd::mor_to_value(g)),
                            ("h", Gd::mor_to_value(h)),
                        ],
                        lhs.as_ref().map_or(ModelValue::Null, Gd::mor_to_value),
                        rhs.as_ref().map_or(ModelValue::Null, Gd::mor_to_value),
                    );
                }
            }
        }
    }

    Ok(violations)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::cyclic_tower::theory`].
///
/// Takes the full carriers of the two cyclic groups (`top_carrier` for `Top`,
/// `bot_carrier` for `Bot`) and a quotient function. The model interprets the
/// top and bottom groups' operations through [`Group`] impls of the two
/// carriers and `q` through the supplied `quotient` closure.
pub fn cyclic_tower2_model<T, B, Q>(
    name: impl Into<String>,
    top_carrier: &[T],
    bot_carrier: &[B],
    quotient: Q,
) -> Model
where
    T: Group + 'static,
    B: Group + 'static,
    Q: Fn(&T) -> B + Send + Sync + Copy + 'static,
{
    let mut model = Model::new(name);

    model.add_sort(
        cyclic_tower::TOP,
        top_carrier.iter().map(Group::to_value).collect(),
    );
    model.add_sort(
        cyclic_tower::BOT,
        bot_carrier.iter().map(Group::to_value).collect(),
    );

    model.add_op(cyclic_tower::ID_TOP_OP, |_| Ok(T::identity().to_value()));
    model.add_op(cyclic_tower::ID_BOT_OP, |_| Ok(B::identity().to_value()));
    model.add_op(cyclic_tower::OP_TOP_OP, |args: &[ModelValue]| {
        let a = T::from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = T::from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(a.op(&b).to_value())
    });
    model.add_op(cyclic_tower::OP_BOT_OP, |args: &[ModelValue]| {
        let a = B::from_value(&args[0]).map_err(GatError::ModelError)?;
        let b = B::from_value(&args[1]).map_err(GatError::ModelError)?;
        Ok(a.op(&b).to_value())
    });
    model.add_op(cyclic_tower::INV_TOP_OP, |args: &[ModelValue]| {
        let a = T::from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(a.inverse().to_value())
    });
    model.add_op(cyclic_tower::INV_BOT_OP, |args: &[ModelValue]| {
        let a = B::from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(a.inverse().to_value())
    });
    model.add_op(cyclic_tower::QUOTIENT_OP, move |args: &[ModelValue]| {
        let a = T::from_value(&args[0]).map_err(GatError::ModelError)?;
        Ok(quotient(&a).to_value())
    });

    model
}

/// Run [`panproto_gat::check_model`] against the two-level cyclic-tower theory.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_cyclic_tower2_model<T, B, Q>(
    name: impl Into<String>,
    top_carrier: &[T],
    bot_carrier: &[B],
    quotient: Q,
) -> Result<Vec<EquationViolation>, GatError>
where
    T: Group + 'static,
    B: Group + 'static,
    Q: Fn(&T) -> B + Send + Sync + Copy + 'static,
{
    let theory = cyclic_tower::theory();
    let model = cyclic_tower2_model::<T, B, Q>(name, top_carrier, bot_carrier, quotient);
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of
/// [`crate::theories::default_merge::theory`].
///
/// Carrier is supplied as a vector; the default value is supplied separately and
/// must be in the carrier. Composition closure handles the merge.
pub fn default_merge_model<V, D, P, E>(
    name: impl Into<String>,
    carrier: &[V],
    default: D,
    merge: P,
) -> Model
where
    V: ValueRoundTrip + 'static,
    D: Fn() -> V + Send + Sync + Copy + 'static,
    P: Fn(&V, &V) -> Result<V, E> + Send + Sync + Copy + 'static,
    E: std::fmt::Display,
{
    let mut model = Model::new(name);
    model.add_sort(
        default_merge::V_SORT,
        carrier.iter().map(V::to_modelvalue).collect(),
    );
    model.add_op(default_merge::DEFAULT_OP, move |_| {
        Ok(default().to_modelvalue())
    });
    model.add_op(default_merge::MERGE_OP, move |args: &[ModelValue]| {
        let a = V::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let b = V::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        let merged = merge(&a, &b).map_err(|error| GatError::ModelError(error.to_string()))?;
        Ok(merged.to_modelvalue())
    });
    model
}

/// Run [`panproto_gat::check_model`] against the default-mediated merge
/// theory.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_default_merge_model<V, D, P, E>(
    name: impl Into<String>,
    carrier: &[V],
    default: D,
    merge: P,
) -> Result<Vec<EquationViolation>, GatError>
where
    V: ValueRoundTrip + 'static,
    D: Fn() -> V + Send + Sync + Copy + 'static,
    P: Fn(&V, &V) -> Result<V, E> + Send + Sync + Copy + 'static,
    E: std::fmt::Display,
{
    let theory = default_merge::theory();
    let model = default_merge_model::<V, D, P, E>(name, carrier, default, merge);
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of
/// [`crate::theories::temporal_media_algebra::theory`] from the
/// [`crate::instances::temporal_media`] instance over a finite normalised tree
/// carrier.
///
/// The carrier MUST be closed under normalised `seq` and `par` of its
/// elements, otherwise the operations may return values outside the
/// declared sort interpretation and `check_model` will report spurious
/// violations. Use [`crate::instances::temporal_media::normalized_carrier`]
/// for a depth-bounded closed carrier, and pass a `max_depth` at least 1
/// greater than the structural depth of the equations being checked.
pub fn temporal_media_algebra_model(
    name: impl Into<String>,
    carrier: &[crate::instances::temporal_media::Tree],
) -> Model {
    use crate::instances::temporal_media::Tree;

    let mut model = Model::new(name);
    model.add_sort(
        temporal_media_algebra::T_SORT,
        carrier.iter().map(Tree::to_modelvalue).collect(),
    );

    model.add_op(temporal_media_algebra::LEAF_A_OP, |_| {
        Ok(Tree::LeafA.to_modelvalue())
    });
    model.add_op(temporal_media_algebra::LEAF_B_OP, |_| {
        Ok(Tree::LeafB.to_modelvalue())
    });
    model.add_op(temporal_media_algebra::LEAF_C_OP, |_| {
        Ok(Tree::LeafC.to_modelvalue())
    });
    model.add_op(temporal_media_algebra::SEQ_OP, |args: &[ModelValue]| {
        let a = Tree::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let b = Tree::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        let t = Tree::Seq(Box::new(a), Box::new(b)).normalize();
        Ok(t.to_modelvalue())
    });
    model.add_op(temporal_media_algebra::PAR_OP, |args: &[ModelValue]| {
        let a = Tree::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let b = Tree::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        let t = Tree::Par(Box::new(a), Box::new(b)).normalize();
        Ok(t.to_modelvalue())
    });

    model
}

/// Run [`panproto_gat::check_model`] against the one-sorted temporal-media
/// algebra theory.
///
/// # Errors
///
/// As [`check_group_model`].
pub fn check_temporal_media_algebra_model(
    name: impl Into<String>,
    carrier: &[crate::instances::temporal_media::Tree],
) -> Result<Vec<EquationViolation>, GatError> {
    let theory = temporal_media_algebra::theory();
    let model = temporal_media_algebra_model(name, carrier);
    check_unbounded(&model, &theory)
}

/// Build a finite model of ensemble-role nesting.
///
/// The full [`crate::traits::Operad`] instance accepts one distinct inner
/// operation per slot. The equational theory uses uniform substitution,
/// represented by [`crate::instances::ensemble_operad::EnsembleOp::nest`], so
/// unit and associativity can be certified without encoding variable-length
/// operation arguments in a first-order signature.
#[must_use]
pub fn ensemble_operad_model(
    name: impl Into<String>,
    carrier: &[crate::instances::ensemble_operad::EnsembleOp],
) -> Model {
    use crate::instances::ensemble_operad::EnsembleOp;

    let mut model = Model::new(name);
    model.add_sort(
        ensemble_operad::OP_SORT,
        carrier.iter().map(EnsembleOp::to_modelvalue).collect(),
    );
    model.add_op(ensemble_operad::ID_OP, |_| {
        Ok(EnsembleOp::Slot.to_modelvalue())
    });
    model.add_op(ensemble_operad::NEST_OP, |arguments: &[ModelValue]| {
        let [outer, inner] = arguments else {
            return Err(GatError::ModelError(format!(
                "nest expects 2 arguments, got {}",
                arguments.len()
            )));
        };
        let outer = EnsembleOp::from_modelvalue(outer).map_err(GatError::ModelError)?;
        let inner = EnsembleOp::from_modelvalue(inner).map_err(GatError::ModelError)?;
        Ok(outer.nest(&inner).to_modelvalue())
    });
    model
}

/// Exhaustively certify ensemble-operad unit and associativity on a carrier.
///
/// # Errors
///
/// Returns any model-construction or equation-evaluation error.
pub fn check_ensemble_operad_model(
    name: impl Into<String>,
    carrier: &[crate::instances::ensemble_operad::EnsembleOp],
) -> Result<Vec<EquationViolation>, GatError> {
    check_unbounded(
        &ensemble_operad_model(name, carrier),
        &ensemble_operad::theory(),
    )
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::functor::theory`].
///
/// `base_carrier` populates the `A` sort; `wrapped_carrier` populates the
/// `FA` sort; `arrow_carrier` populates the `Arr` sort (a finite sample of
/// `A → A`). The supplied closures interpret `apply`, `compose_arr`, and the
/// functor's `map`. For axiom satisfaction the arrow carrier must be closed
/// under `compose_arr` (so that the result of every composition is itself a
/// carrier element); test-side helpers like
/// `crate::instances::option_monad::EndoArr::assert_closed` certify this.
///
/// # Errors
///
/// Returns [`GatError::ModelError`] when `arrow_carrier` has no identity arrow.
pub fn functor_model<A, FA, Arr, Ap, Cp, Mp>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[FA],
    arrow_carrier: &[Arr],
    apply: Ap,
    compose_arr: Cp,
    map: Mp,
) -> Result<Model, GatError>
where
    A: ValueRoundTrip + PartialEq + 'static,
    FA: ValueRoundTrip + 'static,
    Arr: ValueRoundTrip + Clone + 'static,
    Ap: Fn(&Arr, &A) -> A + Send + Sync + Copy + 'static,
    Cp: Fn(&Arr, &Arr) -> Arr + Send + Sync + Copy + 'static,
    Mp: Fn(&Arr, &FA) -> FA + Send + Sync + Copy + 'static,
{
    // Identity arrow is required; we pick the unique arrow x such that
    // apply(x, c) == c for every c in base_carrier. The model needs this
    // resolved as a value for the `id_arr` nullary op.
    let base = base_carrier.to_owned();
    let id_arrow = arrow_carrier
        .iter()
        .find(|cand| base.iter().all(|c| apply(cand, c) == *c))
        .ok_or_else(|| GatError::ModelError("no identity arrow in carrier".to_owned()))?
        .clone();

    let mut model = Model::new(name);
    model.add_sort(
        functor::A_SORT,
        base_carrier.iter().map(A::to_modelvalue).collect(),
    );
    model.add_sort(
        functor::FA_SORT,
        wrapped_carrier.iter().map(FA::to_modelvalue).collect(),
    );
    model.add_sort(
        functor::ARR_SORT,
        arrow_carrier.iter().map(Arr::to_modelvalue).collect(),
    );

    let id_val = id_arrow.to_modelvalue();
    model.add_op(functor::ID_ARR_OP, move |_| Ok(id_val.clone()));
    model.add_op(functor::APPLY_OP, move |args: &[ModelValue]| {
        let f = Arr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let x = A::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(apply(&f, &x).to_modelvalue())
    });
    model.add_op(functor::COMPOSE_ARR_OP, move |args: &[ModelValue]| {
        let g = Arr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let f = Arr::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(compose_arr(&g, &f).to_modelvalue())
    });
    model.add_op(functor::MAP_OP, move |args: &[ModelValue]| {
        let f = Arr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let fa = FA::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(map(&f, &fa).to_modelvalue())
    });

    Ok(model)
}

/// Run [`panproto_gat::check_model`] against the endofunctor theory.
///
/// # Errors
///
/// As [`check_group_model`].
#[allow(clippy::too_many_arguments)]
pub fn check_functor_model<A, FA, Arr, Ap, Cp, Mp>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[FA],
    arrow_carrier: &[Arr],
    apply: Ap,
    compose_arr: Cp,
    map: Mp,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: ValueRoundTrip + PartialEq + 'static,
    FA: ValueRoundTrip + 'static,
    Arr: ValueRoundTrip + Clone + 'static,
    Ap: Fn(&Arr, &A) -> A + Send + Sync + Copy + 'static,
    Cp: Fn(&Arr, &Arr) -> Arr + Send + Sync + Copy + 'static,
    Mp: Fn(&Arr, &FA) -> FA + Send + Sync + Copy + 'static,
{
    let theory = functor::theory();
    let model = functor_model(
        name,
        base_carrier,
        wrapped_carrier,
        arrow_carrier,
        apply,
        compose_arr,
        map,
    )?;
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::monad::theory`].
///
/// `base_carrier` populates `A`; `wrapped_carrier` populates `TA`;
/// `karr_carrier` populates `KArr`. The Kleisli arrow carrier must include
/// the Kleisli identity `λx. pure(x)` and must be closed under Kleisli
/// composition (`compose_k`); the bundled `option_monad::KArr` instance
/// asserts this in tests.
///
/// # Errors
///
/// Returns [`GatError::ModelError`] when `karr_carrier` has no Kleisli identity.
#[allow(clippy::too_many_arguments)]
pub fn monad_model<A, TA, KArr, Pure, ApplyK, Bind, ComposeK>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[TA],
    karr_carrier: &[KArr],
    pure: Pure,
    apply_k: ApplyK,
    bind: Bind,
    compose_k: ComposeK,
) -> Result<Model, GatError>
where
    A: ValueRoundTrip + 'static,
    TA: ValueRoundTrip + PartialEq + 'static,
    KArr: ValueRoundTrip + Clone + 'static,
    Pure: Fn(&A) -> TA + Send + Sync + Copy + 'static,
    ApplyK: Fn(&KArr, &A) -> TA + Send + Sync + Copy + 'static,
    Bind: Fn(&TA, &KArr) -> TA + Send + Sync + Copy + 'static,
    ComposeK: Fn(&KArr, &KArr) -> KArr + Send + Sync + Copy + 'static,
{
    // Identify the Kleisli identity arrow `pure_k`: the unique element k of
    // karr_carrier with apply_k(k, x) == pure(x) for every x in base_carrier.
    let pure_k = karr_carrier
        .iter()
        .find(|k| base_carrier.iter().all(|x| apply_k(k, x) == pure(x)))
        .ok_or_else(|| GatError::ModelError("no Kleisli identity in carrier".to_owned()))?
        .clone();

    let mut model = Model::new(name);
    model.add_sort(
        monad::A_SORT,
        base_carrier.iter().map(A::to_modelvalue).collect(),
    );
    model.add_sort(
        monad::TA_SORT,
        wrapped_carrier.iter().map(TA::to_modelvalue).collect(),
    );
    model.add_sort(
        monad::KARR_SORT,
        karr_carrier.iter().map(KArr::to_modelvalue).collect(),
    );

    model.add_op(monad::PURE_OP, move |args: &[ModelValue]| {
        let x = A::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(pure(&x).to_modelvalue())
    });
    let pure_k_val = pure_k.to_modelvalue();
    model.add_op(monad::PURE_K_OP, move |_| Ok(pure_k_val.clone()));
    model.add_op(monad::APPLY_K_OP, move |args: &[ModelValue]| {
        let k = KArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let x = A::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(apply_k(&k, &x).to_modelvalue())
    });
    model.add_op(monad::BIND_OP, move |args: &[ModelValue]| {
        let m = TA::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let k = KArr::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(bind(&m, &k).to_modelvalue())
    });
    model.add_op(monad::COMPOSE_K_OP, move |args: &[ModelValue]| {
        let g = KArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let f = KArr::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(compose_k(&g, &f).to_modelvalue())
    });

    Ok(model)
}

/// Run [`panproto_gat::check_model`] against the monad theory.
///
/// # Errors
///
/// As [`check_group_model`].
#[allow(clippy::too_many_arguments)]
pub fn check_monad_model<A, TA, KArr, Pure, ApplyK, Bind, ComposeK>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[TA],
    karr_carrier: &[KArr],
    pure: Pure,
    apply_k: ApplyK,
    bind: Bind,
    compose_k: ComposeK,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: ValueRoundTrip + 'static,
    TA: ValueRoundTrip + PartialEq + 'static,
    KArr: ValueRoundTrip + Clone + 'static,
    Pure: Fn(&A) -> TA + Send + Sync + Copy + 'static,
    ApplyK: Fn(&KArr, &A) -> TA + Send + Sync + Copy + 'static,
    Bind: Fn(&TA, &KArr) -> TA + Send + Sync + Copy + 'static,
    ComposeK: Fn(&KArr, &KArr) -> KArr + Send + Sync + Copy + 'static,
{
    let theory = monad::theory();
    let model = monad_model(
        name,
        base_carrier,
        wrapped_carrier,
        karr_carrier,
        pure,
        apply_k,
        bind,
        compose_k,
    )?;
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::comonad::theory`].
///
/// `base_carrier` populates `A`; `wrapped_carrier` populates `WA`;
/// `cokarr_carrier` populates `CoKArr`. The co-Kleisli arrow carrier must
/// contain the identity arrow `λwa. extract(wa)` and must be closed under
/// co-Kleisli composition. The wrapped carrier must be closed under
/// `extend(f, ·)` for every `f` in the co-Kleisli carrier; otherwise
/// `check_model` will report violations from `extend` returning out-of-carrier
/// values.
///
/// # Errors
///
/// Returns [`GatError::ModelError`] when `cokarr_carrier` has no co-Kleisli
/// identity.
#[allow(clippy::too_many_arguments)]
pub fn comonad_model<A, WA, CoKArr, Ex, ApplyCk, Extend, ComposeCk>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[WA],
    cokarr_carrier: &[CoKArr],
    extract: Ex,
    apply_ck: ApplyCk,
    extend: Extend,
    compose_ck: ComposeCk,
) -> Result<Model, GatError>
where
    A: ValueRoundTrip + PartialEq + 'static,
    WA: ValueRoundTrip + 'static,
    CoKArr: ValueRoundTrip + Clone + 'static,
    Ex: Fn(&WA) -> A + Send + Sync + Copy + 'static,
    ApplyCk: Fn(&CoKArr, &WA) -> A + Send + Sync + Copy + 'static,
    Extend: Fn(&CoKArr, &WA) -> WA + Send + Sync + Copy + 'static,
    ComposeCk: Fn(&CoKArr, &CoKArr) -> CoKArr + Send + Sync + Copy + 'static,
{
    // Identify the co-Kleisli identity: the unique arrow k such that
    // apply_ck(k, wa) == extract(wa) for every wa in wrapped_carrier.
    let extract_k = cokarr_carrier
        .iter()
        .find(|k| {
            wrapped_carrier
                .iter()
                .all(|wa| apply_ck(k, wa) == extract(wa))
        })
        .ok_or_else(|| GatError::ModelError("no co-Kleisli identity in carrier".to_owned()))?
        .clone();

    let mut model = Model::new(name);
    model.add_sort(
        comonad::A_SORT,
        base_carrier.iter().map(A::to_modelvalue).collect(),
    );
    model.add_sort(
        comonad::WA_SORT,
        wrapped_carrier.iter().map(WA::to_modelvalue).collect(),
    );
    model.add_sort(
        comonad::COKARR_SORT,
        cokarr_carrier.iter().map(CoKArr::to_modelvalue).collect(),
    );

    model.add_op(comonad::EXTRACT_OP, move |args: &[ModelValue]| {
        let wa = WA::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(extract(&wa).to_modelvalue())
    });
    let extract_k_val = extract_k.to_modelvalue();
    model.add_op(comonad::EXTRACT_K_OP, move |_| Ok(extract_k_val.clone()));
    model.add_op(comonad::APPLY_CK_OP, move |args: &[ModelValue]| {
        let f = CoKArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let wa = WA::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(apply_ck(&f, &wa).to_modelvalue())
    });
    model.add_op(comonad::EXTEND_OP, move |args: &[ModelValue]| {
        let f = CoKArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let wa = WA::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(extend(&f, &wa).to_modelvalue())
    });
    model.add_op(comonad::COMPOSE_CK_OP, move |args: &[ModelValue]| {
        let g = CoKArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let f = CoKArr::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(compose_ck(&g, &f).to_modelvalue())
    });

    Ok(model)
}

/// Run [`panproto_gat::check_model`] against the comonad theory.
///
/// # Errors
///
/// As [`check_group_model`].
#[allow(clippy::too_many_arguments)]
pub fn check_comonad_model<A, WA, CoKArr, Ex, ApplyCk, Extend, ComposeCk>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[WA],
    cokarr_carrier: &[CoKArr],
    extract: Ex,
    apply_ck: ApplyCk,
    extend: Extend,
    compose_ck: ComposeCk,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: ValueRoundTrip + PartialEq + 'static,
    WA: ValueRoundTrip + 'static,
    CoKArr: ValueRoundTrip + Clone + 'static,
    Ex: Fn(&WA) -> A + Send + Sync + Copy + 'static,
    ApplyCk: Fn(&CoKArr, &WA) -> A + Send + Sync + Copy + 'static,
    Extend: Fn(&CoKArr, &WA) -> WA + Send + Sync + Copy + 'static,
    ComposeCk: Fn(&CoKArr, &CoKArr) -> CoKArr + Send + Sync + Copy + 'static,
{
    let theory = comonad::theory();
    let model = comonad_model(
        name,
        base_carrier,
        wrapped_carrier,
        cokarr_carrier,
        extract,
        apply_ck,
        extend,
        compose_ck,
    )?;
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::applicative::theory`].
///
/// The carriers `arr_carrier` and `farr_carrier` must be closed under the
/// applicative's `pure_arr` (every `pure_arr(arr)` for `arr ∈ arr_carrier`
/// must lie in `farr_carrier`). The `id_arr` must be the identity
/// endomorphism of `A`. The `const_arr(c)` must produce the constant-`c`
/// arrow for every `c ∈ base_carrier`, and the result must lie in
/// `arr_carrier`.
///
/// # Errors
///
/// Returns [`GatError::ModelError`] when `arr_carrier` has no identity arrow.
#[allow(clippy::too_many_arguments)]
pub fn applicative_model<A, FA, Arr, FArr, P, PA, App, Ap, Ca>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[FA],
    arr_carrier: &[Arr],
    farr_carrier: &[FArr],
    pure: P,
    pure_arr: PA,
    apply: App,
    ap: Ap,
    const_arr: Ca,
) -> Result<Model, GatError>
where
    A: ValueRoundTrip + PartialEq + Clone + 'static,
    FA: ValueRoundTrip + 'static,
    Arr: ValueRoundTrip + Clone + 'static,
    FArr: ValueRoundTrip + 'static,
    P: Fn(&A) -> FA + Send + Sync + Copy + 'static,
    PA: Fn(&Arr) -> FArr + Send + Sync + Copy + 'static,
    App: Fn(&Arr, &A) -> A + Send + Sync + Copy + 'static,
    Ap: Fn(&FArr, &FA) -> FA + Send + Sync + Copy + 'static,
    Ca: Fn(&A) -> Arr + Send + Sync + Copy + 'static,
{
    // Identity arrow: pick the unique element of arr_carrier with
    // apply(arr, x) == x for every x.
    let id_arrow = arr_carrier
        .iter()
        .find(|arr| base_carrier.iter().all(|x| apply(arr, x) == *x))
        .ok_or_else(|| GatError::ModelError("no identity arrow in carrier".to_owned()))?
        .clone();

    let mut model = Model::new(name);
    model.add_sort(
        applicative::A_SORT,
        base_carrier.iter().map(A::to_modelvalue).collect(),
    );
    model.add_sort(
        applicative::FA_SORT,
        wrapped_carrier.iter().map(FA::to_modelvalue).collect(),
    );
    model.add_sort(
        applicative::ARR_SORT,
        arr_carrier.iter().map(Arr::to_modelvalue).collect(),
    );
    model.add_sort(
        applicative::FARR_SORT,
        farr_carrier.iter().map(FArr::to_modelvalue).collect(),
    );

    model.add_op(applicative::PURE_OP, move |args: &[ModelValue]| {
        let x = A::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(pure(&x).to_modelvalue())
    });
    model.add_op(applicative::PURE_ARR_OP, move |args: &[ModelValue]| {
        let f = Arr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(pure_arr(&f).to_modelvalue())
    });
    model.add_op(applicative::APPLY_OP, move |args: &[ModelValue]| {
        let f = Arr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let x = A::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(apply(&f, &x).to_modelvalue())
    });
    model.add_op(applicative::AP_OP, move |args: &[ModelValue]| {
        let ff = FArr::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        let fa = FA::from_modelvalue(&args[1]).map_err(GatError::ModelError)?;
        Ok(ap(&ff, &fa).to_modelvalue())
    });
    let id_val = id_arrow.to_modelvalue();
    model.add_op(applicative::ID_ARR_OP, move |_| Ok(id_val.clone()));
    model.add_op(applicative::CONST_ARR_OP, move |args: &[ModelValue]| {
        let c = A::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(const_arr(&c).to_modelvalue())
    });

    Ok(model)
}

/// Run [`panproto_gat::check_model`] against the applicative theory.
///
/// # Errors
///
/// As [`check_group_model`].
#[allow(clippy::too_many_arguments)]
pub fn check_applicative_model<A, FA, Arr, FArr, P, PA, App, Ap, Ca>(
    name: impl Into<String>,
    base_carrier: &[A],
    wrapped_carrier: &[FA],
    arr_carrier: &[Arr],
    farr_carrier: &[FArr],
    pure: P,
    pure_arr: PA,
    apply: App,
    ap: Ap,
    const_arr: Ca,
) -> Result<Vec<EquationViolation>, GatError>
where
    A: ValueRoundTrip + PartialEq + Clone + 'static,
    FA: ValueRoundTrip + 'static,
    Arr: ValueRoundTrip + Clone + 'static,
    FArr: ValueRoundTrip + 'static,
    P: Fn(&A) -> FA + Send + Sync + Copy + 'static,
    PA: Fn(&Arr) -> FArr + Send + Sync + Copy + 'static,
    App: Fn(&Arr, &A) -> A + Send + Sync + Copy + 'static,
    Ap: Fn(&FArr, &FA) -> FA + Send + Sync + Copy + 'static,
    Ca: Fn(&A) -> Arr + Send + Sync + Copy + 'static,
{
    let theory = applicative::theory();
    let model = applicative_model(
        name,
        base_carrier,
        wrapped_carrier,
        arr_carrier,
        farr_carrier,
        pure,
        pure_arr,
        apply,
        ap,
        const_arr,
    )?;
    check_unbounded(&model, &theory)
}

/// Build a [`panproto_gat::Model`] of [`crate::theories::coalgebra::theory`].
pub fn coalgebra_model<X, FX, C, H, T, S>(
    name: impl Into<String>,
    x_carrier: &[X],
    fx_carrier: &[FX],
    c: C,
    head: H,
    tail: T,
    step: S,
) -> Model
where
    X: ValueRoundTrip + 'static,
    FX: ValueRoundTrip + 'static,
    C: Fn(&X) -> FX + Send + Sync + Copy + 'static,
    H: Fn(&FX) -> X + Send + Sync + Copy + 'static,
    T: Fn(&FX) -> X + Send + Sync + Copy + 'static,
    S: Fn(&X) -> X + Send + Sync + Copy + 'static,
{
    let mut model = Model::new(name);
    model.add_sort(
        coalgebra::X_SORT,
        x_carrier.iter().map(X::to_modelvalue).collect(),
    );
    model.add_sort(
        coalgebra::FX_SORT,
        fx_carrier.iter().map(FX::to_modelvalue).collect(),
    );

    model.add_op(coalgebra::C_OP, move |args: &[ModelValue]| {
        let x = X::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(c(&x).to_modelvalue())
    });
    model.add_op(coalgebra::HEAD_OP, move |args: &[ModelValue]| {
        let fx = FX::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(head(&fx).to_modelvalue())
    });
    model.add_op(coalgebra::TAIL_OP, move |args: &[ModelValue]| {
        let fx = FX::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(tail(&fx).to_modelvalue())
    });
    model.add_op(coalgebra::STEP_OP, move |args: &[ModelValue]| {
        let x = X::from_modelvalue(&args[0]).map_err(GatError::ModelError)?;
        Ok(step(&x).to_modelvalue())
    });

    model
}

/// Run [`panproto_gat::check_model`] against the coalgebra theory.
///
/// # Errors
///
/// As [`check_group_model`].
#[allow(clippy::too_many_arguments)]
pub fn check_coalgebra_model<X, FX, C, H, T, S>(
    name: impl Into<String>,
    x_carrier: &[X],
    fx_carrier: &[FX],
    c: C,
    head: H,
    tail: T,
    step: S,
) -> Result<Vec<EquationViolation>, GatError>
where
    X: ValueRoundTrip + 'static,
    FX: ValueRoundTrip + 'static,
    C: Fn(&X) -> FX + Send + Sync + Copy + 'static,
    H: Fn(&FX) -> X + Send + Sync + Copy + 'static,
    T: Fn(&FX) -> X + Send + Sync + Copy + 'static,
    S: Fn(&X) -> X + Send + Sync + Copy + 'static,
{
    let theory = coalgebra::theory();
    let model = coalgebra_model(name, x_carrier, fx_carrier, c, head, tail, step);
    check_unbounded(&model, &theory)
}

/// Helper to keep the `Arc<str>` import alive when `cargo doc` runs without
/// the `laws` feature gating any other consumer.
#[doc(hidden)]
pub fn _arc_str(s: &str) -> Arc<str> {
    Arc::from(s)
}

// ────────────────────────────────────────────────────────────────────
// Structural-schema monoid harness
// ────────────────────────────────────────────────────────────────────
//
// The structural schemas introduced for foreign-DSL subsumption
// (TimelineMeter, EventDecoration, DynamicTimeline, SectionMetadata,
// SampleBankResolver) all share a clean-monoid algebra. This generic
// helper lifts any Rust monoid `M` into a `panproto_gat::Model`
// over a single-sort theory naming `empty_op` and `binop_name`, then
// runs `check_unbounded` against the supplied theory. A finite-carrier
// sweep gives a complete proof of the monoid laws on that sample.
//
// A model that passes this check is a witness that the Rust carrier
// satisfies the same equations the theory declares: the bridge
// between `theories/<name>.rs` (axioms) and `<name>.rs` (carrier).

/// Build a single-sort monoid Model from a Rust carrier.
///
/// Encodes the carrier as `ModelValue::Int(idx)` where `idx` is the
/// position in `carrier`. `empty_op` resolves to `index_of(empty)`
/// and `binop_name` resolves to `index_of(a.combine(b))`. Closures
/// that return values outside `carrier` produce a `ModelError` at
/// check time.
#[allow(clippy::needless_pass_by_value)]
pub fn monoid_model<M, F>(
    name: impl Into<String>,
    sort_name: &str,
    empty_op: &str,
    binop_name: &str,
    carrier: &[M],
    empty_value: M,
    combine: F,
) -> Model
where
    M: Clone + PartialEq + Send + Sync + 'static,
    F: Fn(&M, &M) -> M + Send + Sync + 'static,
{
    let carrier_owned: Vec<M> = carrier.to_vec();
    let carrier_for_op: Vec<M> = carrier_owned.clone();
    let carrier_for_empty: Vec<M> = carrier_owned.clone();
    let empty_for_op = empty_value.clone();
    let combine = std::sync::Arc::new(combine);

    let mut model = Model::new(name);
    model.add_sort(
        sort_name,
        (0..carrier_owned.len() as i64)
            .map(ModelValue::Int)
            .collect(),
    );

    let empty_idx = carrier_for_empty
        .iter()
        .position(|x| x == &empty_for_op)
        .map_or(0, |i| i as i64);
    model.add_op(empty_op, move |_args: &[ModelValue]| {
        Ok(ModelValue::Int(empty_idx))
    });

    let combine_for_op = std::sync::Arc::clone(&combine);
    let binop_name_owned = binop_name.to_owned();
    let binop_name_for_err = binop_name_owned.clone();
    model.add_op(binop_name_owned, move |args: &[ModelValue]| {
        if args.len() != 2 {
            return Err(GatError::ModelError(format!(
                "{binop_name_for_err} expects 2 args, got {}",
                args.len()
            )));
        }
        let a_idx = match &args[0] {
            ModelValue::Int(i) => *i,
            _ => return Err(GatError::ModelError("expected Int index".into())),
        };
        let b_idx = match &args[1] {
            ModelValue::Int(i) => *i,
            _ => return Err(GatError::ModelError("expected Int index".into())),
        };
        let a = carrier_for_op
            .get(a_idx as usize)
            .ok_or_else(|| GatError::ModelError(format!("carrier index {a_idx} out of range")))?
            .clone();
        let b = carrier_for_op
            .get(b_idx as usize)
            .ok_or_else(|| GatError::ModelError(format!("carrier index {b_idx} out of range")))?
            .clone();
        let result = combine_for_op(&a, &b);
        let r_idx = carrier_for_op
            .iter()
            .position(|x| x == &result)
            .ok_or_else(|| {
                GatError::ModelError(
                    "monoid carrier not closed under combine: result missing from sample".into(),
                )
            })?;
        Ok(ModelValue::Int(r_idx as i64))
    });

    let _ = binop_name; // kept for clippy when string capture inlines.
    model
}

/// Run [`panproto_gat::check_model`] on a monoid-shape theory with a Rust carrier.
///
/// # Errors
///
/// As [`check_group_model`]: any model-evaluation error surfaces; a
/// successful return with an empty `Vec` means every monoid axiom
/// (left identity, right identity, associativity, plus commutativity
/// if the theory declares it) holds on the supplied carrier.
#[allow(clippy::too_many_arguments)]
pub fn check_monoid_model<M, F>(
    name: impl Into<String>,
    theory: &panproto_gat::Theory,
    sort_name: &str,
    empty_op: &str,
    binop_name: &str,
    carrier: &[M],
    empty_value: M,
    combine: F,
) -> Result<Vec<EquationViolation>, GatError>
where
    M: Clone + PartialEq + Send + Sync + 'static,
    F: Fn(&M, &M) -> M + Send + Sync + 'static,
{
    let model = monoid_model(
        name,
        sort_name,
        empty_op,
        binop_name,
        carrier,
        empty_value,
        combine,
    );
    check_unbounded(&model, theory)
}

#[cfg(test)]
mod structural_law_harness_tests {
    use super::*;
    use crate::theories::{sample_bank, section_metadata};
    use neume_core::{Articulation, EventDecoration, SampleBankResolver, SectionMetadata};

    #[test]
    fn section_metadata_satisfies_monoid_axioms_on_finite_carrier() {
        // Carrier: empty, {title=A}, {title=B}, {composer=C}, {title=A composer=C}.
        let empty = SectionMetadata::empty();
        let title_a = SectionMetadata::empty().with_title("A");
        let title_b = SectionMetadata::empty().with_title("B");
        let composer_c = SectionMetadata::empty().with_composer("C");
        let first_complete = SectionMetadata::empty().with_title("A").with_composer("C");

        // Carrier closure under merge: include every binary merge result.
        // Right-biased on title, preserves composer.
        let second_complete = SectionMetadata::empty().with_title("B").with_composer("C");
        let carrier = vec![
            empty.clone(),
            title_a,
            title_b,
            composer_c,
            first_complete,
            second_complete,
        ];

        let violations = check_monoid_model(
            "SectionMetadata-finite",
            &section_metadata::theory(),
            section_metadata::METADATA,
            section_metadata::EMPTY_OP,
            section_metadata::MERGE_OP,
            &carrier,
            empty,
            |a, b| a.clone().merge(b.clone()),
        )
        .unwrap();

        assert!(
            violations.is_empty(),
            "SectionMetadata monoid axioms violated: {violations:#?}"
        );
    }

    /// `SampleBankResolver` over a fixed two-key set is a finite
    /// algebra closed under right-biased merge, so the monoid axioms
    /// admit a complete panproto-gat `check_model` proof. The carrier
    /// is `{None, Some(p)}^{(b1,n1),(b2,n2)}` (every assignment of
    /// optional pitch to each of two fixed keys). For two keys with
    /// two pitch alternatives each plus the absent state, the carrier
    /// has 3² = 9 elements, all closed under right-biased merge.
    #[test]
    fn sample_bank_resolver_satisfies_monoid_axioms_on_finite_carrier() {
        // Two fixed keys, two candidate pitches per key.
        let mk = |bd: Option<u8>, sn: Option<u8>| -> SampleBankResolver {
            let mut r = SampleBankResolver::empty();
            if let Some(p) = bd {
                r.insert("dirt-samples", "bd", p);
            }
            if let Some(p) = sn {
                r.insert("dirt-samples", "sn", p);
            }
            r
        };
        let bd_pitches: [Option<u8>; 2] = [None, Some(36)];
        let sn_pitches: [Option<u8>; 2] = [None, Some(38)];
        let mut carrier: Vec<SampleBankResolver> = Vec::with_capacity(4);
        for b in bd_pitches {
            for s in sn_pitches {
                carrier.push(mk(b, s));
            }
        }
        // Note: we restrict to a *bounded* alternative set per key so
        // the carrier is closed under right-biased merge. If both
        // operands set bd to Some(36), the merge result is Some(36):          // still in carrier. If one sets bd=Some(36) and the other
        // still in carrier. If one sets bd=Some(36) and the other
        // bd=None, the right-biased winner is whichever is on the
        // right; both Some(36) and None are in carrier. There is no
        // bd=Some(42) anywhere, so merge cannot escape.
        let empty = mk(None, None);

        let violations = check_monoid_model(
            "SampleBankResolver-finite",
            &sample_bank::theory(),
            sample_bank::RESOLVER,
            sample_bank::EMPTY_OP,
            sample_bank::MERGE_OP,
            &carrier,
            empty,
            |a, b| {
                // Right-biased merge: take everything from b, fill gaps from a.
                let mut out = a.clone();
                // SampleBankResolver doesn't expose its internal map for
                // iteration; reconstruct by trying each key on the right.
                for key in [("dirt-samples", "bd"), ("dirt-samples", "sn")] {
                    let r_ref = neume_core::SampleBankRef::new(key.0, key.1);
                    if let Some(p) = neume_core::Resolve::resolve(b, &r_ref) {
                        out.insert(key.0, key.1, p);
                    }
                }
                out
            },
        )
        .unwrap();
        assert!(
            violations.is_empty(),
            "SampleBankResolver monoid axioms violated: {violations:#?}"
        );
    }

    /// The free monoid `Articulation*` is not finite-carrier-closed: a
    /// carrier of length-≤N decorations produces length-2N outputs
    /// under `append`, which escape the carrier for any finite N.
    /// `check_model` requires carrier closure (it samples assignments
    /// from the carrier and demands every `op` result lie within it),
    /// so a panproto-gat-level proof of the monoid laws over the free
    /// algebra is *categorically inadmissible*: the algebra is
    /// genuinely infinite. The corresponding finite-quotient algebra
    /// (idempotent / length-truncated) would satisfy `check_model` but
    /// would not be the algebra `EventDecoration` actually carries.
    ///
    /// The monoid laws on `EventDecoration` are therefore witnessed
    /// directly by the property tests in [`neume_core::articulation`]:
    /// `empty_is_monoid_identity`, `append_concatenates_articulations`,
    /// `append_is_associative`. These verify the laws on the free
    /// carrier without the carrier-closure restriction, which is the
    /// mathematically correct setting for the free monoid.
    #[test]
    fn event_decoration_monoid_laws_witnessed_in_carrier_crate() {
        // Sentinel: this test documents the categorical limitation.
        // The actual law harness lives in `neume_core::articulation`.
        let a = EventDecoration::from_articulations([Articulation::Accent]);
        let id = EventDecoration::empty();
        assert_eq!(id.clone().append(a.clone()), a, "left identity");
        assert_eq!(a.clone().append(id), a, "right identity");
    }
}

#[cfg(test)]
mod group_law_proptests {
    use super::check_group_model;
    use crate::instances::zn::Zn;
    use proptest::prelude::*;

    proptest! {
        /// The group-axiom `check_model` bridge certifies every finite
        /// sub-carrier of `Z/12Z`. `check_model` enumerates variable
        /// assignments from the supplied carrier and evaluates the group
        /// equations (identity, associativity, inverse) on each; because
        /// `Zn` is a genuine group, no assignment can violate an axiom,
        /// so a randomly drawn non-empty sub-carrier always yields an
        /// empty violation list. This is the property the crate docs
        /// describe: `check_model` run on property-test-generated
        /// sub-carriers.
        #[test]
        fn zn12_subcarriers_satisfy_group_axioms(
            idxs in prop::collection::vec(0_u32..12, 1..13),
        ) {
            type Z12 = Zn<12>;
            let mut carrier: Vec<Z12> = Vec::new();
            for i in idxs {
                let z = Z12::new(i);
                if !carrier.contains(&z) {
                    carrier.push(z);
                }
            }
            let result = check_group_model("Z12-random-subcarrier", &carrier);
            prop_assert!(
                result.is_ok(),
                "check_model evaluation failed: {result:?}"
            );
            let violations = result.unwrap_or_default();
            prop_assert!(
                violations.is_empty(),
                "group axioms violated on {carrier:?}: {violations:#?}"
            );
        }
    }
}
