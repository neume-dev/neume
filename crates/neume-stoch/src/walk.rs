//! Reproducible walks over generalized interval systems and groupoids.
//!
//! [`GisWalk`] keeps its step law as an exact [`Mass`] over canonical group
//! values. A free step sends `x` to `x.act(g)`. Consequently, the distribution
//! after `n` free steps is the action pushforward of the convolution power
//! `steps^n`, and composing free walks is convolution.
//!
//! Draw `i` always uses `path.child(Index(i))`. Extending a trajectory
//! therefore preserves its complete prefix. Boundaries are explicit data:
//! cyclic carriers use [`Boundary::Wrap`] (their action already performs the
//! quotient), while ordered or metrized carriers opt into reflect or clamp by
//! supplying their own projection. No ordering is imposed on every GIS.
//!
//! The continuous `random_walk` transform remains a separate continuous-limit
//! process. Its `f64` increments are not representable by a finitely supported
//! mass. Integer `note_walk` is the regular action of the additive integers,
//! but remains independently registered in `neume-pattern-transform`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use neume_cat::{Gis, Group, Groupoid};
use panproto_gat::ModelValue;

use crate::{Mass, MassError, SeedLabel, SeedPath, StochKernel};

/// Failure to construct or evaluate a categorical random walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalkError {
    /// Exact mass construction or conditioning failed.
    Mass(MassError),
    /// A conditioned walk has no compatible outgoing step.
    DeadEnd {
        /// Draw index at which no step remained.
        step: usize,
    },
    /// A type-erased GIS operation failed.
    Dynamic(String),
    /// Reflect and clamp require typed interval or ordering structure.
    UnsupportedDynamicBoundary(&'static str),
}

impl fmt::Display for WalkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mass(error) => error.fmt(formatter),
            Self::DeadEnd { step } => {
                write!(
                    formatter,
                    "walk has no compatible outgoing step at index {step}"
                )
            }
            Self::Dynamic(error) => formatter.write_str(error),
            Self::UnsupportedDynamicBoundary(boundary) => write!(
                formatter,
                "{boundary} boundaries require a typed GIS with an explicit projection; \
                 a type-erased walk supports free, wrap, and condition boundaries"
            ),
        }
    }
}

impl std::error::Error for WalkError {}

impl From<MassError> for WalkError {
    fn from(value: MassError) -> Self {
        Self::Mass(value)
    }
}

/// Canonically ordered wrapper around a certified group element.
///
/// [`Group`] already requires an injective `ModelValue` representation for
/// model checking. The wrapper orders that representation, allowing
/// [`Mass`] to carry groups such as `FreeAbelian` without imposing a musically
/// meaningful order on the action space.
#[derive(Clone)]
pub struct GroupStep<G: Group> {
    key: Vec<u8>,
    value: G,
}

impl<G: Group> GroupStep<G> {
    /// Wrap a group value using its certified model representation as key.
    #[must_use]
    pub fn new(value: G) -> Self {
        Self {
            key: model_value_key(&value.to_value()),
            value,
        }
    }

    /// Borrow the underlying group element.
    #[must_use]
    pub const fn value(&self) -> &G {
        &self.value
    }

    /// Consume the wrapper and return the group element.
    #[must_use]
    pub fn into_value(self) -> G {
        self.value
    }
}

impl<G: Group> fmt::Debug for GroupStep<G> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.value.fmt(formatter)
    }
}

impl<G: Group> PartialEq for GroupStep<G> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<G: Group> Eq for GroupStep<G> {}

impl<G: Group> PartialOrd for GroupStep<G> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<G: Group> Ord for GroupStep<G> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

impl<G: Group> Group for GroupStep<G> {
    fn identity() -> Self {
        Self::new(G::identity())
    }

    fn op(&self, other: &Self) -> Self {
        Self::new(self.value.op(&other.value))
    }

    fn inverse(&self) -> Self {
        Self::new(self.value.inverse())
    }

    fn to_value(&self) -> ModelValue {
        self.value.to_value()
    }

    fn from_value(value: &ModelValue) -> Result<Self, String> {
        G::from_value(value).map(Self::new)
    }
}

