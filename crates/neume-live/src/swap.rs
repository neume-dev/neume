//! Per-voice schedule deltas and quantized live-swap policy.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use neume_core::ticks::{BAR, Ticks};
use neume_core::{MidiEvent, Pattern};
use neume_dsl::Schedule;

use crate::{Clip, LaunchQuantize, Session};

/// The exact event change for one named voice.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceDelta {
    /// Events present before the edit but absent afterwards.
    pub removed: Pattern<MidiEvent>,
    /// Events absent before the edit but present afterwards.
    pub added: Pattern<MidiEvent>,
    before: Option<Pattern<MidiEvent>>,
    after: Option<Pattern<MidiEvent>>,
}

impl VoiceDelta {
    fn between(
        before: Option<&Pattern<MidiEvent>>,
        after: Option<&Pattern<MidiEvent>>,
    ) -> Option<Self> {
        if before == after {
            return None;
        }
        let removed = pattern_difference(before, after, "removed");
        let added = pattern_difference(after, before, "added");
        Some(Self {
            removed,
            added,
            before: before.cloned(),
            after: after.cloned(),
        })
    }

    /// Apply this delta to one voice pattern.
    #[must_use]
    pub fn apply(&self, pattern: Option<&Pattern<MidiEvent>>) -> Option<Pattern<MidiEvent>> {
        // Deltas produced by `diff` retain their exact endpoint. This
        // preserves empty voices and duplicate events, which cannot be
        // reconstructed unambiguously from a symmetric remainder alone.
        if self.before.as_ref() == pattern {
            return self.after.clone();
        }
        let Some(pattern) = pattern else {
            return self.after.clone();
        };
        Some(apply_event_remainder(pattern, &self.removed, &self.added))
    }

