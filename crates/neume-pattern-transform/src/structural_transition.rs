//! Coordinated structural transitions over cyclic ensemble roles.
//!
//! The carrier is tradition-neutral. Packages supply named profiles with
//! corpus-specific provenance, while scheduling and pattern transformation
//! operate only on the typed relationships declared here.

use std::collections::{BTreeMap, BTreeSet};

use neume_core::{CycleForm, Ease, MidiEvent, Pattern, Ticks};
use serde::{Deserialize, Serialize};

use crate::{
    LevelMode, PatternTransform, PatternTransformArg, PatternTransformContext,
    PatternTransformError, density_level,
};

/// Positive reduced rational used by tempo and density changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransitionRatio {
    numerator: u32,
    denominator: u32,
}

impl TransitionRatio {
    /// Construct a positive reduced ratio.
    ///
    /// # Errors
    ///
    /// Returns an error when either term is zero.
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, StructuralTransitionError> {
        if numerator == 0 || denominator == 0 {
            return Err(StructuralTransitionError::InvalidRatio {
                numerator,
                denominator,
            });
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// Multiplicative identity.
    #[must_use]
    pub const fn one() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    /// Reduced numerator.
    #[must_use]
    pub const fn numerator(self) -> u32 {
        self.numerator
    }

    /// Reduced denominator.
    #[must_use]
    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    /// Floating-point projection used only at tempo and velocity boundaries.
    #[must_use]
    pub fn factor(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

/// Gradual temporal-flow change associated with a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TempoFlow {
    /// Target tempo as a rational factor of the active tempo.
    pub target: TransitionRatio,
    /// Interpolation used across the transition span.
    pub curve: Ease,
}

/// One density stage relative to the transition's first cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DensityStage {
    /// Zero-based cycle offset inside the transition.
    pub cycle_offset: u32,
    /// Exact density level active from this offset onward.
    pub level: TransitionRatio,
}

/// Whether a logical ensemble role remains present around a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleDisposition {
    /// Retain material before, during, and after the transition.
    Continue,
    /// Suppress material before the transition and enter at its first cycle.
    EnterAtStart,
    /// Retain material through the transition and withdraw at its completion.
    WithdrawAtEnd,
}

/// Staged density and participation change for one logical role.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoleTransition {
    /// Package-local logical role name.
    pub logical_role: String,
    /// Participation around the transition boundary.
    pub disposition: RoleDisposition,
    /// Ordered density stages, beginning at cycle offset zero.
    pub density_stages: Vec<DensityStage>,
}

impl RoleTransition {
    /// Construct and validate a role transition.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid role name, an empty density arc, a
    /// nonzero first offset, or offsets that are not strictly increasing.
    pub fn new(
        logical_role: impl Into<String>,
        disposition: RoleDisposition,
        density_stages: impl Into<Vec<DensityStage>>,
    ) -> Result<Self, StructuralTransitionError> {
        let logical_role = valid_name("logical role", logical_role)?;
        let density_stages = density_stages.into();
        if density_stages.first().map(|stage| stage.cycle_offset) != Some(0) {
            return Err(StructuralTransitionError::DensityArcMustStartAtZero {
                role: logical_role,
            });
        }
        if density_stages
            .windows(2)
            .any(|pair| pair[0].cycle_offset >= pair[1].cycle_offset)
        {
            return Err(StructuralTransitionError::DensityOffsetsNotIncreasing {
                role: logical_role,
            });
        }
        Ok(Self {
            logical_role,
            disposition,
            density_stages,
        })
    }
}

/// Change applied to a cycle-punctuation role at transition completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PunctuationBehavior {
    /// Leave punctuation unchanged.
    Retain,
    /// Scale punctuation velocity by an exact positive ratio.
    Emphasize(TransitionRatio),
    /// Retain every `n`th event after the transition.
    Thin {
        /// Positive event-selection stride.
        every: u32,
    },
    /// Remove punctuation after the transition.
    Suspend,
}

/// Punctuation behavior tied to the shared transition.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PunctuationTransition {
    /// Logical punctuation role bound by the composition.
    pub logical_role: String,
    /// Behavior after transition completion.
    pub behavior: PunctuationBehavior,
}