type Projection<X> = Arc<dyn Fn(&X, &X, &X) -> X + Send + Sync>;
type Predicate<X> = Arc<dyn Fn(&X) -> bool + Send + Sync>;

/// Boundary policy for a typed GIS walk.
///
/// `Reflect` and `Clamp` deliberately carry their projection operation. This
/// keeps interval betweenness or ordering local to those variants instead of
/// adding an `Ord` bound to every action space.
pub enum Boundary<X> {
    /// Leave the action result unchanged.
    Free,
    /// Use the carrier's quotient action. For a cyclic GIS this is the lawful
    /// wrap operation and needs no additional arithmetic.
    Wrap,
    /// Fold an action result into the inclusive region between two endpoints.
    Reflect {
        /// Lower endpoint.
        lo: X,
        /// Upper endpoint.
        hi: X,
        /// Carrier-specific interval folding operation.
        project: Projection<X>,
    },
    /// Project an action result to the nearest inclusive endpoint.
    Clamp {
        /// Lower endpoint.
        lo: X,
        /// Upper endpoint.
        hi: X,
        /// Carrier-specific clamp operation.
        project: Projection<X>,
    },
    /// Renormalize the step mass after restricting resulting states.
    Condition(Predicate<X>),
}

impl<X> Boundary<X> {
    /// Construct a reflect boundary with carrier-specific interval folding.
    #[must_use]
    pub fn reflect(
        lo: X,
        hi: X,
        project: impl Fn(&X, &X, &X) -> X + Send + Sync + 'static,
    ) -> Self {
        Self::Reflect {
            lo,
            hi,
            project: Arc::new(project),
        }
    }

    /// Construct a clamp boundary with carrier-specific projection.
    #[must_use]
    pub fn clamp(lo: X, hi: X, project: impl Fn(&X, &X, &X) -> X + Send + Sync + 'static) -> Self {
        Self::Clamp {
            lo,
            hi,
            project: Arc::new(project),
        }
    }

    /// Construct a conditioning boundary.
    #[must_use]
    pub fn condition(predicate: impl Fn(&X) -> bool + Send + Sync + 'static) -> Self {
        Self::Condition(Arc::new(predicate))
    }
}

impl<X: Clone> Clone for Boundary<X> {
    fn clone(&self) -> Self {
        match self {
            Self::Free => Self::Free,
            Self::Wrap => Self::Wrap,
            Self::Reflect { lo, hi, project } => Self::Reflect {
                lo: lo.clone(),
                hi: hi.clone(),
                project: Arc::clone(project),
            },
            Self::Clamp { lo, hi, project } => Self::Clamp {
                lo: lo.clone(),
                hi: hi.clone(),
                project: Arc::clone(project),
            },
            Self::Condition(predicate) => Self::Condition(Arc::clone(predicate)),
        }
    }
}

impl<X: fmt::Debug> fmt::Debug for Boundary<X> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Free => formatter.write_str("Free"),
            Self::Wrap => formatter.write_str("Wrap"),
            Self::Reflect { lo, hi, .. } => formatter
                .debug_struct("Reflect")
                .field("lo", lo)
                .field("hi", hi)
                .finish_non_exhaustive(),
            Self::Clamp { lo, hi, .. } => formatter
                .debug_struct("Clamp")
                .field("lo", lo)
                .field("hi", hi)
                .finish_non_exhaustive(),
            Self::Condition(_) => formatter.write_str("Condition(..)"),
        }
    }
}

/// A reproducible group-action random walk.
pub struct GisWalk<X: Gis> {
    start: X,
    steps: Mass<GroupStep<X::G>>,
    boundary: Boundary<X>,
}