    fn invert(&self) -> Self {
        Self {
            removed: Pattern::from_events(self.added.events().iter().copied(), "removed"),
            added: Pattern::from_events(self.removed.events().iter().copied(), "added"),
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// A sparse schedule edit containing only voices whose patterns changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScheduleDelta {
    /// Per-voice changes, keyed by stable voice name.
    pub per_voice: BTreeMap<String, VoiceDelta>,
}

/// Compute the sparse event delta from `old` to `new`.
#[must_use]
pub fn diff(old: &Schedule, new: &Schedule) -> ScheduleDelta {
    let names: BTreeSet<&str> = old
        .voices
        .keys()
        .chain(new.voices.keys())
        .map(String::as_str)
        .collect();
    let per_voice = names
        .into_iter()
        .filter_map(|name| {
            VoiceDelta::between(old.voices.get(name), new.voices.get(name))
                .map(|delta| (name.to_owned(), delta))
        })
        .collect();
    ScheduleDelta { per_voice }
}

impl ScheduleDelta {
    /// Reverse this edit.
    #[must_use]
    pub fn invert(&self) -> Self {
        Self {
            per_voice: self
                .per_voice
                .iter()
                .map(|(name, delta)| (name.clone(), delta.invert()))
                .collect(),
        }
    }

    /// Compose `self` followed by `later`.
    ///
    /// The groupoid operation is defined for deltas whose intermediate
    /// schedule agrees. Callers obtain those naturally as
    /// `diff(a, b).compose(&diff(b, c))`.
    #[must_use]
    pub fn compose(&self, later: &Self) -> Self {
        let names: BTreeSet<&str> = self
            .per_voice
            .keys()
            .chain(later.per_voice.keys())
            .map(String::as_str)
            .collect();
        let mut per_voice = BTreeMap::new();
        for name in names {
            let early = self.per_voice.get(name);
            let late = later.per_voice.get(name);
            if let (Some(early), Some(late)) = (early, late) {
                debug_assert_eq!(
                    early.after, late.before,
                    "schedule deltas must share an intermediate voice"
                );
            }
            let before = early
                .and_then(|delta| delta.before.as_ref())
                .or_else(|| late.and_then(|delta| delta.before.as_ref()));
            let after = late
                .and_then(|delta| delta.after.as_ref())
                .or_else(|| early.and_then(|delta| delta.after.as_ref()));
            if let Some(delta) = VoiceDelta::between(before, after) {
                per_voice.insert(name.to_owned(), delta);
            }
        }
        Self { per_voice }
    }

    /// `true` when no voice changes.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.per_voice.is_empty()
    }

    /// Stable names of changed voices.
    pub fn changed_voices(&self) -> impl Iterator<Item = &str> {
        self.per_voice.keys().map(String::as_str)
    }

    /// Apply the delta to a schedule while preserving all non-voice fields.
    #[must_use]
    pub fn apply(&self, schedule: &Schedule) -> Schedule {
        let mut result = schedule.clone();
        for (name, delta) in &self.per_voice {
            match delta.apply(result.voices.get(name)) {
                Some(pattern) => {
                    result.voices.insert(name.clone(), pattern);
                }
                None => {
                    result.voices.remove(name);
                }
            }
        }
        result
    }

    /// Apply changed voice patterns to their matching live-session tracks.
    ///
    /// Mixer, routing, effect, plugin, and launcher state remain untouched.
    /// Returns the track indices whose MIDI clips changed.
    pub fn apply_to_session(&self, session: &mut Session) -> Vec<usize> {
        let mut changed = Vec::new();
        for (name, delta) in &self.per_voice {
            let Some((track_index, track)) = session
                .tracks
                .iter_mut()
                .enumerate()
                .find(|(_, track)| track.name == *name)
            else {
                continue;
            };
            let mut track_changed = false;
            for slot in &mut track.clip_slots {
                let Some(Clip::Midi {
                    pattern,
                    loop_ticks,
                    ..
                }) = slot
                else {
                    continue;
                };
                let Some(next) = delta.apply(Some(pattern)) else {
                    continue;
                };
                if *pattern == next {
                    continue;
                }
                *pattern = next;
                if loop_ticks.is_some() {
                    *loop_ticks = Some(ceil_bar(pattern.duration_ticks().max(BAR)));
                }
                track_changed = true;
            }
            if track_changed {
                changed.push(track_index);
            }
        }
        changed
    }

    /// Split this edit into an immediate velocity-ramped transition and
    /// the exact endpoint reached after `over` ticks.
    ///
    /// Events leaving the schedule fade down over their original start
    /// offsets while entering events fade up. The second delta restores
    /// the exact target pattern, so composition is lossless.
    #[must_use]
    pub fn crossfade_steps(&self, over: Ticks) -> (Self, Self) {
        if over <= 0 {
            return (self.clone(), Self::default());
        }

        let mut transition = BTreeMap::new();
        let mut finish = BTreeMap::new();
        for (name, delta) in &self.per_voice {
            let common = pattern_difference(delta.before.as_ref(), Some(&delta.removed), name);
            let fading_out = delta.removed.map(|event| {
                let progress = (event.start_tick() as f64 / over as f64).clamp(0.0, 1.0);
                event.with_velocity(
                    (f64::from(event.velocity()) * (1.0 - progress))
                        .round()
                        .clamp(1.0, 127.0) as u8,
                )
            });
            let fading_in = delta.added.map(|event| {
                let progress = (event.start_tick() as f64 / over as f64).clamp(0.0, 1.0);
                event.with_velocity(
                    (f64::from(event.velocity()) * progress)
                        .round()
                        .clamp(1.0, 127.0) as u8,
                )
            });
            let middle = common.merge(&fading_out).merge(&fading_in);

            if let Some(step) = VoiceDelta::between(delta.before.as_ref(), Some(&middle)) {
                transition.insert(name.clone(), step);
            }
            if let Some(step) = VoiceDelta::between(Some(&middle), delta.after.as_ref()) {
                finish.insert(name.clone(), step);
            }
        }

        (
            Self {
                per_voice: transition,
            },
            Self { per_voice: finish },
        )
    }
}

/// When a live edit becomes audible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapPolicy {
    /// Apply at the next audio block boundary.
    Cut,
    /// Apply on the next selected launch grid boundary.
    Boundary(LaunchQuantize),
    /// Begin immediately and reach the exact edited pattern after `over`
    /// ticks, with removed events fading down and added events fading up.
    Crossfade {
        /// Crossfade duration.
        over: Ticks,
    },
}