/// Semantic kind of one ensemble-leadership cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeadershipCueKind {
    /// Signal that the transition is about to begin.
    Prepare,
    /// Initiate the coordinated change.
    Initiate,
    /// Confirm arrival in the new state.
    Settle,
    /// Release the ensemble from the changed state.
    Release,
}

/// One required leadership cue at a cycle offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LeadershipCue {
    /// Cycle offset from the transition start.
    pub cycle_offset: u32,
    /// Cue meaning retained in scheduling evidence.
    pub kind: LeadershipCueKind,
}

/// Leadership role and cues for a coordinated transition.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LeadershipTransition {
    /// Logical role responsible for coordinating the change.
    pub logical_role: String,
    /// Required cue onsets.
    pub cues: Vec<LeadershipCue>,
    /// Ensemble capability required by structural validation.
    pub required_capability: String,
}

impl LeadershipTransition {
    /// Construct a nonempty leadership declaration.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid role or capability name, no cues, or
    /// duplicate cue offsets.
    pub fn new(
        logical_role: impl Into<String>,
        cues: impl Into<Vec<LeadershipCue>>,
        required_capability: impl Into<String>,
    ) -> Result<Self, StructuralTransitionError> {
        let logical_role = valid_name("leadership role", logical_role)?;
        let required_capability = valid_name("leadership capability", required_capability)?;
        let cues = cues.into();
        if cues.is_empty() {
            return Err(StructuralTransitionError::MissingLeadershipCue);
        }
        let unique = cues
            .iter()
            .map(|cue| cue.cycle_offset)
            .collect::<BTreeSet<_>>();
        if unique.len() != cues.len() {
            return Err(StructuralTransitionError::DuplicateLeadershipCue);
        }
        Ok(Self {
            logical_role,
            cues,
            required_capability,
        })
    }
}

/// Package and corpus provenance retained by transition evidence.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TransitionProvenance {
    /// Package that interprets the transition profile.
    pub package_id: String,
    /// Exact research or teaching corpus.
    pub corpus_id: String,
    /// Stable source keys supporting the bounded profile.
    pub source_keys: Vec<String>,
    /// Stable modeling-limit keys attached to every realization.
    pub modeling_limit_keys: Vec<String>,
}

impl TransitionProvenance {
    /// Construct provenance that cannot omit source or scope evidence.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid identities or empty source/limit lists.
    pub fn new(
        package_id: impl Into<String>,
        corpus_id: impl Into<String>,
        source_keys: impl Into<Vec<String>>,
        modeling_limit_keys: impl Into<Vec<String>>,
    ) -> Result<Self, StructuralTransitionError> {
        let package_id = valid_name("transition package", package_id)?;
        let corpus_id = valid_name("transition corpus", corpus_id)?;
        let source_keys = source_keys.into();
        let modeling_limit_keys = modeling_limit_keys.into();
        if source_keys.is_empty() {
            return Err(StructuralTransitionError::MissingSources);
        }
        if modeling_limit_keys.is_empty() {
            return Err(StructuralTransitionError::MissingModelingLimits);
        }
        Ok(Self {
            package_id,
            corpus_id,
            source_keys,
            modeling_limit_keys,
        })
    }
}

/// Complete coordinated structural transition.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StructuralTransition {
    /// Stable transition identity shared by every change and evidence record.
    pub identity: String,
    /// Zero-based cycle at which the transition begins.
    pub start_cycle: u32,
    /// Positive transition duration in complete cycles.
    pub duration_cycles: u32,
    /// Temporal-flow change.
    pub tempo: TempoFlow,
    /// Density and participation changes for logical roles.
    pub roles: Vec<RoleTransition>,
    /// Punctuation changes at transition completion.
    pub punctuation: Vec<PunctuationTransition>,
    /// Leadership cues coordinating the change.
    pub leadership: LeadershipTransition,
    /// Sources and scope retained by scheduling evidence.
    pub provenance: TransitionProvenance,
}