impl<X: Gis + Clone> GisWalk<X> {
    /// Construct a walk from nonnegative integer step weights.
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`MassError`] for an empty or zero-total
    /// step table.
    pub fn weighted(
        start: X,
        steps: impl IntoIterator<Item = (u64, X::G)>,
        boundary: Boundary<X>,
    ) -> Result<Self, WalkError> {
        let steps = Mass::weighted(
            steps
                .into_iter()
                .map(|(weight, step)| (weight, GroupStep::new(step))),
        )?;
        Ok(Self {
            start,
            steps,
            boundary,
        })
    }

    /// Construct from an existing exact mass.
    ///
    /// # Errors
    ///
    /// Returns an exact-arithmetic error if canonical-key collisions cannot be
    /// combined.
    pub fn from_mass(start: X, steps: &Mass<X::G>, boundary: Boundary<X>) -> Result<Self, WalkError>
    where
        X::G: Ord,
    {
        Ok(Self {
            start,
            steps: steps.map(|step| GroupStep::new(step.clone()))?,
            boundary,
        })
    }

    /// Starting state.
    #[must_use]
    pub const fn start(&self) -> &X {
        &self.start
    }

    /// Exact canonical step distribution.
    #[must_use]
    pub const fn steps(&self) -> &Mass<GroupStep<X::G>> {
        &self.steps
    }

    /// Boundary policy.
    #[must_use]
    pub const fn boundary(&self) -> &Boundary<X> {
        &self.boundary
    }

    /// Produce the start state followed by `n` reproducible action results.
    ///
    /// A condition boundary renormalizes the step mass at each state. Reflect
    /// and clamp apply their carrier-specific projection after the draw.
    ///
    /// # Errors
    ///
    /// Returns [`WalkError::DeadEnd`] when conditioning removes every step,
    /// or propagates exact renormalization overflow.
    pub fn trajectory(&self, n: usize, path: &SeedPath) -> Result<Vec<X>, WalkError> {
        let mut output = Vec::with_capacity(n.saturating_add(1));
        let mut current = self.start.clone();
        output.push(current.clone());
        for index in 0..n {
            let step_path = path.child(SeedLabel::Index(u64::try_from(index).unwrap_or(u64::MAX)));
            let step = self.draw_step(&current, index, &step_path)?;
            let candidate = current.act(step.value());
            current = match &self.boundary {
                Boundary::Free | Boundary::Wrap | Boundary::Condition(_) => candidate,
                Boundary::Reflect { lo, hi, project } | Boundary::Clamp { lo, hi, project } => {
                    project(&candidate, lo, hi)
                }
            };
            output.push(current.clone());
        }
        Ok(output)
    }

    /// Exact `n`-fold convolution power of the free step law.
    ///
    /// Acting on the start state with this distribution is the same
    /// distribution as composing `n` one-step free kernels.
    ///
    /// # Errors
    ///
    /// Propagates checked rational arithmetic overflow from [`Mass::conv`].
    pub fn free_step_power(&self, n: usize) -> Result<Mass<GroupStep<X::G>>, WalkError> {
        let mut power = Mass::point(GroupStep::<X::G>::identity());
        for _ in 0..n {
            power = power.conv(&self.steps)?;
        }
        Ok(power)
    }

    fn draw_step(
        &self,
        current: &X,
        index: usize,
        path: &SeedPath,
    ) -> Result<GroupStep<X::G>, WalkError> {
        let available = match &self.boundary {
            Boundary::Condition(predicate) => self
                .steps
                .condition(|step| predicate(&current.act(step.value())))?
                .ok_or(WalkError::DeadEnd { step: index })?,
            _ => self.steps.clone(),
        };
        Ok(available.sample(path))
    }
}

