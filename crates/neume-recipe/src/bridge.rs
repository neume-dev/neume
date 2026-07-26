//! State-based optics between finite recipe carriers.
//!
//! A [`RecipeBridge`] presents one source carrier through a target view. Each
//! captured [`RecipeState`] stores the source value and the explicit inverse
//! fiber branch needed to reconstruct it. [`RecipeBridge::put`] changes the
//! view while preserving that complement. It never guesses a missing branch.
//!
//! Construction checks GetPut, PutGet, and PutPut over the declared finite
//! carriers. A bridge with unequal inverse fibers may be partial: edits that
//! cannot preserve the captured complement return an error and are counted in
//! [`BridgeLawEvidence::undefined_puts`]. Every edit in the declared domain is
//! still checked exhaustively.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use panproto_gat::ModelValue;

use crate::dyn_traits::{DynGis, GisAdapter};
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::zn::Zn;

/// A source-to-view or view-to-source translation.
pub type RecipeGet = Arc<dyn Fn(&ModelValue) -> Result<ModelValue, String> + Send + Sync + 'static>;

/// A state-aware view update.
pub type RecipePut =
    Arc<dyn Fn(&ModelValue, &ModelValue) -> Result<ModelValue, String> + Send + Sync + 'static>;

/// Extract the hidden state that a view edit must preserve.
pub type RecipeComplement =
    Arc<dyn Fn(&ModelValue) -> Result<ModelValue, String> + Send + Sync + 'static>;

/// One captured source value and its explicit state complement.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeState {
    value: ModelValue,
    complement: ModelValue,
}

impl RecipeState {
    /// Return the source-carrier value.
    #[must_use]
    pub const fn value(&self) -> &ModelValue {
        &self.value
    }

    /// Return the hidden state preserved by `put`.
    #[must_use]
    pub const fn complement(&self) -> &ModelValue {
        &self.complement
    }
}

/// Exhaustive evidence over one bridge's declared finite carriers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BridgeLawEvidence {
    /// Number of captured source states.
    pub source_states: usize,
    /// Number of declared view values.
    pub view_values: usize,
    /// GetPut cases checked.
    pub get_put_cases: usize,
    /// PutGet cases checked.
    pub put_get_cases: usize,
    /// PutPut cases checked.
    pub put_put_cases: usize,
    /// Source and view pairs outside the partial `put` domain.
    pub undefined_puts: usize,
}

impl BridgeLawEvidence {
    /// Return whether `put` is defined for every source and view pair.
    #[must_use]
    pub const fn is_total(&self) -> bool {
        self.undefined_puts == 0
    }
}