impl StructuralTransition {
    /// Construct and validate a coordinated transition.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid identity, zero duration, duplicate roles,
    /// out-of-span density stages or cues, or missing coordinated dimensions.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        identity: impl Into<String>,
        start_cycle: u32,
        duration_cycles: u32,
        tempo: TempoFlow,
        roles: impl Into<Vec<RoleTransition>>,
        punctuation: impl Into<Vec<PunctuationTransition>>,
        leadership: LeadershipTransition,
        provenance: TransitionProvenance,
    ) -> Result<Self, StructuralTransitionError> {
        let identity = valid_name("structural transition", identity)?;
        if duration_cycles == 0 {
            return Err(StructuralTransitionError::ZeroDuration);
        }
        let roles = roles.into();
        if roles.is_empty() {
            return Err(StructuralTransitionError::MissingRoleChanges);
        }
        let punctuation = punctuation.into();
        if punctuation.is_empty() {
            return Err(StructuralTransitionError::MissingPunctuationChange);
        }
        unique_names(
            "role transition",
            roles.iter().map(|role| role.logical_role.as_str()),
        )?;
        unique_names(
            "punctuation transition",
            punctuation
                .iter()
                .map(|change| change.logical_role.as_str()),
        )?;
        for role in &roles {
            if role
                .density_stages
                .iter()
                .any(|stage| stage.cycle_offset >= duration_cycles)
            {
                return Err(StructuralTransitionError::DensityStageOutsideSpan {
                    role: role.logical_role.clone(),
                    duration_cycles,
                });
            }
        }
        if leadership
            .cues
            .iter()
            .any(|cue| cue.cycle_offset > duration_cycles)
        {
            return Err(StructuralTransitionError::LeadershipCueOutsideSpan {
                role: leadership.logical_role.clone(),
                duration_cycles,
            });
        }
        Ok(Self {
            identity,
            start_cycle,
            duration_cycles,
            tempo,
            roles,
            punctuation,
            leadership,
            provenance,
        })
    }

    /// Logical roles that a composition must bind exactly once.
    #[must_use]
    pub fn required_roles(&self) -> BTreeSet<&str> {
        self.roles
            .iter()
            .map(|role| role.logical_role.as_str())
            .chain(
                self.punctuation
                    .iter()
                    .map(|change| change.logical_role.as_str()),
            )
            .chain(std::iter::once(self.leadership.logical_role.as_str()))
            .collect()
    }

    /// Transition start in the active cycle's tick coordinate.
    #[must_use]
    pub fn start_tick(&self, cycle: &CycleForm) -> Ticks {
        cycle
            .cycle_ticks()
            .saturating_mul(Ticks::from(self.start_cycle))
    }

    /// Transition completion in the active cycle's tick coordinate.
    #[must_use]
    pub fn end_tick(&self, cycle: &CycleForm) -> Ticks {
        self.start_tick(cycle).saturating_add(
            cycle
                .cycle_ticks()
                .saturating_mul(Ticks::from(self.duration_cycles)),
        )
    }
}

/// Evidence for one role changed by a structural transition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleTransitionEvidence {
    /// Shared transition identity.
    pub transition: String,
    /// Logical role in the profile.
    pub logical_role: String,
    /// Composition voice bound to the logical role.
    pub voice: String,
    /// Events before the coordinated change.
    pub events_before: usize,
    /// Events after the coordinated change.
    pub events_after: usize,
    /// Exact staged density arc.
    pub density_stages: Vec<DensityStage>,
    /// Participation behavior.
    pub disposition: RoleDisposition,
}

/// Scheduling evidence for every coordinated transition dimension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuralTransitionEvidence {
    /// Shared transition identity.
    pub transition: String,
    /// Start tick on the active pointed cycle.
    pub start_tick: Ticks,
    /// Completion tick on the active pointed cycle.
    pub end_tick: Ticks,
    /// Target tempo ratio.
    pub tempo_target: TransitionRatio,
    /// Tempo interpolation.
    pub tempo_curve: Ease,
    /// Evidence for density and role participation.
    pub roles: Vec<RoleTransitionEvidence>,
    /// Logical-to-composition role bindings.
    pub role_bindings: BTreeMap<String, String>,
    /// Punctuation behaviors applied at completion.
    pub punctuation: Vec<PunctuationTransition>,
    /// Leadership cues found in the bound leader pattern.
    pub leadership: LeadershipTransition,
    /// Package and corpus evidence preserved without rewriting.
    pub provenance: TransitionProvenance,
}