impl<X> GisWalk<X>
where
    X: Gis + Clone + Ord,
{
    /// Present the one-step walk kernel on an explicit finite carrier.
    ///
    /// Use the complete carrier for finite spaces and a documented truncation
    /// for infinite spaces. This is the finite presentation required by
    /// [`StochKernel`].
    ///
    /// # Errors
    ///
    /// Returns [`WalkError::DeadEnd`] if a conditioned state has no outgoing
    /// transition, and propagates exact mass arithmetic failures.
    pub fn kernel_on(
        &self,
        carrier: impl IntoIterator<Item = X>,
    ) -> Result<StochKernel<X, X>, WalkError> {
        let fallback = self.transition_mass(&self.start, 0)?;
        let table = carrier
            .into_iter()
            .map(|state| self.transition_mass(&state, 0).map(|mass| (state, mass)))
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        Ok(StochKernel::new(table, fallback))
    }

    /// Present the one-step kernel at the starting state.
    ///
    /// This compact form is suitable when the walk is only queried from its
    /// declared start. Use [`Self::kernel_on`] before composing across an
    /// entire finite carrier.
    ///
    /// # Errors
    ///
    /// As [`Self::kernel_on`].
    pub fn kernel(&self) -> Result<StochKernel<X, X>, WalkError> {
        self.kernel_on([self.start.clone()])
    }

    fn transition_mass(&self, current: &X, index: usize) -> Result<Mass<X>, WalkError> {
        let candidates = self.steps.map(|step| current.act(step.value()))?;
        match &self.boundary {
            Boundary::Free | Boundary::Wrap => Ok(candidates),
            Boundary::Reflect { lo, hi, project } | Boundary::Clamp { lo, hi, project } => {
                Ok(candidates.map(|candidate| project(candidate, lo, hi))?)
            }
            Boundary::Condition(predicate) => candidates
                .condition(|candidate| predicate(candidate))?
                .ok_or(WalkError::DeadEnd { step: index }),
        }
    }
}

/// A labeled groupoid morphism with a stable distribution key.
#[derive(Clone)]
pub struct GroupoidStep<M> {
    ordinal: u64,
    label: String,
    morphism: M,
}

impl<M> GroupoidStep<M> {
    /// Stable user-facing generator label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Borrow the underlying morphism.
    #[must_use]
    pub const fn morphism(&self) -> &M {
        &self.morphism
    }
}

impl<M: fmt::Debug> fmt::Debug for GroupoidStep<M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GroupoidStep")
            .field("ordinal", &self.ordinal)
            .field("label", &self.label)
            .field("morphism", &self.morphism)
            .finish()
    }
}

impl<M> PartialEq for GroupoidStep<M> {
    fn eq(&self, other: &Self) -> bool {
        self.ordinal == other.ordinal
    }
}

impl<M> Eq for GroupoidStep<M> {}

impl<M> PartialOrd for GroupoidStep<M> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<M> Ord for GroupoidStep<M> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ordinal.cmp(&other.ordinal)
    }
}

/// A groupoid walk whose generator mass is renormalized at every object.
pub struct GroupoidWalk<Gd: Groupoid> {
    groupoid: Gd,
    start: Gd::Obj,
    steps: Mass<GroupoidStep<Gd::Mor>>,
}

impl<Gd: Groupoid> GroupoidWalk<Gd> {
    /// Construct from `(weight, label, morphism)` generator rows.
    ///
    /// The stable row ordinal distinguishes labels rooted at different source
    /// objects. At each draw only rows whose morphism source equals the current
    /// object remain, and their exact weights are renormalized.
    ///
    /// # Errors
    ///
    /// Returns a mass construction error for an empty or zero-total table.
    pub fn weighted(
        groupoid: Gd,
        start: Gd::Obj,
        steps: impl IntoIterator<Item = (u64, String, Gd::Mor)>,
    ) -> Result<Self, WalkError> {
        let entries = steps
            .into_iter()
            .enumerate()
            .map(|(ordinal, (weight, label, morphism))| {
                (
                    weight,
                    GroupoidStep {
                        ordinal: u64::try_from(ordinal).unwrap_or(u64::MAX),
                        label,
                        morphism,
                    },
                )
            });
        Ok(Self {
            groupoid,
            start,
            steps: Mass::weighted(entries)?,
        })
    }

    /// Exact outgoing generator mass at `object`, renormalized after source
    /// filtering.
    ///
    /// # Errors
    ///
    /// Propagates exact normalization overflow. `Ok(None)` denotes a dead end.
    pub fn outgoing(
        &self,
        object: &Gd::Obj,
    ) -> Result<Option<Mass<GroupoidStep<Gd::Mor>>>, WalkError> {
        Ok(self
            .steps
            .condition(|step| self.groupoid.src(step.morphism()) == *object)?)
    }