/// Invalid bridge construction, evaluation, or composition.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum BridgeError {
    /// A declared carrier has no values.
    #[error("bridge `{bridge}` has an empty {carrier} carrier")]
    EmptyCarrier {
        /// Bridge name.
        bridge: String,
        /// Carrier role.
        carrier: &'static str,
    },
    /// A declared carrier repeats a value.
    #[error("bridge `{bridge}` has duplicate values in its {carrier} carrier")]
    DuplicateCarrier {
        /// Bridge name.
        bridge: String,
        /// Carrier role.
        carrier: &'static str,
    },
    /// A declared view is not in the target carrier.
    #[error("bridge `{bridge}` view {view:?} is outside target `{target}`")]
    ViewOutsideTarget {
        /// Bridge name.
        bridge: String,
        /// Invalid view.
        view: ModelValue,
        /// Target recipe name.
        target: String,
    },
    /// A source value is not in the declared carrier.
    #[error("bridge `{bridge}` source {value:?} is outside `{source_recipe}`")]
    SourceOutsideCarrier {
        /// Bridge name.
        bridge: String,
        /// Invalid source.
        value: ModelValue,
        /// Source recipe name.
        source_recipe: String,
    },
    /// A view value is not in the declared view carrier.
    #[error("bridge `{bridge}` view {value:?} is outside `{target}`")]
    ViewOutsideCarrier {
        /// Bridge name.
        bridge: String,
        /// Invalid view.
        value: ModelValue,
        /// Target recipe name.
        target: String,
    },
    /// A captured state carries a stale or forged complement.
    #[error("bridge `{bridge}` state complement does not match source {source_value:?}")]
    InvalidStateComplement {
        /// Bridge name.
        bridge: String,
        /// State source value.
        source_value: ModelValue,
    },
    /// A bridge closure failed.
    #[error("bridge `{bridge}` {operation} failed: {detail}")]
    Evaluation {
        /// Bridge name.
        bridge: String,
        /// Operation name.
        operation: &'static str,
        /// Underlying diagnostic.
        detail: String,
    },
    /// An update changed information that must remain hidden.
    #[error("bridge `{bridge}` put changed complement from {before:?} to {after:?}")]
    ComplementChanged {
        /// Bridge name.
        bridge: String,
        /// Original complement.
        before: ModelValue,
        /// Updated complement.
        after: ModelValue,
    },
    /// A bounded lens law failed.
    #[error("bridge `{bridge}` violates {law}: {detail}")]
    LawViolation {
        /// Bridge name.
        bridge: String,
        /// Law name.
        law: &'static str,
        /// Counterexample.
        detail: String,
    },
    /// Two bridges do not share the same intermediate carrier.
    #[error("cannot compose `{left}` into `{right}`: `{left_target}` and `{right_source}` differ")]
    IncompatibleComposition {
        /// Left bridge.
        left: String,
        /// Right bridge.
        right: String,
        /// Left target name.
        left_target: String,
        /// Right source name.
        right_source: String,
    },
    /// A registry already contains the same source and target key.
    #[error("bridge registry already contains `{source_recipe}` to `{target_recipe}`")]
    DuplicateRegistration {
        /// Source recipe.
        source_recipe: String,
        /// Target recipe.
        target_recipe: String,
    },
    /// A requested registry edge is absent.
    #[error("bridge registry has no `{source_recipe}` to `{target_recipe}` edge")]
    MissingRegistration {
        /// Source recipe.
        source_recipe: String,
        /// Target recipe.
        target_recipe: String,
    },
}

/// A checked state-based recipe lens.
#[derive(Clone)]
pub struct RecipeBridge {
    name: String,
    src: Arc<dyn DynGis>,
    tgt: Arc<dyn DynGis>,
    view_carrier: Vec<ModelValue>,
    get: RecipeGet,
    put: RecipePut,
    complement: RecipeComplement,
    evidence: BridgeLawEvidence,
}

impl fmt::Debug for RecipeBridge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RecipeBridge")
            .field("name", &self.name)
            .field("source", &self.src.name())
            .field("target", &self.tgt.name())
            .field("source_cardinality", &self.src.carrier().len())
            .field("view_cardinality", &self.view_carrier.len())
            .field("complement_cardinality", &self.complement_cardinality())
            .field("total", &self.evidence.is_total())
            .finish_non_exhaustive()
    }
}

impl RecipeBridge {
    /// Construct and exhaustively check a state-based bridge.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid carriers, closure failures, or a law
    /// counterexample.
    pub fn new(
        name: impl Into<String>,
        src: Arc<dyn DynGis>,
        tgt: Arc<dyn DynGis>,
        view_carrier: Vec<ModelValue>,
        get: RecipeGet,
        put: RecipePut,
        complement: RecipeComplement,
    ) -> Result<Self, BridgeError> {
        let name = name.into();
        validate_carrier(&name, "source", &src.carrier())?;
        validate_carrier(&name, "view", &view_carrier)?;
        let target_carrier = tgt.carrier();
        for view in &view_carrier {
            if !target_carrier.contains(view) {
                return Err(BridgeError::ViewOutsideTarget {
                    bridge: name,
                    view: view.clone(),
                    target: tgt.name().to_owned(),
                });
            }
        }

        let mut bridge = Self {
            name,
            src,
            tgt,
            view_carrier,
            get,
            put,
            complement,
            evidence: BridgeLawEvidence::default(),
        };
        bridge.evidence = bridge.check_laws()?;
        Ok(bridge)
    }