/// Apply all non-tempo dimensions of one transition to scheduled voices.
///
/// Tempo projection belongs to the scheduler's shared tempo timeline. This
/// function handles role density, participation, punctuation, and leadership
/// cue validation over the same pointed-cycle coordinates.
///
/// # Errors
///
/// Returns an error for missing, extra, duplicate, or unknown role bindings,
/// or when the bound leader pattern lacks a declared cue onset.
pub fn apply_structural_transition(
    voices: &mut BTreeMap<String, Pattern<MidiEvent>>,
    cycle: &CycleForm,
    transition: &StructuralTransition,
    bindings: BTreeMap<String, String>,
) -> Result<StructuralTransitionEvidence, StructuralTransitionError> {
    let required = transition.required_roles();
    for role in &required {
        if !bindings.contains_key(*role) {
            return Err(StructuralTransitionError::MissingRoleBinding {
                role: (*role).to_owned(),
            });
        }
    }
    if let Some(role) = bindings
        .keys()
        .find(|role| !required.contains(role.as_str()))
    {
        return Err(StructuralTransitionError::UnknownRoleBinding { role: role.clone() });
    }
    let physical = bindings.values().collect::<BTreeSet<_>>();
    if physical.len() != bindings.len() {
        return Err(StructuralTransitionError::DuplicateVoiceBinding);
    }
    for voice in bindings.values() {
        if !voices.contains_key(voice) {
            return Err(StructuralTransitionError::UnknownVoice {
                voice: voice.clone(),
            });
        }
    }

    let start_tick = transition.start_tick(cycle);
    let end_tick = transition.end_tick(cycle);
    let mut role_evidence = Vec::with_capacity(transition.roles.len());
    for role in &transition.roles {
        let voice = bindings
            .get(&role.logical_role)
            .expect("required role bindings were checked");
        let original = voices
            .get(voice)
            .expect("bound voice existence was checked")
            .clone();
        let changed = apply_role(&original, cycle, start_tick, end_tick, role);
        role_evidence.push(RoleTransitionEvidence {
            transition: transition.identity.clone(),
            logical_role: role.logical_role.clone(),
            voice: voice.clone(),
            events_before: original.len(),
            events_after: changed.len(),
            density_stages: role.density_stages.clone(),
            disposition: role.disposition,
        });
        voices.insert(voice.clone(), changed);
    }
    for punctuation in &transition.punctuation {
        let voice = bindings
            .get(&punctuation.logical_role)
            .expect("required punctuation binding was checked");
        let pattern = voices
            .get(voice)
            .expect("bound voice existence was checked")
            .clone();
        voices.insert(
            voice.clone(),
            apply_punctuation(&pattern, end_tick, punctuation.behavior),
        );
    }
    let leader_voice = bindings
        .get(&transition.leadership.logical_role)
        .expect("required leadership binding was checked");
    let leader = voices
        .get(leader_voice)
        .expect("bound voice existence was checked");
    for cue in &transition.leadership.cues {
        let tick = start_tick.saturating_add(
            cycle
                .cycle_ticks()
                .saturating_mul(Ticks::from(cue.cycle_offset)),
        );
        if !leader
            .events()
            .iter()
            .any(|event| event.start_tick() == tick)
        {
            return Err(StructuralTransitionError::MissingLeadershipOnset {
                role: transition.leadership.logical_role.clone(),
                voice: leader_voice.clone(),
                tick,
                cue: cue.kind,
            });
        }
    }
    Ok(StructuralTransitionEvidence {
        transition: transition.identity.clone(),
        start_tick,
        end_tick,
        tempo_target: transition.tempo.target,
        tempo_curve: transition.tempo.curve,
        roles: role_evidence,
        role_bindings: bindings,
        punctuation: transition.punctuation.clone(),
        leadership: transition.leadership.clone(),
        provenance: transition.provenance.clone(),
    })
}

