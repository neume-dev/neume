//! Target-specific directional route realization.

use neume_core::MidiEvent;
use neume_ornament::OrnamentRegistry;
use neume_synth::TuningTable;

use crate::{DirectionalFramework, FrameworkError, MelodicDirection, MelodicRoute, MovementKind};

/// Explicit policy for a target that cannot carry continuous pitch gestures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalGesturePolicy {
    /// Reject any route whose gesture meaning requires continuous pitch.
    RejectContinuous,
    /// Retain gesture evidence but approximate it with its authored discrete
    /// positions.
    DiscretePositions,
}

impl ModalGesturePolicy {
    /// Stable policy name retained in realization evidence.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RejectContinuous => "reject_continuous",
            Self::DiscretePositions => "discrete_positions",
        }
    }
}

/// One realized event plus the high-level modal identity that produced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModalMidiEvent {
    /// Concrete target event.
    pub event: MidiEvent,
    /// Route movement index.
    pub movement_index: usize,
    /// Position index inside the movement.
    pub position_index: usize,
    /// Authored ambient tuning degree.
    pub degree: u32,
    /// Authored signed register.
    pub register: i16,
    /// Stable framework identity.
    pub framework: String,
    /// Stable composer-authored movement label.
    pub movement_label: String,
    /// Movement function such as `approach`, `gesture`, or `cadence`.
    pub movement_kind: &'static str,
    /// Named pole, gesture, or cadence when present.
    pub movement_reference: Option<String>,
    /// Declared direction when present.
    pub direction: Option<MelodicDirection>,
    /// Named register constraint.
    pub register_band: Option<String>,
    /// Number of continuous pitch gestures produced by the ornament registry
    /// before the selected fixed target applied its approximation policy.
    pub continuous_gestures: usize,
    /// Named target approximation policy.
    pub gesture_policy: ModalGesturePolicy,
}

/// Checked realization plan binding one framework and route to a target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModalRealizationPlan {
    framework: DirectionalFramework<22>,
    route: MelodicRoute,
    base_midi: u8,
    step_ticks: i64,
    velocity: u8,
    gesture_policy: ModalGesturePolicy,
}