    /// Convert mutual translations into a complement-preserving state lens.
    ///
    /// The backward map selects branch zero in each inverse fiber. Remaining
    /// source values are assigned stable branch indices in source-carrier
    /// order. A put preserves that index. If the new view lacks the captured
    /// branch, the edit is explicitly undefined.
    ///
    /// # Errors
    ///
    /// Returns an error when the translations leave the declared carriers or
    /// the resulting finite lens violates a law.
    pub fn from_translations(
        name: impl Into<String>,
        src: Arc<dyn DynGis>,
        tgt: Arc<dyn DynGis>,
        forward: RecipeGet,
        backward: RecipeGet,
    ) -> Result<Self, BridgeError> {
        let name = name.into();
        let source_carrier = src.carrier();
        let mut view_carrier = Vec::new();
        for source in &source_carrier {
            let view = forward(source).map_err(|detail| BridgeError::Evaluation {
                bridge: name.clone(),
                operation: "forward",
                detail,
            })?;
            if !view_carrier.contains(&view) {
                view_carrier.push(view);
            }
        }

        let complement_source = source_carrier.clone();
        let complement_forward = Arc::clone(&forward);
        let complement_backward = Arc::clone(&backward);
        let complement: RecipeComplement = Arc::new(move |source| {
            let view = complement_forward(source)?;
            let fiber = ordered_fiber(
                &complement_source,
                &view,
                &complement_forward,
                &complement_backward,
            )?;
            fiber
                .iter()
                .position(|candidate| candidate == source)
                .map(|index| ModelValue::Int(index as i64))
                .ok_or_else(|| format!("source {source:?} is absent from its inverse fiber"))
        });

        let put_source = source_carrier;
        let put_forward = Arc::clone(&forward);
        let put_backward = backward;
        let put_complement = Arc::clone(&complement);
        let put: RecipePut = Arc::new(move |source, view| {
            let branch = as_non_negative_index(&put_complement(source)?)?;
            let fiber = ordered_fiber(&put_source, view, &put_forward, &put_backward)?;
            fiber.get(branch).cloned().ok_or_else(|| {
                format!(
                    "view {view:?} has {} inverse branches, cannot preserve branch {branch}",
                    fiber.len()
                )
            })
        });

        Self::new(name, src, tgt, view_carrier, forward, put, complement)
    }

    /// Construct the identity bridge for one finite recipe domain.
    ///
    /// # Errors
    ///
    /// Returns an error if the domain carrier is invalid.
    pub fn identity(domain: Arc<dyn DynGis>) -> Result<Self, BridgeError> {
        let name = format!("identity_{}", domain.name());
        let carrier = domain.carrier();
        Self::new(
            name,
            Arc::clone(&domain),
            domain,
            carrier,
            Arc::new(|value| Ok(value.clone())),
            Arc::new(|_, view| Ok(view.clone())),
            Arc::new(|_| Ok(ModelValue::Null)),
        )
    }