fn apply_role(
    pattern: &Pattern<MidiEvent>,
    cycle: &CycleForm,
    start_tick: Ticks,
    end_tick: Ticks,
    role: &RoleTransition,
) -> Pattern<MidiEvent> {
    let mut result = match role.disposition {
        RoleDisposition::EnterAtStart => Pattern::empty(pattern.name.clone()),
        RoleDisposition::Continue | RoleDisposition::WithdrawAtEnd => {
            pattern.filter(|event| event.start_tick() < start_tick)
        }
    };
    for (index, stage) in role.density_stages.iter().enumerate() {
        let segment_start = start_tick.saturating_add(
            cycle
                .cycle_ticks()
                .saturating_mul(Ticks::from(stage.cycle_offset)),
        );
        let next_stage = role
            .density_stages
            .get(index + 1)
            .map_or(Ticks::MAX, |next| {
                start_tick.saturating_add(
                    cycle
                        .cycle_ticks()
                        .saturating_mul(Ticks::from(next.cycle_offset)),
                )
            });
        let segment_end = if role.disposition == RoleDisposition::WithdrawAtEnd {
            next_stage.min(end_tick)
        } else {
            next_stage
        };
        if segment_start >= segment_end {
            continue;
        }
        let realized = density_level(
            pattern,
            cycle,
            stage.level.numerator(),
            stage.level.denominator(),
            LevelMode::FixedCycle,
        )
        .filter(|event| segment_start <= event.start_tick() && event.start_tick() < segment_end);
        result = result.merge(&realized);
    }
    result
}

fn apply_punctuation(
    pattern: &Pattern<MidiEvent>,
    end_tick: Ticks,
    behavior: PunctuationBehavior,
) -> Pattern<MidiEvent> {
    match behavior {
        PunctuationBehavior::Retain => pattern.clone(),
        PunctuationBehavior::Emphasize(ratio) => pattern.map(|event| {
            if event.start_tick() < end_tick {
                event
            } else {
                let velocity = (f64::from(event.velocity()) * ratio.factor())
                    .round()
                    .clamp(1.0, 127.0) as u8;
                event.with_velocity(velocity)
            }
        }),
        PunctuationBehavior::Thin { every } if every > 0 => {
            let before = pattern
                .events()
                .iter()
                .copied()
                .filter(|event| event.start_tick() < end_tick);
            let after = pattern
                .events()
                .iter()
                .copied()
                .filter(|event| event.start_tick() >= end_tick)
                .step_by(every as usize);
            Pattern::from_events(before.chain(after), pattern.name.clone())
        }
        PunctuationBehavior::Thin { .. } | PunctuationBehavior::Suspend => {
            pattern.filter(|event| event.start_tick() < end_tick)
        }
    }
}

/// Registry marker `transition(:profile, :logical_role)`.
///
/// Pattern evaluation preserves the voice unchanged. The scheduler groups all
/// markers by profile, binds logical roles to voices, resolves the profile
/// through the open recipe registry, and applies the coordinated transition.
pub struct TransitionMarker;

impl PatternTransform for TransitionMarker {
    fn name(&self) -> &'static str {
        "transition"
    }

    fn apply(
        &self,
        pattern: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        context: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        if args.len() != 2 || symbol(&args[0]).is_none() || symbol(&args[1]).is_none() {
            return Err(PatternTransformError::BadArg {
                transform: self.name().into(),
                position: 0,
                message: "expected transition(:profile, :logical_role)".into(),
            });
        }
        Ok((pattern.clone(), context.span))
    }
}

fn symbol(argument: &PatternTransformArg) -> Option<&str> {
    match argument {
        PatternTransformArg::Symbol(value) | PatternTransformArg::Str(value) => Some(value),
        _ => None,
    }
}

fn unique_names<'a>(
    kind: &'static str,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<(), StructuralTransitionError> {
    let mut seen = BTreeSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(StructuralTransitionError::DuplicateName {
                kind,
                name: name.to_owned(),
            });
        }
    }
    Ok(())
}

fn valid_name(
    kind: &'static str,
    value: impl Into<String>,
) -> Result<String, StructuralTransitionError> {
    let value = value.into();
    if value.is_empty()
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        Err(StructuralTransitionError::InvalidName { kind, value })
    } else {
        Ok(value)
    }
}

const fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

/// Invalid structural-transition declaration or application.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StructuralTransitionError {
    /// A rational term was zero.
    #[error("transition ratio must be positive, got {numerator}/{denominator}")]
    InvalidRatio {
        /// Rejected numerator.
        numerator: u32,
        /// Rejected denominator.
        denominator: u32,
    },
    /// A stable name was empty or contained whitespace/control characters.
    #[error("invalid {kind} name `{value}`")]
    InvalidName {
        /// Name category.
        kind: &'static str,
        /// Rejected value.
        value: String,
    },
    /// A name was repeated in one transition.
    #[error("duplicate {kind} name `{name}`")]
    DuplicateName {
        /// Name category.
        kind: &'static str,
        /// Repeated name.
        name: String,
    },
    /// A transition had no positive span.
    #[error("structural transition duration must be positive")]
    ZeroDuration,
    /// No role behavior was coordinated.
    #[error("structural transition requires at least one role change")]
    MissingRoleChanges,
    /// No punctuation behavior was coordinated.
    #[error("structural transition requires at least one punctuation change")]
    MissingPunctuationChange,
    /// A role density arc was empty or began late.
    #[error("density arc for role `{role}` must begin at cycle offset zero")]
    DensityArcMustStartAtZero {
        /// Invalid role.
        role: String,
    },
    /// Density offsets were repeated or reversed.
    #[error("density arc offsets for role `{role}` must be strictly increasing")]
    DensityOffsetsNotIncreasing {
        /// Invalid role.
        role: String,
    },
    /// A density stage began outside the transition span.
    #[error("density stage for role `{role}` lies outside {duration_cycles} transition cycles")]
    DensityStageOutsideSpan {
        /// Invalid role.
        role: String,
        /// Declared transition duration.
        duration_cycles: u32,
    },
    /// Leadership declared no cue.
    #[error("structural transition requires at least one leadership cue")]
    MissingLeadershipCue,
    /// Leadership repeated a cue offset.
    #[error("leadership cue offsets must be unique")]
    DuplicateLeadershipCue,
    /// A leadership cue lay outside the transition span.
    #[error("leadership cue for role `{role}` lies outside {duration_cycles} transition cycles")]
    LeadershipCueOutsideSpan {
        /// Invalid role.
        role: String,
        /// Declared transition duration.
        duration_cycles: u32,
    },
    /// Provenance omitted sources.
    #[error("structural transition provenance requires at least one source")]
    MissingSources,
    /// Provenance omitted explicit modeling limits.
    #[error("structural transition provenance requires at least one modeling limit")]
    MissingModelingLimits,
    /// A required logical role had no composition binding.
    #[error("structural transition role `{role}` has no composition binding")]
    MissingRoleBinding {
        /// Missing logical role.
        role: String,
    },
    /// A composition bound a role absent from the profile.
    #[error("composition bound unknown structural transition role `{role}`")]
    UnknownRoleBinding {
        /// Unknown logical role.
        role: String,
    },
    /// Two logical roles were assigned to the same voice.
    #[error("structural transition logical roles require distinct voice bindings")]
    DuplicateVoiceBinding,
    /// A binding named no scheduled voice.
    #[error("structural transition bound unknown voice `{voice}`")]
    UnknownVoice {
        /// Missing voice.
        voice: String,
    },
    /// A leadership pattern lacked a required onset.
    #[error("leadership role `{role}` bound to `{voice}` lacks {cue:?} cue onset at tick {tick}")]
    MissingLeadershipOnset {
        /// Logical leader role.
        role: String,
        /// Bound composition voice.
        voice: String,
        /// Required onset tick.
        tick: Ticks,
        /// Missing cue meaning.
        cue: LeadershipCueKind,
    },
}

#[cfg(test)]
mod tests {
    use neume_core::StrokeClass;

    use super::*;

    fn cycle() -> CycleForm {
        CycleForm::new(120, vec![4], 0, vec![StrokeClass::Anchor]).unwrap()
    }