impl Default for SwapPolicy {
    fn default() -> Self {
        Self::Boundary(LaunchQuantize::Bar)
    }
}

/// Whether `new` differs from `old` only by applying `delta`.
///
/// This is the TUI's conservative gate: any structural, routing, automation,
/// effect, or plugin-facing difference keeps using the full-session load.
#[must_use]
pub fn session_matches_delta(old: &Session, new: &Session, delta: &ScheduleDelta) -> bool {
    let mut projected = old.clone();
    delta.apply_to_session(&mut projected);
    projected == *new
}

fn pattern_difference(
    left: Option<&Pattern<MidiEvent>>,
    right: Option<&Pattern<MidiEvent>>,
    name: &str,
) -> Pattern<MidiEvent> {
    let Some(left) = left else {
        return Pattern::empty(name);
    };
    let mut remaining: HashMap<MidiEvent, usize> = HashMap::new();
    if let Some(right) = right {
        for event in right.events() {
            *remaining.entry(*event).or_default() += 1;
        }
    }
    Pattern::from_events(
        left.events().iter().copied().filter(|event| {
            let Some(count) = remaining.get_mut(event) else {
                return true;
            };
            if *count == 0 {
                true
            } else {
                *count -= 1;
                false
            }
        }),
        name,
    )
}

fn apply_event_remainder(
    pattern: &Pattern<MidiEvent>,
    removed: &Pattern<MidiEvent>,
    added: &Pattern<MidiEvent>,
) -> Pattern<MidiEvent> {
    let kept = pattern_difference(Some(pattern), Some(removed), &pattern.name);
    kept.merge(added)
}