    /// Compose this bridge with a bridge whose source is this bridge's target.
    ///
    /// Complements compose as an ordered pair. The resulting put first updates
    /// the right bridge's state, then updates the left bridge's state.
    ///
    /// # Errors
    ///
    /// Returns an error for mismatched intermediate carriers or a composed
    /// law counterexample.
    pub fn compose(&self, name: impl Into<String>, next: &Self) -> Result<Self, BridgeError> {
        let name = name.into();
        let next_source_carrier = next.src.carrier();
        if self.tgt.name() != next.src.name()
            || self
                .view_carrier
                .iter()
                .any(|value| !next_source_carrier.contains(value))
        {
            return Err(BridgeError::IncompatibleComposition {
                left: self.name.clone(),
                right: next.name.clone(),
                left_target: self.tgt.name().to_owned(),
                right_source: next.src.name().to_owned(),
            });
        }

        let left = Arc::new(self.clone());
        let right = Arc::new(next.clone());

        let get_left = Arc::clone(&left);
        let get_right = Arc::clone(&right);
        let get: RecipeGet = Arc::new(move |source| {
            let left_state = get_left
                .capture(source)
                .map_err(|error| error.to_string())?;
            let middle = get_left
                .get(&left_state)
                .map_err(|error| error.to_string())?;
            let right_state = get_right
                .capture(&middle)
                .map_err(|error| error.to_string())?;
            get_right
                .get(&right_state)
                .map_err(|error| error.to_string())
        });
        let mut composed_view_carrier = Vec::new();
        for source in self.src.carrier() {
            let view = get(&source).map_err(|detail| BridgeError::Evaluation {
                bridge: name.clone(),
                operation: "composed get",
                detail,
            })?;
            if !composed_view_carrier.contains(&view) {
                composed_view_carrier.push(view);
            }
        }

        let complement_left = Arc::clone(&left);
        let complement_right = Arc::clone(&right);
        let complement: RecipeComplement = Arc::new(move |source| {
            let left_state = complement_left
                .capture(source)
                .map_err(|error| error.to_string())?;
            let middle = complement_left
                .get(&left_state)
                .map_err(|error| error.to_string())?;
            let right_state = complement_right
                .capture(&middle)
                .map_err(|error| error.to_string())?;
            Ok(compose_complements(
                left_state.complement,
                right_state.complement,
            ))
        });

        let put_left = Arc::clone(&left);
        let put_right = Arc::clone(&right);
        let put: RecipePut = Arc::new(move |source, view| {
            let left_state = put_left
                .capture(source)
                .map_err(|error| error.to_string())?;
            let middle = put_left
                .get(&left_state)
                .map_err(|error| error.to_string())?;
            let right_state = put_right
                .capture(&middle)
                .map_err(|error| error.to_string())?;
            let updated_middle = put_right
                .put(&right_state, view)
                .map_err(|error| error.to_string())?;
            put_left
                .put(&left_state, updated_middle.value())
                .map(|state| state.value)
                .map_err(|error| error.to_string())
        });

        Self::new(
            name,
            Arc::clone(&self.src),
            Arc::clone(&next.tgt),
            composed_view_carrier,
            get,
            put,
            complement,
        )
    }

    /// Return the bridge name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Return the source recipe domain.
    #[must_use]
    pub fn source(&self) -> &dyn DynGis {
        self.src.as_ref()
    }

    /// Return the target recipe domain.
    #[must_use]
    pub fn target(&self) -> &dyn DynGis {
        self.tgt.as_ref()
    }

    /// Return the finite target values accepted by `put`.
    #[must_use]
    pub fn view_carrier(&self) -> &[ModelValue] {
        &self.view_carrier
    }

    /// Return the checked finite law evidence.
    #[must_use]
    pub const fn evidence(&self) -> &BridgeLawEvidence {
        &self.evidence
    }

    /// Return whether `put` accepts every source and declared view pair.
    #[must_use]
    pub const fn is_total(&self) -> bool {
        self.evidence.is_total()
    }

    /// Count distinct complements present in the finite source carrier.
    #[must_use]
    pub fn complement_cardinality(&self) -> usize {
        let mut complements = Vec::<ModelValue>::new();
        for source in self.src.carrier() {
            if let Ok(complement) = (self.complement)(&source) {
                if !complements.contains(&complement) {
                    complements.push(complement);
                }
            }
        }
        complements.len()
    }

    /// Capture a checked state from a source-carrier value.
    ///
    /// # Errors
    ///
    /// Returns an error when the value is outside the source carrier or
    /// complement extraction fails.
    pub fn capture(&self, value: &ModelValue) -> Result<RecipeState, BridgeError> {
        if !self.src.carrier().contains(value) {
            return Err(BridgeError::SourceOutsideCarrier {
                bridge: self.name.clone(),
                value: value.clone(),
                source_recipe: self.src.name().to_owned(),
            });
        }
        let complement = (self.complement)(value).map_err(|detail| BridgeError::Evaluation {
            bridge: self.name.clone(),
            operation: "complement",
            detail,
        })?;
        Ok(RecipeState {
            value: value.clone(),
            complement,
        })
    }