    /// Produce the start object followed by `n` compatible targets.
    ///
    /// # Errors
    ///
    /// Returns [`WalkError::DeadEnd`] when an object has no source-compatible
    /// labeled generator.
    pub fn trajectory(&self, n: usize, path: &SeedPath) -> Result<Vec<Gd::Obj>, WalkError> {
        let mut output = Vec::with_capacity(n.saturating_add(1));
        let mut current = self.start.clone();
        output.push(current.clone());
        for index in 0..n {
            let available = self
                .outgoing(&current)?
                .ok_or(WalkError::DeadEnd { step: index })?;
            let step = available
                .sample(&path.child(SeedLabel::Index(u64::try_from(index).unwrap_or(u64::MAX))));
            debug_assert_eq!(self.groupoid.src(step.morphism()), current);
            current = self.groupoid.tgt(step.morphism());
            output.push(current.clone());
        }
        Ok(output)
    }
}

type DynPredicate = Arc<dyn Fn(&ModelValue) -> bool + Send + Sync>;

/// Minimal object-safe GIS surface needed by a type-erased walk.
///
/// The recipe layer implements this interface for its richer `DynGis`
/// registry object, keeping recipe resolution above the stochastic core.
pub trait DynWalkGis: Send + Sync {
    /// Registered space name.
    fn name(&self) -> &str;

    /// Translate a state by a type-erased interval.
    ///
    /// # Errors
    ///
    /// Returns a conversion or carrier error from the dynamic GIS.
    fn translate(&self, state: &ModelValue, step: &ModelValue) -> Result<ModelValue, String>;
}

/// Boundary request for a type-erased GIS walk.
pub enum DynBoundary {
    /// Leave translated model values unchanged.
    Free,
    /// Use the dynamic carrier's quotient translation.
    Wrap,
    /// Renormalize steps whose translated values satisfy the predicate.
    Condition(DynPredicate),
    /// Typed reflect request, rejected by [`DynGisWalk::new`].
    Reflect {
        /// Requested lower endpoint.
        lo: ModelValue,
        /// Requested upper endpoint.
        hi: ModelValue,
    },
    /// Typed clamp request, rejected by [`DynGisWalk::new`].
    Clamp {
        /// Requested lower endpoint.
        lo: ModelValue,
        /// Requested upper endpoint.
        hi: ModelValue,
    },
}

impl DynBoundary {
    /// Construct a dynamic conditioning boundary.
    #[must_use]
    pub fn condition(predicate: impl Fn(&ModelValue) -> bool + Send + Sync + 'static) -> Self {
        Self::Condition(Arc::new(predicate))
    }
}

impl Clone for DynBoundary {
    fn clone(&self) -> Self {
        match self {
            Self::Free => Self::Free,
            Self::Wrap => Self::Wrap,
            Self::Condition(predicate) => Self::Condition(Arc::clone(predicate)),
            Self::Reflect { lo, hi } => Self::Reflect {
                lo: lo.clone(),
                hi: hi.clone(),
            },
            Self::Clamp { lo, hi } => Self::Clamp {
                lo: lo.clone(),
                hi: hi.clone(),
            },
        }
    }
}

impl fmt::Debug for DynBoundary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Free => formatter.write_str("Free"),
            Self::Wrap => formatter.write_str("Wrap"),
            Self::Condition(_) => formatter.write_str("Condition(..)"),
            Self::Reflect { lo, hi } => formatter
                .debug_struct("Reflect")
                .field("lo", lo)
                .field("hi", hi)
                .finish(),
            Self::Clamp { lo, hi } => formatter
                .debug_struct("Clamp")
                .field("lo", lo)
                .field("hi", hi)
                .finish(),
        }
    }
}

#[derive(Clone, Debug)]
struct DynStep {
    key: Vec<u8>,
    value: ModelValue,
}

impl DynStep {
    fn new(value: ModelValue) -> Self {
        Self {
            key: model_value_key(&value),
            value,
        }
    }
}

