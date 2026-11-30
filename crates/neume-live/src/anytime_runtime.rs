//! Live-session ownership for audible anytime solver streams.
//!
//! The solver worker owns search and atomically publishes incumbents.
//! This adapter keeps its control handle beside the corresponding
//! [`StreamSource`], giving the live runtime one object to advance and
//! launcher-style control code one object to steer.

use std::fmt;

use neume_core::Ticks;
use neume_rt::{Engine, StreamSource};
use neume_solve::{AnytimeError, AnytimeHandle, Edit};

/// One solved voice registered in a live session.
pub struct AnytimeVoice {
    voice: String,
    handle: AnytimeHandle,
    source: StreamSource,
    commit_horizon: Ticks,
}

impl AnytimeVoice {
    /// Build the coalgebraic stream for `handle` and bind it to a runtime
    /// destination.
    pub fn new(
        voice: impl Into<String>,
        handle: AnytimeHandle,
        commit_horizon: Ticks,
        destination: &str,
    ) -> Result<Self, AnytimeError> {
        let voice = voice.into();
        let stream = handle.stream(commit_horizon)?;
        let source = StreamSource::from_time_pattern(&stream, destination)
            .expect("AnytimeHandle::stream always returns a stream pattern");
        Ok(Self {
            voice,
            handle,
            source,
            commit_horizon,
        })
    }

    /// Source-level voice name.
    #[must_use]
    pub fn voice(&self) -> &str {
        &self.voice
    }

    /// Cloneable worker control/observation handle.
    #[must_use]
    pub const fn handle(&self) -> &AnytimeHandle {
        &self.handle
    }

    /// Commit horizon used by the audible query.
    #[must_use]
    pub const fn commit_horizon(&self) -> Ticks {
        self.commit_horizon
    }

    /// Current stream cursor.
    #[must_use]
    pub const fn cursor(&self) -> Ticks {
        self.source.cursor()
    }

    /// Runtime destination receiving realized notes.
    #[must_use]
    pub fn destination(&self) -> &str {
        self.source.destination()
    }

    /// Advance the audible observation into the realtime engine feed.
    pub fn advance(&mut self, engine: &Engine, until: Ticks) -> usize {
        self.source.advance_into_engine(engine, until)
    }

    /// Seek from the current frozen prefix forward.
    ///
    /// The anytime freeze boundary is monotone, so moving behind it would
    /// imply revising material that has already become audible.
    pub fn seek(&mut self, to: Ticks) -> Result<(), AnytimeRuntimeError> {
        let frozen_up_to = self.handle.frozen_up_to();
        if to < frozen_up_to {
            return Err(AnytimeRuntimeError::BackwardSeek {
                voice: self.voice.clone(),
                requested: to,
                frozen_up_to,
            });
        }
        self.source.seek(to);
        Ok(())
    }
}

impl Clone for AnytimeVoice {
    fn clone(&self) -> Self {
        Self {
            voice: self.voice.clone(),
            handle: self.handle.clone(),
            source: self.source.clone(),
            commit_horizon: self.commit_horizon,
        }
    }
}

impl fmt::Debug for AnytimeVoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AnytimeVoice")
            .field("voice", &self.voice)
            .field("cursor", &self.source.cursor())
            .field("destination", &self.source.destination())
            .field("commit_horizon", &self.commit_horizon)
            .field("frozen_up_to", &self.handle.frozen_up_to())
            .finish_non_exhaustive()
    }
}

impl PartialEq for AnytimeVoice {
    fn eq(&self, other: &Self) -> bool {
        self.voice == other.voice
            && self.source.cursor() == other.source.cursor()
            && self.source.destination() == other.source.destination()
            && self.commit_horizon == other.commit_horizon
    }
}

/// Live adapter failures.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum AnytimeRuntimeError {
    /// No live solver was registered for the requested voice.
    #[error("voice `{0}` has no live anytime solver")]
    UnknownVoice(String),
    /// Solver construction, horizon, or worker-channel failure.
    #[error(transparent)]
    Solver(#[from] AnytimeError),
    /// A seek attempted to cross the immutable audible prefix.
    #[error(
        "cannot seek live solver `{voice}` backward to {requested}; \
         its immutable prefix ends at {frozen_up_to}"
    )]
    BackwardSeek {
        /// Solver voice.
        voice: String,
        /// Requested target tick.
        requested: Ticks,
        /// Monotone committed prefix boundary.
        frozen_up_to: Ticks,
    },
}

/// Register or replace one live solver in a session-owned collection.
pub(crate) fn register(
    voices: &mut Vec<AnytimeVoice>,
    voice: AnytimeVoice,
) -> Option<AnytimeVoice> {
    if let Some(index) = voices
        .iter()
        .position(|existing| existing.voice() == voice.voice())
    {
        Some(std::mem::replace(&mut voices[index], voice))
    } else {
        voices.push(voice);
        None
    }
}