    /// Read the target view of a captured source state.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid state, closure failure, or an output
    /// outside the declared view carrier.
    pub fn get(&self, state: &RecipeState) -> Result<ModelValue, BridgeError> {
        self.validate_state(state)?;
        self.get_value(&state.value)
    }

    /// Update a view while preserving the captured state complement.
    ///
    /// # Errors
    ///
    /// Returns an error when the view is outside the declared carrier, the
    /// update is undefined, or the closure changes the complement.
    pub fn put(&self, state: &RecipeState, view: &ModelValue) -> Result<RecipeState, BridgeError> {
        self.validate_state(state)?;
        if !self.view_carrier.contains(view) {
            return Err(BridgeError::ViewOutsideCarrier {
                bridge: self.name.clone(),
                value: view.clone(),
                target: self.tgt.name().to_owned(),
            });
        }
        let value = (self.put)(&state.value, view).map_err(|detail| BridgeError::Evaluation {
            bridge: self.name.clone(),
            operation: "put",
            detail,
        })?;
        let updated = self.capture(&value)?;
        if updated.complement != state.complement {
            return Err(BridgeError::ComplementChanged {
                bridge: self.name.clone(),
                before: state.complement.clone(),
                after: updated.complement,
            });
        }
        let actual = self.get(&updated)?;
        if actual != *view {
            return Err(BridgeError::LawViolation {
                bridge: self.name.clone(),
                law: "PutGet",
                detail: format!("put view {view:?}, then got {actual:?}"),
            });
        }
        Ok(updated)
    }

    /// Recheck GetPut, PutGet, and PutPut over the finite carriers.
    ///
    /// # Errors
    ///
    /// Returns the first law counterexample or closure failure.
    pub fn check_laws(&self) -> Result<BridgeLawEvidence, BridgeError> {
        let source_carrier = self.src.carrier();
        let mut evidence = BridgeLawEvidence {
            source_states: source_carrier.len(),
            view_values: self.view_carrier.len(),
            ..BridgeLawEvidence::default()
        };

        for source in &source_carrier {
            let state = self.capture(source)?;
            let view = self.get(&state)?;
            let restored = self.put(&state, &view)?;
            evidence.get_put_cases += 1;
            if restored != state {
                return Err(BridgeError::LawViolation {
                    bridge: self.name.clone(),
                    law: "GetPut",
                    detail: format!("{state:?} became {restored:?}"),
                });
            }

            for first_view in &self.view_carrier {
                let first = match self.put(&state, first_view) {
                    Ok(updated) => {
                        evidence.put_get_cases += 1;
                        updated
                    }
                    Err(BridgeError::Evaluation {
                        operation: "put", ..
                    }) => {
                        evidence.undefined_puts += 1;
                        continue;
                    }
                    Err(error) => return Err(error),
                };

                for second_view in &self.view_carrier {
                    let sequential = match self.put(&first, second_view) {
                        Ok(updated) => updated,
                        Err(BridgeError::Evaluation {
                            operation: "put", ..
                        }) => continue,
                        Err(error) => return Err(error),
                    };
                    let direct = self.put(&state, second_view).map_err(|error| {
                        BridgeError::LawViolation {
                            bridge: self.name.clone(),
                            law: "PutPut",
                            detail: format!(
                                "sequential edits to {first_view:?}, {second_view:?} succeeded but direct edit failed: {error}"
                            ),
                        }
                    })?;
                    evidence.put_put_cases += 1;
                    if sequential != direct {
                        return Err(BridgeError::LawViolation {
                            bridge: self.name.clone(),
                            law: "PutPut",
                            detail: format!(
                                "through {first_view:?} reached {sequential:?}, direct {second_view:?} reached {direct:?}"
                            ),
                        });
                    }
                }
            }
        }
        Ok(evidence)
    }

    fn get_value(&self, value: &ModelValue) -> Result<ModelValue, BridgeError> {
        let view = (self.get)(value).map_err(|detail| BridgeError::Evaluation {
            bridge: self.name.clone(),
            operation: "get",
            detail,
        })?;
        if !self.view_carrier.contains(&view) {
            return Err(BridgeError::ViewOutsideCarrier {
                bridge: self.name.clone(),
                value: view,
                target: self.tgt.name().to_owned(),
            });
        }
        Ok(view)
    }