impl PartialEq for DynStep {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for DynStep {}

impl PartialOrd for DynStep {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DynStep {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}

/// A name-resolved walk over a recipe adapter implementing [`DynWalkGis`].
///
/// The type-erased interval surface does not expose interval magnitude or
/// betweenness, so reflect and clamp are rejected instead of guessed.
pub struct DynGisWalk {
    gis: Arc<dyn DynWalkGis>,
    start: ModelValue,
    steps: Mass<DynStep>,
    boundary: DynBoundary,
}

impl DynGisWalk {
    /// Construct against an already-resolved dynamic GIS.
    ///
    /// # Errors
    ///
    /// Rejects reflect and clamp because [`DynWalkGis`] has no lawful
    /// interval-magnitude hook.
    pub fn new(
        gis: Arc<dyn DynWalkGis>,
        start: ModelValue,
        steps: impl IntoIterator<Item = (u64, ModelValue)>,
        boundary: DynBoundary,
    ) -> Result<Self, WalkError> {
        match boundary {
            DynBoundary::Reflect { .. } => {
                return Err(WalkError::UnsupportedDynamicBoundary("reflect"));
            }
            DynBoundary::Clamp { .. } => {
                return Err(WalkError::UnsupportedDynamicBoundary("clamp"));
            }
            _ => {}
        }
        let steps = Mass::weighted(
            steps
                .into_iter()
                .map(|(weight, value)| (weight, DynStep::new(value))),
        )?;
        for step in steps.support() {
            gis.translate(&start, &step.value)
                .map_err(WalkError::Dynamic)?;
        }
        Ok(Self {
            gis,
            start,
            steps,
            boundary,
        })
    }

    /// Name of the selected recipe GIS.
    #[must_use]
    pub fn gis_name(&self) -> &str {
        self.gis.name()
    }

    /// Produce the start model value followed by `n` dynamic translations.
    ///
    /// # Errors
    ///
    /// Returns a dynamic translation error or a conditioned dead end.
    pub fn trajectory(&self, n: usize, path: &SeedPath) -> Result<Vec<ModelValue>, WalkError> {
        let mut output = Vec::with_capacity(n.saturating_add(1));
        let mut current = self.start.clone();
        output.push(current.clone());
        for index in 0..n {
            let available = match &self.boundary {
                DynBoundary::Condition(predicate) => {
                    let mut allowed = BTreeSet::new();
                    for step in self.steps.support() {
                        let candidate = self
                            .gis
                            .translate(&current, &step.value)
                            .map_err(WalkError::Dynamic)?;
                        if predicate(&candidate) {
                            allowed.insert(step.key.clone());
                        }
                    }
                    self.steps
                        .condition(|step| allowed.contains(&step.key))?
                        .ok_or(WalkError::DeadEnd { step: index })?
                }
                DynBoundary::Free | DynBoundary::Wrap => self.steps.clone(),
                DynBoundary::Reflect { .. } | DynBoundary::Clamp { .. } => {
                    unreachable!("new rejects unsupported dynamic boundaries")
                }
            };
            let step = available
                .sample(&path.child(SeedLabel::Index(u64::try_from(index).unwrap_or(u64::MAX))));
            current = self
                .gis
                .translate(&current, &step.value)
                .map_err(WalkError::Dynamic)?;
            output.push(current.clone());
        }
        Ok(output)
    }
}

fn model_value_key(value: &ModelValue) -> Vec<u8> {
    let mut output = Vec::new();
    encode_model_value(value, &mut output);
    output
}

fn encode_model_value(value: &ModelValue, output: &mut Vec<u8>) {
    match value {
        ModelValue::Str(value) => {
            output.push(0);
            encode_bytes(value.as_bytes(), output);
        }
        ModelValue::Int(value) => {
            output.push(1);
            output.extend_from_slice(&value.to_be_bytes());
        }
        ModelValue::Bool(value) => {
            output.extend_from_slice(&[2, u8::from(*value)]);
        }
        ModelValue::List(values) => {
            output.push(3);
            encode_len(values.len(), output);
            for value in values {
                encode_model_value(value, output);
            }
        }
        ModelValue::Map(values) => {
            output.push(4);
            encode_len(values.len(), output);
            let mut entries = values.iter().collect::<Vec<_>>();
            entries.sort_unstable_by_key(|(key, _)| *key);
            for (key, value) in entries {
                encode_bytes(key.as_bytes(), output);
                encode_model_value(value, output);
            }
        }
        ModelValue::Constructor { tag, args } => {
            output.push(5);
            encode_bytes(tag.as_bytes(), output);
            encode_len(args.len(), output);
            for argument in args {
                encode_model_value(argument, output);
            }
        }
        ModelValue::Null => output.push(6),
        other => {
            output.push(u8::MAX);
            encode_bytes(format!("{other:?}").as_bytes(), output);
        }
    }
}

fn encode_bytes(bytes: &[u8], output: &mut Vec<u8>) {
    encode_len(bytes.len(), output);
    output.extend_from_slice(bytes);
}

fn encode_len(len: usize, output: &mut Vec<u8>) {
    output.extend_from_slice(&u64::try_from(len).unwrap_or(u64::MAX).to_be_bytes());
}

#[cfg(test)]
mod tests {
    use neume_cat::GroupAction;
    use neume_cat::instances::n_edo::PitchClassN;
    use neume_cat::instances::plr_groupoid::{PlrGroupoid, PlrMor, Quality, Triad};
    use neume_cat::instances::zn::Zn;
    use neume_cat::laws::{check_group_action_model, check_groupoid_model};
    use num_rational::Ratio;
    use proptest::prelude::*;