impl ModalRealizationPlan {
    /// Construct a checked pedagogical 22-step directional route plan.
    pub fn new(
        framework: DirectionalFramework<22>,
        route: MelodicRoute,
        base_midi: u8,
        step_ticks: i64,
        velocity: u8,
        gesture_policy: ModalGesturePolicy,
    ) -> Result<Self, ModalRealizationError> {
        let diagnostics = framework.diagnose(&route);
        if !diagnostics.is_empty() {
            return Err(ModalRealizationError::InvalidRoute(
                diagnostics
                    .iter()
                    .map(crate::RouteDiagnostic::code)
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }
        if step_ticks <= 0 || velocity == 0 || velocity > 127 {
            return Err(ModalRealizationError::InvalidTarget);
        }
        if gesture_policy == ModalGesturePolicy::RejectContinuous
            && route.movements.iter().any(|movement| {
                matches!(
                    movement.kind,
                    MovementKind::Gesture { .. } | MovementKind::Cadence { .. }
                )
            })
        {
            return Err(ModalRealizationError::UnsupportedContinuousGesture);
        }
        Ok(Self {
            framework,
            route,
            base_midi,
            step_ticks,
            velocity,
            gesture_policy,
        })
    }

    /// Framework retained by the plan.
    #[must_use]
    pub const fn framework(&self) -> &DirectionalFramework<22> {
        &self.framework
    }

    /// Route retained by the plan.
    #[must_use]
    pub const fn route(&self) -> &MelodicRoute {
        &self.route
    }

    /// MIDI reference corresponding to degree zero in register zero.
    #[must_use]
    pub const fn base_midi(&self) -> u8 {
        self.base_midi
    }

    /// Duration and spacing of each authored position.
    #[must_use]
    pub const fn step_ticks(&self) -> i64 {
        self.step_ticks
    }

    /// Target velocity.
    #[must_use]
    pub const fn velocity(&self) -> u8 {
        self.velocity
    }

    /// Explicit gesture fallback policy.
    #[must_use]
    pub const fn gesture_policy(&self) -> ModalGesturePolicy {
        self.gesture_policy
    }

    /// Realize the route as fixed MIDI while retaining all modal evidence.
    pub fn realize_midi(&self) -> Result<Vec<ModalMidiEvent>, ModalRealizationError> {
        let tuning = TuningTable::edo(22);
        let ornaments = OrnamentRegistry::with_builtins();
        let mut tick = 0_i64;
        let mut realized = Vec::new();
        for (movement_index, movement) in self.route.movements.iter().enumerate() {
            let (movement_kind, movement_reference, direction) = movement_identity(&movement.kind);
            for (position_index, position) in movement.positions.iter().copied().enumerate() {
                let pitch =
                    approximate_position(self.base_midi, position.degree, position.register)?;
                let event = MidiEvent::new(tick, self.step_ticks, pitch, self.velocity, 0)
                    .map_err(|_| ModalRealizationError::InvalidTarget)?;
                let continuous_gestures = if matches!(
                    movement.kind,
                    MovementKind::Gesture { .. } | MovementKind::Cadence { .. }
                ) {
                    ornaments
                        .realize("meend", &event, &[("depth".to_owned(), 1.0)], &tuning, 480)
                        .map_or(0, |gesture| gesture.pitch_gestures.len())
                } else {
                    0
                };
                realized.push(ModalMidiEvent {
                    event,
                    movement_index,
                    position_index,
                    degree: position.degree,
                    register: position.register,
                    framework: self.framework.name().to_owned(),
                    movement_label: movement.label.clone(),
                    movement_kind,
                    movement_reference: movement_reference.map(str::to_owned),
                    direction,
                    register_band: movement.register_band.clone(),
                    continuous_gestures,
                    gesture_policy: self.gesture_policy,
                });
                tick = tick
                    .checked_add(self.step_ticks)
                    .ok_or(ModalRealizationError::TimingOverflow)?;
            }
        }
        Ok(realized)
    }
}

fn movement_identity(
    kind: &MovementKind,
) -> (&'static str, Option<&str>, Option<MelodicDirection>) {
    match kind {
        MovementKind::Establish { pole } => ("establish", Some(pole), None),
        MovementKind::Approach { pole } => ("approach", Some(pole), None),
        MovementKind::Dwell { pole } => ("dwell", Some(pole), None),
        MovementKind::Traverse { direction } => ("traverse", None, Some(*direction)),
        MovementKind::Gesture { gesture } => ("gesture", Some(gesture), None),
        MovementKind::Cadence { cadence } => ("cadence", Some(cadence), None),
    }
}

fn approximate_position(
    base_midi: u8,
    degree: u32,
    register: i16,
) -> Result<u8, ModalRealizationError> {
    let semitones = i64::from(register) * 12 + (i64::from(degree) * 12 + 11) / 22;
    let pitch = i64::from(base_midi)
        .checked_add(semitones)
        .ok_or(ModalRealizationError::PitchOutsideMidi)?;
    u8::try_from(pitch)
        .ok()
        .filter(|pitch| *pitch <= 127)
        .ok_or(ModalRealizationError::PitchOutsideMidi)
}

/// Target-specific route realization failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModalRealizationError {
    /// Framework diagnostics rejected the route.
    #[error("directional route is invalid: {0}")]
    InvalidRoute(String),
    /// Target timing, velocity, or base pitch was invalid.
    #[error("modal MIDI target is invalid")]
    InvalidTarget,
    /// A continuous gesture reached a target with no selected fallback.
    #[error(
        "target cannot carry continuous modal gestures; select the `discrete_positions` approximation policy"
    )]
    UnsupportedContinuousGesture,
    /// One register-aware position did not fit MIDI.
    #[error("register-aware modal position is outside MIDI")]
    PitchOutsideMidi,
    /// Sequential target timing overflowed.
    #[error("modal target timing overflow")]
    TimingOverflow,
    /// Framework construction failed.
    #[error(transparent)]
    Framework(#[from] FrameworkError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pedagogical_yaman, pedagogical_yaman_opening};

    #[test]
    fn fixed_target_requires_explicit_gesture_approximation() {
        let framework = pedagogical_yaman().unwrap();
        let route = pedagogical_yaman_opening().unwrap();
        assert_eq!(
            ModalRealizationPlan::new(
                framework.clone(),
                route.clone(),
                60,
                360,
                84,
                ModalGesturePolicy::RejectContinuous,
            ),
            Err(ModalRealizationError::UnsupportedContinuousGesture)
        );
        let events = ModalRealizationPlan::new(
            framework,
            route,
            60,
            360,
            84,
            ModalGesturePolicy::DiscretePositions,
        )
        .unwrap()
        .realize_midi()
        .unwrap();
        assert_eq!(events.len(), 16);
        assert!(events.iter().any(|event| event.continuous_gestures > 0));
        assert_eq!(events.last().unwrap().movement_kind, "cadence");
        assert_eq!(events.last().unwrap().degree, 0);
    }
}