    fn validate_state(&self, state: &RecipeState) -> Result<(), BridgeError> {
        let expected = self.capture(&state.value)?;
        if expected.complement != state.complement {
            return Err(BridgeError::InvalidStateComplement {
                bridge: self.name.clone(),
                source_value: state.value.clone(),
            });
        }
        Ok(())
    }
}

fn validate_carrier(
    bridge: &str,
    carrier_name: &'static str,
    carrier: &[ModelValue],
) -> Result<(), BridgeError> {
    if carrier.is_empty() {
        return Err(BridgeError::EmptyCarrier {
            bridge: bridge.to_owned(),
            carrier: carrier_name,
        });
    }
    for (index, value) in carrier.iter().enumerate() {
        if carrier[..index].contains(value) {
            return Err(BridgeError::DuplicateCarrier {
                bridge: bridge.to_owned(),
                carrier: carrier_name,
            });
        }
    }
    Ok(())
}

fn ordered_fiber(
    source_carrier: &[ModelValue],
    view: &ModelValue,
    forward: &RecipeGet,
    backward: &RecipeGet,
) -> Result<Vec<ModelValue>, String> {
    let canonical = backward(view)?;
    let mut fiber = source_carrier
        .iter()
        .filter_map(|source| match forward(source) {
            Ok(candidate_view) if candidate_view == *view => Some(Ok(source.clone())),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some(canonical_index) = fiber.iter().position(|source| source == &canonical) else {
        return Err(format!(
            "backward value {canonical:?} is not in the inverse fiber of {view:?}"
        ));
    };
    fiber.swap(0, canonical_index);
    Ok(fiber)
}

fn as_non_negative_index(value: &ModelValue) -> Result<usize, String> {
    let ModelValue::Int(value) = value else {
        return Err(format!("expected integer complement, got {value:?}"));
    };
    usize::try_from(*value).map_err(|_| format!("negative complement index {value}"))
}

fn compose_complements(left: ModelValue, right: ModelValue) -> ModelValue {
    fn append(complement: ModelValue, output: &mut Vec<ModelValue>) {
        match complement {
            ModelValue::Null => {}
            ModelValue::List(values) => {
                for value in values {
                    append(value, output);
                }
            }
            value => output.push(value),
        }
    }

    let mut values = Vec::new();
    append(left, &mut values);
    append(right, &mut values);
    match values.len() {
        0 => ModelValue::Null,
        1 => values.pop().expect("one complement value"),
        _ => ModelValue::List(values),
    }
}

fn as_i64(value: &ModelValue) -> Result<i64, String> {
    match value {
        ModelValue::Int(value) => Ok(*value),
        other => Err(format!("expected Int, got {other:?}")),
    }
}

fn dyn_gis_twelve() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<12>, Zn<12>>::new(
        "12tet",
        PitchClassN::<12>::carrier,
        Zn::<12>::carrier,
    ))
}

fn dyn_gis_nineteen() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<19>, Zn<19>>::new(
        "19edo",
        PitchClassN::<19>::carrier,
        Zn::<19>::carrier,
    ))
}

fn dyn_gis_twenty_four() -> Arc<dyn DynGis> {
    Arc::new(GisAdapter::<PitchClassN<24>, Zn<24>>::new(
        "24edo",
        PitchClassN::<24>::carrier,
        Zn::<24>::carrier,
    ))
}

fn edo_translation(
    name: &str,
    src: Arc<dyn DynGis>,
    tgt: Arc<dyn DynGis>,
    forward: impl Fn(i64) -> i64 + Send + Sync + 'static,
    backward: impl Fn(i64) -> i64 + Send + Sync + 'static,
) -> RecipeBridge {
    let forward: RecipeGet = Arc::new(move |value| Ok(ModelValue::Int(forward(as_i64(value)?))));
    let backward: RecipeGet = Arc::new(move |value| Ok(ModelValue::Int(backward(as_i64(value)?))));
    RecipeBridge::from_translations(name, src, tgt, forward, backward)
        .expect("bundled EDO translations define a checked finite lens")
}