fn ceil_bar(ticks: Ticks) -> Ticks {
    ((ticks + BAR - 1) / BAR) * BAR
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_cat::theories::schedule_delta as theory;
    use neume_core::MidiEvent;
    use panproto_gat::{GatError, Model, ModelValue, check_model};
    use proptest::prelude::*;
    use std::sync::Arc;

    fn event(pitch: u8) -> MidiEvent {
        MidiEvent::new(i64::from(pitch % 4) * 120, 60, pitch, 100, 0).unwrap()
    }

    fn schedule(voices: &[(&str, &[u8])]) -> Schedule {
        let program = neume_dsl::parse("").expect("empty program parses");
        let mut schedule = neume_dsl::schedule(&program).expect("empty program schedules");
        for (name, pitches) in voices {
            schedule.voices.insert(
                (*name).to_owned(),
                Pattern::from_events(pitches.iter().copied().map(event), *name),
            );
        }
        schedule
    }

    #[test]
    fn diff_is_sparse_by_voice() {
        let old = schedule(&[("a", &[60]), ("b", &[61])]);
        let new = schedule(&[("a", &[60]), ("b", &[62])]);
        let delta = diff(&old, &new);
        assert_eq!(delta.changed_voices().collect::<Vec<_>>(), vec!["b"]);
        assert_eq!(delta.per_voice["b"].removed.events(), &[event(61)]);
        assert_eq!(delta.per_voice["b"].added.events(), &[event(62)]);
    }

    #[test]
    fn structural_voice_presence_round_trips() {
        let old = schedule(&[("a", &[60])]);
        let new = schedule(&[("b", &[61])]);
        let delta = diff(&old, &new);
        assert_eq!(delta.apply(&old), new);
        assert_eq!(delta.invert().apply(&new), old);
    }

    #[test]
    fn applying_one_voice_preserves_sibling_live_clips() {
        let old_program =
            neume_dsl::parse("voice a on default = \"60\"\nvoice b on default = \"62\"\n")
                .expect("old parses");
        let new_program =
            neume_dsl::parse("voice a on default = \"60\"\nvoice b on default = \"64\"\n")
                .expect("new parses");
        let old_schedule = neume_dsl::schedule(&old_program).expect("old schedules");
        let new_schedule = neume_dsl::schedule(&new_program).expect("new schedules");
        let delta = diff(&old_schedule, &new_schedule);
        let mut live = crate::from_program(&old_program, "old").expect("old session");
        let expected = crate::from_program(&new_program, "new").expect("new session");
        // Session names are host labels, not musical structure.
        live.name = expected.name.clone();
        let sibling_before = live.tracks[0].clip_slots.clone();

        let changed = delta.apply_to_session(&mut live);

        assert_eq!(changed, vec![1]);
        assert_eq!(live.tracks[0].clip_slots, sibling_before);
        assert_eq!(live, expected);
        assert!(session_matches_delta(
            &crate::from_program(&old_program, "same").unwrap(),
            &crate::from_program(&new_program, "same").unwrap(),
            &delta,
        ));
    }

    #[test]
    fn structural_session_edit_rejects_delta_path() {
        let old_program = neume_dsl::parse("voice a on default = \"60\"\n").unwrap();
        let new_program =
            neume_dsl::parse("voice a on default = \"60\"\nvoice b on default = \"62\"\n").unwrap();
        let old_schedule = neume_dsl::schedule(&old_program).unwrap();
        let new_schedule = neume_dsl::schedule(&new_program).unwrap();
        let delta = diff(&old_schedule, &new_schedule);
        let old_session = crate::from_program(&old_program, "same").unwrap();
        let new_session = crate::from_program(&new_program, "same").unwrap();
        assert!(!session_matches_delta(&old_session, &new_session, &delta));
    }

    #[test]
    fn crossfade_steps_ramp_velocities_then_reach_endpoint() {
        let old = schedule(&[("voice", &[60, 61])]);
        let new = schedule(&[("voice", &[62, 63])]);
        let delta = diff(&old, &new);

        let (transition, finish) = delta.crossfade_steps(480);
        let middle = transition.apply(&old);

        assert_ne!(middle, old);
        assert_ne!(middle, new);
        assert!(
            middle.voices["voice"]
                .events()
                .iter()
                .any(|event| event.velocity() < 100)
        );
        assert_eq!(finish.apply(&middle), new);
    }

    fn model_index(args: &[ModelValue], at: usize, operation: &str) -> Result<usize, GatError> {
        match args.get(at) {
            Some(ModelValue::Int(index)) if *index >= 0 => Ok(*index as usize),
            other => Err(GatError::ModelError(format!(
                "{operation}: expected non-negative index at {at}, got {other:?}"
            ))),
        }
    }

    #[test]
    fn finite_schedule_delta_model_passes_check_model() {
        let schedules = Arc::new(vec![
            schedule(&[("voice", &[])]),
            schedule(&[("voice", &[60])]),
            schedule(&[("voice", &[61])]),
            schedule(&[("voice", &[60, 61])]),
        ]);
        let mut unique_deltas = Vec::new();
        for old in schedules.iter() {
            for new in schedules.iter() {
                let delta = diff(old, new);
                if !unique_deltas.contains(&delta) {
                    unique_deltas.push(delta);
                }
            }
        }
        let deltas = Arc::new(unique_deltas);
        let mut model = Model::new("finite schedule deltas");
        model.add_sort(
            theory::SCHEDULE,
            (0..schedules.len())
                .map(|index| ModelValue::Int(index as i64))
                .collect(),
        );
        model.add_sort(
            theory::DELTA,
            (0..deltas.len())
                .map(|index| ModelValue::Int(index as i64))
                .collect(),
        );

        let diff_schedules = schedules.clone();
        let diff_deltas = deltas.clone();
        model.add_op(theory::DIFF, move |args| {
            let old = model_index(args, 0, theory::DIFF)?;
            let new = model_index(args, 1, theory::DIFF)?;
            let delta = diff(
                diff_schedules.get(old).ok_or_else(|| {
                    GatError::ModelError(format!("diff: schedule {old} out of range"))
                })?,
                diff_schedules.get(new).ok_or_else(|| {
                    GatError::ModelError(format!("diff: schedule {new} out of range"))
                })?,
            );
            let index = diff_deltas
                .iter()
                .position(|candidate| candidate == &delta)
                .ok_or_else(|| GatError::ModelError("diff result outside carrier".to_owned()))?;
            Ok(ModelValue::Int(index as i64))
        });

        let apply_schedules = schedules.clone();
        let apply_deltas = deltas.clone();
        model.add_op(theory::APPLY, move |args| {
            let delta = model_index(args, 0, theory::APPLY)?;
            let schedule = model_index(args, 1, theory::APPLY)?;
            let result = apply_deltas
                .get(delta)
                .ok_or_else(|| GatError::ModelError(format!("apply: delta {delta} out of range")))?
                .apply(apply_schedules.get(schedule).ok_or_else(|| {
                    GatError::ModelError(format!("apply: schedule {schedule} out of range"))
                })?);
            let index = apply_schedules
                .iter()
                .position(|candidate| candidate == &result)
                .ok_or_else(|| GatError::ModelError("apply result outside carrier".to_owned()))?;
            Ok(ModelValue::Int(index as i64))
        });

        let invert_deltas = deltas.clone();
        model.add_op(theory::INVERT, move |args| {
            let delta = model_index(args, 0, theory::INVERT)?;
            let result = invert_deltas
                .get(delta)
                .ok_or_else(|| GatError::ModelError(format!("invert: delta {delta} out of range")))?
                .invert();
            let index = invert_deltas
                .iter()
                .position(|candidate| candidate == &result)
                .ok_or_else(|| GatError::ModelError("inverse outside carrier".to_owned()))?;
            Ok(ModelValue::Int(index as i64))
        });

        let compose_deltas = deltas;
        model.add_op(theory::COMPOSE, move |args| {
            let early = model_index(args, 0, theory::COMPOSE)?;
            let late = model_index(args, 1, theory::COMPOSE)?;
            let result = compose_deltas
                .get(early)
                .ok_or_else(|| {
                    GatError::ModelError(format!("compose: delta {early} out of range"))
                })?
                .compose(compose_deltas.get(late).ok_or_else(|| {
                    GatError::ModelError(format!("compose: delta {late} out of range"))
                })?);
            let index = compose_deltas
                .iter()
                .position(|candidate| candidate == &result)
                .ok_or_else(|| GatError::ModelError("composition outside carrier".to_owned()))?;
            Ok(ModelValue::Int(index as i64))
        });

        let violations =
            check_model(&model, &theory::theory()).expect("schedule delta model evaluates");
        assert!(
            violations.is_empty(),
            "schedule delta law violations: {violations:?}"
        );
    }

    proptest! {
        #[test]
        fn groupoid_laws_hold(
            a in prop::collection::btree_set(48u8..72, 0..6),
            b in prop::collection::btree_set(48u8..72, 0..6),
            c in prop::collection::btree_set(48u8..72, 0..6),
        ) {
            let av: Vec<u8> = a.into_iter().collect();
            let bv: Vec<u8> = b.into_iter().collect();
            let cv: Vec<u8> = c.into_iter().collect();
            let sa = schedule(&[("voice", &av)]);
            let sb = schedule(&[("voice", &bv)]);
            let sc = schedule(&[("voice", &cv)]);
            let ab = diff(&sa, &sb);
            let bc = diff(&sb, &sc);

            prop_assert_eq!(ab.apply(&sa), sb.clone());
            prop_assert_eq!(ab.invert(), diff(&sb, &sa));
            prop_assert_eq!(ab.invert().apply(&sb), sa.clone());
            prop_assert_eq!(ab.compose(&bc), diff(&sa, &sc));
            prop_assert_eq!(ab.compose(&bc).apply(&sa), sc);
            prop_assert!(diff(&sa, &sa).is_identity());
        }
    }
}