    use super::*;

    fn pitch_walk(boundary: Boundary<PitchClassN<12>>) -> GisWalk<PitchClassN<12>> {
        GisWalk::weighted(
            PitchClassN::new(6),
            [
                (1, Zn::<12>::from_i64(-5)),
                (2, Zn::<12>::identity()),
                (1, Zn::<12>::from_i64(5)),
            ],
            boundary,
        )
        .unwrap()
    }

    #[test]
    fn fixed_seed_trajectory_is_reproducible_and_prefix_stable() {
        let walk = pitch_walk(Boundary::Wrap);
        let path = SeedPath::root(17);
        let short = walk.trajectory(24, &path).unwrap();
        let long = walk.trajectory(48, &path).unwrap();
        assert_eq!(short, long[..short.len()]);
        assert_eq!(short, walk.trajectory(24, &path).unwrap());
    }

    proptest! {
        #[test]
        fn free_composition_is_convolution_power(n in 0_usize..6, m in 0_usize..6) {
            let walk = pitch_walk(Boundary::Free);
            let composed = walk
                .free_step_power(n)
                .unwrap()
                .conv(&walk.free_step_power(m).unwrap())
                .unwrap();
            prop_assert_eq!(walk.free_step_power(n + m).unwrap(), composed);
        }

        #[test]
        fn free_kernel_evolution_is_the_action_pushforward_of_convolution(n in 1_usize..6) {
            let walk = GisWalk::weighted(
                OrderedPitch(0),
                [
                    (1, Zn::<12>::from_i64(-1)),
                    (2, Zn::<12>::identity()),
                    (1, Zn::<12>::new(1)),
                ],
                Boundary::Free,
            )
            .unwrap();
            let carrier = (0..12).map(OrderedPitch).collect::<Vec<_>>();
            let one_step = walk.kernel_on(carrier).unwrap();
            let mut evolved = one_step.clone();
            for _ in 1..n {
                evolved = evolved.then(&one_step).unwrap();
            }
            let expected = walk
                .free_step_power(n)
                .unwrap()
                .map(|step| OrderedPitch(0).act(step.value()))
                .unwrap();
            prop_assert_eq!(evolved.apply(&OrderedPitch(0)), &expected);
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct OrderedPitch(u8);

    impl GroupAction<Zn<12>> for OrderedPitch {
        fn act(&self, interval: &Zn<12>) -> Self {
            Self(((u32::from(self.0) + interval.value()) % 12) as u8)
        }
    }

    impl Gis for OrderedPitch {
        type G = Zn<12>;

        fn interval(left: &Self, right: &Self) -> Self::G {
            Zn::from_i64(i64::from(right.0) - i64::from(left.0))
        }
    }

    #[test]
    fn walk_kernel_composes_through_stochastic_kleisli_then() {
        let walk = GisWalk::weighted(
            OrderedPitch(0),
            [
                (1, Zn::<12>::from_i64(-1)),
                (2, Zn::<12>::identity()),
                (1, Zn::<12>::new(1)),
            ],
            Boundary::Wrap,
        )
        .unwrap();
        let carrier = (0..12).map(OrderedPitch).collect::<Vec<_>>();
        let walk_kernel = walk.kernel_on(carrier.clone()).unwrap();
        // A non-trivial successor kernel stands in for the transition
        // presentation used by a first-order Markov chain.
        let successor = StochKernel::new(
            carrier
                .iter()
                .cloned()
                .map(|state| (state.clone(), Mass::point(OrderedPitch((state.0 + 2) % 12))))
                .collect(),
            Mass::point(OrderedPitch(2)),
        );
        let composed = walk_kernel.then(&successor).unwrap();
        for state in carrier {
            let expected = walk_kernel
                .apply(&state)
                .map(|pitch| OrderedPitch((pitch.0 + 2) % 12))
                .unwrap();
            assert_eq!(composed.apply(&state), &expected);
        }
    }

    #[test]
    fn pitch_action_remains_certified_on_the_full_carrier() {
        let violations = check_group_action_model::<Zn<12>, PitchClassN<12>>(
            "WalkPitchClass12",
            &Zn::<12>::carrier(),
            &PitchClassN::<12>::carrier(),
        )
        .unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
    }

    #[test]
    fn explicit_reflection_keeps_pitch_walk_inside_bounds() {
        let boundary = Boundary::reflect(
            PitchClassN::<12>::new(2),
            PitchClassN::<12>::new(9),
            |candidate, lo, hi| {
                let mut value = i64::from(candidate.value());
                let lo = i64::from(lo.value());
                let hi = i64::from(hi.value());
                while value < lo || value > hi {
                    if value < lo {
                        value = lo + (lo - value);
                    }
                    if value > hi {
                        value = hi - (value - hi);
                    }
                }
                PitchClassN::new(value as u32)
            },
        );
        let walk = pitch_walk(boundary);
        let trajectory = walk.trajectory(256, &SeedPath::root(4)).unwrap();
        assert!(
            trajectory
                .iter()
                .all(|pitch| (2..=9).contains(&pitch.value()))
        );
    }

    fn plr_walk(start: Triad) -> GroupoidWalk<PlrGroupoid> {
        let entries = Triad::carrier().into_iter().flat_map(|source| {
            [
                (
                    1,
                    format!("P:{}:{:?}", source.root, source.quality),
                    PlrMor::p(source),
                ),
                (
                    2,
                    format!("L:{}:{:?}", source.root, source.quality),
                    PlrMor::l(source),
                ),
                (
                    2,
                    format!("R:{}:{:?}", source.root, source.quality),
                    PlrMor::r(source),
                ),
            ]
        });
        GroupoidWalk::weighted(PlrGroupoid, start, entries).unwrap()
    }

    #[test]
    fn plr_filters_and_renormalizes_generators_per_object() {
        let start = Triad::new(0, Quality::Major);
        let walk = plr_walk(start);
        let outgoing = walk.outgoing(&start).unwrap().unwrap();
        assert_eq!(outgoing.support().count(), 3);
        let weights = outgoing
            .support()
            .map(|step| {
                (
                    step.label().chars().next().unwrap(),
                    outgoing.weight_of(step),
                )
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(weights[&'P'], Ratio::new(1, 5));
        assert_eq!(weights[&'L'], Ratio::new(2, 5));
        assert_eq!(weights[&'R'], Ratio::new(2, 5));

        let trajectory = walk.trajectory(256, &SeedPath::root(9)).unwrap();
        assert_eq!(trajectory.len(), 257);
    }

    #[test]
    fn plr_groupoid_is_certified_on_its_full_carrier() {
        let violations =
            check_groupoid_model::<PlrGroupoid>("PLR walk", &Triad::carrier(), &PlrMor::carrier())
                .unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