/// View 12-TET through its even embedding in 24-EDO.
#[must_use]
pub fn twelve_to_twenty_four_edo() -> RecipeBridge {
    edo_translation(
        "12tet_to_24edo",
        dyn_gis_twelve(),
        dyn_gis_twenty_four(),
        |value| (value * 2).rem_euclid(24),
        |value| (value / 2).rem_euclid(12),
    )
}

/// View 12-TET through nearest-degree positions in 19-EDO.
#[must_use]
pub fn twelve_to_nineteen_edo() -> RecipeBridge {
    edo_translation(
        "12tet_to_19edo",
        dyn_gis_twelve(),
        dyn_gis_nineteen(),
        |value| ((19_i64 * value * 2 + 12) / 24).rem_euclid(19),
        |value| ((12_i64 * value * 2 + 19) / 38).rem_euclid(12),
    )
}

/// View 24-EDO as 12-TET while preserving the quarter-tone branch.
#[must_use]
pub fn twenty_four_edo_to_twelve_tet() -> RecipeBridge {
    edo_translation(
        "24edo_to_12tet",
        dyn_gis_twenty_four(),
        dyn_gis_twelve(),
        |value| (value / 2).rem_euclid(12),
        |value| (value * 2).rem_euclid(24),
    )
}

/// View 19-EDO as nearest 12-TET classes with explicit partial fibers.
#[must_use]
pub fn nineteen_edo_to_twelve_tet() -> RecipeBridge {
    edo_translation(
        "19edo_to_12tet",
        dyn_gis_nineteen(),
        dyn_gis_twelve(),
        |value| ((12_i64 * value * 2 + 19) / 38).rem_euclid(12),
        |value| ((19_i64 * value * 2 + 12) / 24).rem_euclid(19),
    )
}

/// Registry of checked recipe bridges keyed by source and target recipe.
#[derive(Default)]
pub struct BridgeRegistry {
    entries: HashMap<(String, String), Arc<RecipeBridge>>,
}

impl BridgeRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one checked bridge.
    ///
    /// # Errors
    ///
    /// Returns an error rather than replacing an existing source-target key.
    pub fn insert(&mut self, bridge: Arc<RecipeBridge>) -> Result<(), BridgeError> {
        let key = (
            bridge.source().name().to_owned(),
            bridge.target().name().to_owned(),
        );
        if self.entries.contains_key(&key) {
            return Err(BridgeError::DuplicateRegistration {
                source_recipe: key.0,
                target_recipe: key.1,
            });
        }
        self.entries.insert(key, bridge);
        Ok(())
    }

    /// Look up a bridge by source and target recipe.
    #[must_use]
    pub fn get(&self, source: &str, target: &str) -> Option<&Arc<RecipeBridge>> {
        self.entries.get(&(source.to_owned(), target.to_owned()))
    }

    /// Compose two registered bridges without mutating the registry.
    ///
    /// # Errors
    ///
    /// Returns an error when either bridge is absent or the composed lens
    /// fails its bounded laws.
    pub fn compose(
        &self,
        name: impl Into<String>,
        source: &str,
        middle: &str,
        target: &str,
    ) -> Result<RecipeBridge, BridgeError> {
        let left = self
            .get(source, middle)
            .ok_or_else(|| BridgeError::MissingRegistration {
                source_recipe: source.to_owned(),
                target_recipe: middle.to_owned(),
            })?;
        let right = self
            .get(middle, target)
            .ok_or_else(|| BridgeError::MissingRegistration {
                source_recipe: middle.to_owned(),
                target_recipe: target.to_owned(),
            })?;
        left.compose(name, right)
    }

    /// Return the number of registered source-target pairs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Return whether the registry is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Return registered source-target pairs in lexical order.
    #[must_use]
    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut pairs = self.entries.keys().cloned().collect::<Vec<_>>();
        pairs.sort();
        pairs
    }
}