/// Post an edit to one named solver at an already-resolved boundary.
pub(crate) fn edit_at(
    voices: &[AnytimeVoice],
    voice: &str,
    fire_at: Ticks,
    edit: Edit,
) -> Result<(), AnytimeRuntimeError> {
    voices
        .iter()
        .find(|candidate| candidate.voice() == voice)
        .ok_or_else(|| AnytimeRuntimeError::UnknownVoice(voice.to_owned()))?
        .handle()
        .edit_at(fire_at, edit)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use neume_core::{HarmonicContext, RhythmicContext, Ticks, ticks::BAR, ticks::QUARTER};
    use neume_engine::{SchedEvent, Transport};
    use neume_solve::{
        AnytimeSolver, FieldKind, PatternTemplate, ScoreCsp, SearchPlan, Slot, SlotValue, VarId,
        VarSpec, VoiceTemplate,
    };

    use super::*;
    use crate::{LaunchQuantize, Launcher, Session};

    struct Chromatic;

    impl HarmonicContext for Chromatic {
        fn name(&self) -> &'static str {
            "chromatic"
        }

        fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
            (0..12).collect()
        }

        fn root_at(&self, _tick: Ticks) -> u8 {
            0
        }
    }

    struct Grid;

    impl RhythmicContext for Grid {
        fn name(&self) -> &'static str {
            "quarter-grid"
        }

        fn strong_positions(&self, start: Ticks, end: Ticks) -> Vec<Ticks> {
            (start < end).then_some(start).into_iter().collect()
        }

        fn weak_positions(&self, _start: Ticks, _end: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, _tick: Ticks) -> f64 {
            1.0
        }
    }

    fn handle() -> AnytimeHandle {
        let template = PatternTemplate::new(
            "live",
            vec![VoiceTemplate::new(
                "alto",
                vec![Slot::new(
                    0,
                    SlotValue::Var(VarId(0)),
                    SlotValue::Fixed(0),
                    SlotValue::Fixed(100),
                )],
            )],
            vec![VarSpec::new(VarId(0), FieldKind::Pitch, [60])],
            vec![QUARTER],
        );
        let csp = ScoreCsp::from_template(&template, &Chromatic, &Grid).unwrap();
        AnytimeSolver::new(csp, SearchPlan::default(), Arc::new(Grid))
            .unwrap()
            .spawn()
    }

    fn wait_for_incumbent(handle: &AnytimeHandle) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while handle.incumbent().is_none() {
            assert!(
                Instant::now() < deadline,
                "anytime worker did not publish an incumbent"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn session_owns_and_advances_registered_solver_stream() {
        let handle = handle();
        wait_for_incumbent(&handle);
        let voice = AnytimeVoice::new("alto", handle, QUARTER, "synth:default").unwrap();
        let mut session = Session::new("live");
        assert!(session.register_anytime_solver(voice).is_none());
        assert_eq!(session.anytime_solvers.len(), 1);
        assert_eq!(
            session.anytime_solver("alto").unwrap().destination(),
            "synth:default"
        );

        let transport = Transport::new();
        transport.play();
        let engine = Engine::new(transport);
        assert_eq!(
            session.advance_anytime_solvers(&engine, QUARTER),
            1,
            "one incumbent note should be submitted in the first block"
        );
        let batch = engine.pump_block(48_000);
        assert!(
            batch
                .iter()
                .any(|event| matches!(event.event, SchedEvent::NoteOn { key: 60, .. }))
        );
        assert!(
            batch
                .iter()
                .any(|event| matches!(event.event, SchedEvent::NoteOff { key: 60, .. }))
        );
        assert_eq!(session.anytime_solver("alto").unwrap().cursor(), QUARTER);
    }

    #[test]
    fn launcher_stamps_solver_edits_at_the_launch_boundary() {
        let handle = handle();
        wait_for_incumbent(&handle);
        let mut session = Session::new("live");
        session.launch_quantize = LaunchQuantize::Bar;
        session.register_anytime_solver(
            AnytimeVoice::new("alto", handle, QUARTER, "synth:default").unwrap(),
        );

        let launcher = Launcher::new();
        let fire_at = launcher
            .edit_anytime_solver(&session, "alto", QUARTER / 2, Edit::Retarget(None))
            .unwrap();
        assert_eq!(fire_at, BAR);
    }

    #[test]
    fn solver_seek_cannot_cross_the_frozen_prefix() {
        let handle = handle();
        wait_for_incumbent(&handle);
        let mut voice = AnytimeVoice::new("alto", handle, QUARTER, "synth:default").unwrap();
        let transport = Transport::new();
        let engine = Engine::new(transport);
        assert_eq!(voice.advance(&engine, QUARTER), 1);
        assert!(voice.handle().frozen_up_to() >= QUARTER);

        assert!(matches!(
            voice.seek(0),
            Err(AnytimeRuntimeError::BackwardSeek { .. })
        ));
    }
}