    fn transition() -> StructuralTransition {
        StructuralTransition::new(
            "example.transition",
            1,
            2,
            TempoFlow {
                target: TransitionRatio::new(3, 4).unwrap(),
                curve: Ease::EaseOut,
            },
            vec![
                RoleTransition::new(
                    "elaboration",
                    RoleDisposition::Continue,
                    vec![
                        DensityStage {
                            cycle_offset: 0,
                            level: TransitionRatio::new(3, 2).unwrap(),
                        },
                        DensityStage {
                            cycle_offset: 1,
                            level: TransitionRatio::new(2, 1).unwrap(),
                        },
                    ],
                )
                .unwrap(),
                RoleTransition::new(
                    "entering",
                    RoleDisposition::EnterAtStart,
                    vec![DensityStage {
                        cycle_offset: 0,
                        level: TransitionRatio::one(),
                    }],
                )
                .unwrap(),
            ],
            vec![PunctuationTransition {
                logical_role: "boundary".into(),
                behavior: PunctuationBehavior::Emphasize(TransitionRatio::new(6, 5).unwrap()),
            }],
            LeadershipTransition::new(
                "leader",
                [
                    LeadershipCue {
                        cycle_offset: 0,
                        kind: LeadershipCueKind::Initiate,
                    },
                    LeadershipCue {
                        cycle_offset: 2,
                        kind: LeadershipCueKind::Settle,
                    },
                ],
                "ensemble.transition.leadership",
            )
            .unwrap(),
            TransitionProvenance::new(
                "org.example.transition",
                "example.corpus.v1",
                vec!["source.one".into()],
                vec!["limit.one".into()],
            )
            .unwrap(),
        )
        .unwrap()
    }

    fn pattern(pitch: u8) -> Pattern<MidiEvent> {
        Pattern::from_events(
            (0..4).map(|cycle| MidiEvent::new(cycle * 480, 100, pitch, 80, 0).unwrap()),
            "role",
        )
    }

    #[test]
    fn one_identity_coordinates_density_entry_punctuation_and_leadership() {
        let mut voices = BTreeMap::from([
            ("dense".into(), pattern(60)),
            ("enter".into(), pattern(62)),
            ("gong".into(), pattern(36)),
            ("drum".into(), pattern(38)),
        ]);
        let evidence = apply_structural_transition(
            &mut voices,
            &cycle(),
            &transition(),
            BTreeMap::from([
                ("elaboration".into(), "dense".into()),
                ("entering".into(), "enter".into()),
                ("boundary".into(), "gong".into()),
                ("leader".into(), "drum".into()),
            ]),
        )
        .unwrap();
        assert_eq!(evidence.transition, "example.transition");
        assert_eq!(evidence.roles.len(), 2);
        assert!(voices["dense"].len() > 4);
        assert_eq!(
            voices["enter"].events()[0].start_tick(),
            transition().start_tick(&cycle())
        );
        assert!(
            voices["gong"]
                .events()
                .iter()
                .filter(|event| event.start_tick() >= evidence.end_tick)
                .all(|event| event.velocity() == 96)
        );
        assert_eq!(evidence.provenance.corpus_id, "example.corpus.v1");
    }

    #[test]
    fn missing_role_and_leadership_onset_are_rejected() {
        let mut voices = BTreeMap::from([
            ("dense".into(), pattern(60)),
            ("enter".into(), pattern(62)),
            ("gong".into(), pattern(36)),
            ("drum".into(), Pattern::empty("silent leader")),
        ]);
        let mut bindings = BTreeMap::from([
            ("elaboration".into(), "dense".into()),
            ("entering".into(), "enter".into()),
            ("boundary".into(), "gong".into()),
        ]);
        assert!(matches!(
            apply_structural_transition(&mut voices, &cycle(), &transition(), bindings.clone()),
            Err(StructuralTransitionError::MissingRoleBinding { role }) if role == "leader"
        ));
        bindings.insert("leader".into(), "drum".into());
        assert!(matches!(
            apply_structural_transition(&mut voices, &cycle(), &transition(), bindings),
            Err(StructuralTransitionError::MissingLeadershipOnset { .. })
        ));
    }
}