/// Construct the registry of bundled EDO bridges.
#[must_use]
pub fn default_registry() -> BridgeRegistry {
    let mut registry = BridgeRegistry::new();
    for bridge in [
        twelve_to_twenty_four_edo(),
        twenty_four_edo_to_twelve_tet(),
        twelve_to_nineteen_edo(),
        nineteen_edo_to_twelve_tet(),
    ] {
        registry
            .insert(Arc::new(bridge))
            .expect("bundled bridge keys are unique");
    }
    registry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_embedding_has_exhaustive_lens_evidence() {
        let bridge = twelve_to_twenty_four_edo();
        assert!(bridge.is_total());
        assert_eq!(bridge.complement_cardinality(), 1);
        assert_eq!(bridge.evidence().source_states, 12);
        assert_eq!(bridge.evidence().view_values, 12);
        assert_eq!(bridge.evidence().get_put_cases, 12);
        assert_eq!(bridge.evidence().put_get_cases, 144);
        assert_eq!(bridge.evidence().put_put_cases, 1_728);
        bridge.check_laws().expect("bounded laws remain valid");
    }

    #[test]
    fn put_preserves_quarter_tone_branch() {
        let bridge = twenty_four_edo_to_twelve_tet();
        let state = bridge.capture(&ModelValue::Int(5)).unwrap();
        assert_eq!(bridge.get(&state).unwrap(), ModelValue::Int(2));
        assert_eq!(state.complement(), &ModelValue::Int(1));

        let updated = bridge.put(&state, &ModelValue::Int(7)).unwrap();
        assert_eq!(updated.value(), &ModelValue::Int(15));
        assert_eq!(updated.complement(), state.complement());
        assert_eq!(bridge.get(&updated).unwrap(), ModelValue::Int(7));
        assert!(bridge.is_total());
        assert_eq!(bridge.complement_cardinality(), 2);
    }

    #[test]
    fn unequal_fibers_reject_only_unpreservable_edits() {
        let bridge = nineteen_edo_to_twelve_tet();
        assert!(!bridge.is_total());
        assert!(bridge.evidence().undefined_puts > 0);
        assert!(bridge.evidence().put_get_cases > 0);
        assert!(bridge.evidence().put_put_cases > 0);
        bridge.check_laws().expect("defined domain obeys all laws");

        let state = bridge
            .source()
            .carrier()
            .into_iter()
            .map(|source| bridge.capture(&source).unwrap())
            .find(|state| state.complement() == &ModelValue::Int(1))
            .expect("19-to-12 has a second inverse branch");
        let unavailable = bridge
            .view_carrier()
            .iter()
            .find(|view| bridge.put(&state, view).is_err())
            .expect("some singleton fiber cannot preserve branch one");
        assert!(bridge.put(&state, unavailable).is_err());
    }

    #[test]
    fn identity_and_composition_are_checked() {
        let identity = RecipeBridge::identity(dyn_gis_twelve()).unwrap();
        assert!(identity.is_total());
        assert_eq!(identity.complement_cardinality(), 1);

        let registry = default_registry();
        let round_trip = registry
            .compose("12tet_via_24edo", "12tet", "24edo", "12tet")
            .unwrap();
        assert!(round_trip.is_total());
        for source in round_trip.source().carrier() {
            let state = round_trip.capture(&source).unwrap();
            assert_eq!(round_trip.get(&state).unwrap(), source);
        }
    }

    #[test]
    fn registry_rejects_duplicate_keys() {
        let mut registry = default_registry();
        let duplicate = Arc::new(twelve_to_twenty_four_edo());
        assert!(matches!(
            registry.insert(duplicate),
            Err(BridgeError::DuplicateRegistration { .. })
        ));
    }

    #[test]
    fn debug_summary_reports_state_shape() {
        let bridge = twenty_four_edo_to_twelve_tet();
        let debug = format!("{bridge:?}");
        assert!(debug.contains("complement_cardinality: 2"));
        assert!(debug.contains("total: true"));
    }
}
