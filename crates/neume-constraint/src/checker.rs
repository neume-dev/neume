//! Deterministic sliding-window rule evaluation.

use std::collections::BTreeMap;

use neume_cat::Gis;
use neume_cat::instances::n_edo::PitchClassN;
use neume_core::{MidiEvent, Pattern};
use neume_features::{Metric, MetricKind, PitchAlignment};

use crate::model::{Rule, RuleSet, Simultaneity, Violation, ViolationKind, VoiceId};
use crate::sweep::{Frame, frames};

impl RuleSet {
    /// Check this rule set in 12-EDO.
    #[must_use]
    pub fn check(&self, voices: &BTreeMap<String, Pattern<MidiEvent>>) -> Vec<Violation> {
        check(voices, self)
    }

    /// Check this rule set in a certified `PitchClassN<N>` carrier.
    #[must_use]
    pub fn check_in_edo<const N: u32>(
        &self,
        voices: &BTreeMap<String, Pattern<MidiEvent>>,
    ) -> Vec<Violation> {
        check_in_edo::<N>(voices, self)
    }
}

/// Check a rule set in the default MIDI pitch-class carrier, 12-EDO.
#[must_use]
pub fn check(voices: &BTreeMap<String, Pattern<MidiEvent>>, rule_set: &RuleSet) -> Vec<Violation> {
    check_in_edo::<12>(voices, rule_set)
}

/// Check a rule set in a certified `PitchClassN<N>` carrier.
///
/// The MIDI pitches remain concrete semitone values for melodic range and
/// displacement rules. `N` controls pitch-class interval relations.
#[must_use]
pub fn check_in_edo<const N: u32>(
    voices: &BTreeMap<String, Pattern<MidiEvent>>,
    rule_set: &RuleSet,
) -> Vec<Violation> {
    assert!(N > 0, "constraint pitch-class carrier cannot be empty");
    let frames = frames(voices);
    let mut violations = Vec::new();

    for (rule_index, rule) in rule_set.rules.iter().enumerate() {
        match rule {
            Rule::ForbidParallel { interval_pc } => {
                check_parallel::<N>(&frames, rule_set, rule_index, *interval_pc, &mut violations);
            }
            Rule::ForbidHidden { interval_pc } => {
                check_hidden::<N>(&frames, rule_set, rule_index, *interval_pc, &mut violations);
            }
            Rule::MaxLeap {
                semitones,
                then_contrary,
            } => {
                check_leaps(
                    voices,
                    rule_set,
                    rule_index,
                    *semitones,
                    *then_contrary,
                    &mut violations,
                );
            }
            Rule::VoiceRange { voice, lo, hi } => {
                check_range(
                    voices,
                    rule_set,
                    rule_index,
                    voice,
                    *lo,
                    *hi,
                    &mut violations,
                );
            }
            Rule::MaxSpacing { semitones } => {
                check_spacing(&frames, rule_set, rule_index, *semitones, &mut violations);
            }
            Rule::MaxDisplacement { metric, bound } => {
                check_displacement(
                    &frames,
                    rule_set,
                    rule_index,
                    metric,
                    *bound,
                    &mut violations,
                );
            }
            Rule::ForbidCrossing => {
                check_crossing(&frames, rule_set, rule_index, &mut violations);
            }
            Rule::ForbidSimultaneousOnsets { voices } => {
                check_onsets(&frames, rule_set, rule_index, voices, &mut violations);
            }
            Rule::DissonancePreparation { window } => {
                check_preparation::<N>(&frames, rule_set, rule_index, *window, &mut violations);
            }
        }
    }

    violations.sort_by(|left, right| {
        left.tick
            .cmp(&right.tick)
            .then(left.rule_index.cmp(&right.rule_index))
            .then(left.voices.cmp(&right.voices))
    });
    violations
}

/// Classify two voices' motion using the existing interaction vocabulary.
///
/// Each tuple contains the two pitches in stable voice order. Static motion
/// is classified as oblique because no dedicated static variant exists in
/// [`PitchAlignment`].
#[must_use]
pub fn classify_motion(previous: (u8, u8), current: (u8, u8)) -> PitchAlignment {
    let first = i16::from(current.0) - i16::from(previous.0);
    let second = i16::from(current.1) - i16::from(previous.1);
    if first == 0 || second == 0 {
        PitchAlignment::Oblique
    } else if first.signum() != second.signum() {
        PitchAlignment::Contrary
    } else if (i16::from(previous.1) - i16::from(previous.0)).unsigned_abs()
        == (i16::from(current.1) - i16::from(current.0)).unsigned_abs()
    {
        PitchAlignment::Parallel
    } else {
        PitchAlignment::Similar
    }
}

/// Compute whole-sonority displacement using a `neume-features` metric.
///
/// L1, L2, and L-infinity operate on pitches of voices present in both
/// simultaneities. Edit uses unit-cost Levenshtein distance over canonical
/// pitch sequences. Common-tone distance counts unmatched pitches. Discrete
/// is zero only for identical pitch sequences. `None` and `Free` carry no
/// operational distance and return zero. `User` uses L2 as the conservative
/// built-in adapter until a host supplies a named metric implementation.
#[must_use]
pub fn metric_displacement(
    metric: &Metric,
    previous: &Simultaneity,
    current: &Simultaneity,
) -> f64 {
    let previous_map = representatives(previous);
    let current_map = representatives(current);
    let deltas: Vec<f64> = previous_map
        .iter()
        .filter_map(|(voice, pitch)| {
            current_map.get(voice).map(|current_pitch| {
                f64::from((i16::from(*current_pitch) - i16::from(*pitch)).abs())
            })
        })
        .collect();

    match metric.kind {
        MetricKind::None | MetricKind::Free => 0.0,
        MetricKind::L1 => deltas.iter().sum(),
        MetricKind::L2 | MetricKind::User => {
            deltas.iter().map(|delta| delta * delta).sum::<f64>().sqrt()
        }
        MetricKind::LInfty => deltas.into_iter().fold(0.0, f64::max),
        MetricKind::Edit => levenshtein(&pitch_sequence(previous), &pitch_sequence(current)) as f64,
        MetricKind::Discrete => {
            if pitch_sequence(previous) == pitch_sequence(current) {
                0.0
            } else {
                1.0
            }
        }
        MetricKind::CommonTone => {
            common_tone_distance(&pitch_sequence(previous), &pitch_sequence(current)) as f64
        }
    }
}

fn check_parallel<const N: u32>(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    interval_pc: u8,
    violations: &mut Vec<Violation>,
) {
    for window in frames.windows(2) {
        let previous = representatives(&window[0].simultaneity);
        let current = representatives(&window[1].simultaneity);
        for (first, second) in shared_pairs(&previous, &current) {
            let old = (previous[&first], previous[&second]);
            let new = (current[&first], current[&second]);
            if vertical_interval::<N>(old.0, old.1) == u32::from(interval_pc) % N
                && vertical_interval::<N>(new.0, new.1) == u32::from(interval_pc) % N
                && classify_motion(old, new) == PitchAlignment::Parallel
            {
                push(
                    violations,
                    rule_set,
                    rule_index,
                    window[1].simultaneity.tick,
                    vec![first, second],
                    ViolationKind::Parallel {
                        interval_pc,
                        motion: PitchAlignment::Parallel,
                    },
                );
            }
        }
    }
}

fn check_hidden<const N: u32>(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    interval_pc: u8,
    violations: &mut Vec<Violation>,
) {
    for window in frames.windows(2) {
        let previous = representatives(&window[0].simultaneity);
        let current = representatives(&window[1].simultaneity);
        for (first, second) in shared_pairs(&previous, &current) {
            let old = (previous[&first], previous[&second]);
            let new = (current[&first], current[&second]);
            let target = u32::from(interval_pc) % N;
            let motion = classify_motion(old, new);
            let upper_voice = if new.0 >= new.1 { &first } else { &second };
            let upper_leap =
                (i16::from(current[upper_voice]) - i16::from(previous[upper_voice])).unsigned_abs();
            if vertical_interval::<N>(old.0, old.1) != target
                && vertical_interval::<N>(new.0, new.1) == target
                && motion == PitchAlignment::Similar
                && upper_leap > 2
            {
                push(
                    violations,
                    rule_set,
                    rule_index,
                    window[1].simultaneity.tick,
                    vec![first, second],
                    ViolationKind::Hidden {
                        interval_pc,
                        motion,
                    },
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn check_leaps(
    voices: &BTreeMap<String, Pattern<MidiEvent>>,
    rule_set: &RuleSet,
    rule_index: usize,
    max: u8,
    then_contrary: bool,
    violations: &mut Vec<Violation>,
) {
    for (name, pattern) in voices {
        for (index, pair) in pattern.events().windows(2).enumerate() {
            let leap = i16::from(pair[1].pitch()) - i16::from(pair[0].pitch());
            if leap.unsigned_abs() <= u16::from(max) {
                continue;
            }
            let resolved = if then_contrary {
                pattern.events().get(index + 2).is_some_and(|next| {
                    let resolution = i16::from(next.pitch()) - i16::from(pair[1].pitch());
                    resolution != 0
                        && resolution.signum() != leap.signum()
                        && resolution.unsigned_abs() <= 2
                })
            } else {
                false
            };
            if !then_contrary || !resolved {
                push(
                    violations,
                    rule_set,
                    rule_index,
                    pair[1].start_tick(),
                    vec![VoiceId::new(name)],
                    ViolationKind::Leap {
                        semitones: leap,
                        resolution_required: then_contrary,
                    },
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn check_range(
    voices: &BTreeMap<String, Pattern<MidiEvent>>,
    rule_set: &RuleSet,
    rule_index: usize,
    voice: &VoiceId,
    lo: u8,
    hi: u8,
    violations: &mut Vec<Violation>,
) {
    let Some(pattern) = voices.get(voice.as_str()) else {
        return;
    };
    for event in pattern.events() {
        if event.pitch() < lo || event.pitch() > hi {
            push(
                violations,
                rule_set,
                rule_index,
                event.start_tick(),
                vec![voice.clone()],
                ViolationKind::Range {
                    pitch: event.pitch(),
                    lo,
                    hi,
                },
            );
        }
    }
}

fn check_spacing(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    max: u8,
    violations: &mut Vec<Violation>,
) {
    for frame in frames {
        let mut notes = frame.simultaneity.notes.clone();
        notes.sort_by_key(|(voice, pitch)| (*pitch, voice.clone()));
        for pair in notes.windows(2) {
            let gap = pair[1].1.saturating_sub(pair[0].1);
            if gap > max {
                let mut voices = vec![pair[0].0.clone(), pair[1].0.clone()];
                voices.sort();
                push(
                    violations,
                    rule_set,
                    rule_index,
                    frame.simultaneity.tick,
                    voices,
                    ViolationKind::Spacing {
                        semitones: gap,
                        max,
                    },
                );
            }
        }
    }
}

fn check_displacement(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    metric: &Metric,
    bound: f64,
    violations: &mut Vec<Violation>,
) {
    for window in frames.windows(2) {
        let distance =
            metric_displacement(metric, &window[0].simultaneity, &window[1].simultaneity);
        if distance > bound {
            let previous = representatives(&window[0].simultaneity);
            let current = representatives(&window[1].simultaneity);
            let voices = previous
                .keys()
                .filter(|voice| current.contains_key(*voice))
                .cloned()
                .collect();
            push(
                violations,
                rule_set,
                rule_index,
                window[1].simultaneity.tick,
                voices,
                ViolationKind::Displacement {
                    distance,
                    bound,
                    metric: metric.clone(),
                },
            );
        }
    }
}

fn check_crossing(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    violations: &mut Vec<Violation>,
) {
    let mut established = BTreeMap::<(VoiceId, VoiceId), i16>::new();
    for frame in frames {
        let notes = representatives(&frame.simultaneity);
        for (first, second) in all_pairs(&notes) {
            let ordering = (i16::from(notes[&second]) - i16::from(notes[&first])).signum();
            if ordering == 0 {
                continue;
            }
            let baseline = established
                .entry((first.clone(), second.clone()))
                .or_insert(ordering);
            if *baseline != ordering {
                push(
                    violations,
                    rule_set,
                    rule_index,
                    frame.simultaneity.tick,
                    vec![first, second],
                    ViolationKind::Crossing,
                );
            }
        }
    }
}

fn check_onsets(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    voices: &(VoiceId, VoiceId),
    violations: &mut Vec<Violation>,
) {
    for frame in frames {
        if frame.onsets.contains(&voices.0) && frame.onsets.contains(&voices.1) {
            let mut pair = vec![voices.0.clone(), voices.1.clone()];
            pair.sort();
            push(
                violations,
                rule_set,
                rule_index,
                frame.simultaneity.tick,
                pair,
                ViolationKind::SimultaneousOnsets,
            );
        }
    }
}

fn check_preparation<const N: u32>(
    frames: &[Frame],
    rule_set: &RuleSet,
    rule_index: usize,
    window: u8,
    violations: &mut Vec<Violation>,
) {
    if window == 0 {
        return;
    }
    for (index, frame) in frames.iter().enumerate() {
        let current = representatives(&frame.simultaneity);
        for (first, second) in all_pairs(&current) {
            let interval = vertical_interval::<N>(current[&first], current[&second]);
            if is_consonant::<N>(interval) {
                continue;
            }
            let start = index.saturating_sub(usize::from(window));
            let prepared = frames[start..index].iter().rev().any(|previous_frame| {
                let previous = representatives(&previous_frame.simultaneity);
                previous
                    .get(&first)
                    .is_some_and(|pitch| *pitch == current[&first])
                    || previous
                        .get(&second)
                        .is_some_and(|pitch| *pitch == current[&second])
            });
            if !prepared {
                push(
                    violations,
                    rule_set,
                    rule_index,
                    frame.simultaneity.tick,
                    vec![first, second],
                    ViolationKind::UnpreparedDissonance {
                        interval_pc: interval as u8,
                        window,
                    },
                );
            }
        }
    }
}

fn push(
    violations: &mut Vec<Violation>,
    rule_set: &RuleSet,
    rule_index: usize,
    tick: i64,
    voices: Vec<VoiceId>,
    kind: ViolationKind,
) {
    violations.push(Violation {
        rule_set: rule_set.name.clone(),
        rule_index,
        tick,
        voices,
        kind,
    });
}

fn representatives(simultaneity: &Simultaneity) -> BTreeMap<VoiceId, u8> {
    let mut notes = BTreeMap::<VoiceId, u8>::new();
    for (voice, pitch) in &simultaneity.notes {
        notes
            .entry(voice.clone())
            .and_modify(|current| *current = (*current).max(*pitch))
            .or_insert(*pitch);
    }
    notes
}

fn all_pairs(notes: &BTreeMap<VoiceId, u8>) -> Vec<(VoiceId, VoiceId)> {
    let voices: Vec<VoiceId> = notes.keys().cloned().collect();
    let mut pairs = Vec::new();
    for (index, first) in voices.iter().enumerate() {
        for second in &voices[index + 1..] {
            pairs.push((first.clone(), second.clone()));
        }
    }
    pairs
}

fn shared_pairs(
    previous: &BTreeMap<VoiceId, u8>,
    current: &BTreeMap<VoiceId, u8>,
) -> Vec<(VoiceId, VoiceId)> {
    let shared: BTreeMap<VoiceId, u8> = previous
        .iter()
        .filter(|(voice, _)| current.contains_key(*voice))
        .map(|(voice, pitch)| (voice.clone(), *pitch))
        .collect();
    all_pairs(&shared)
}

fn vertical_interval<const N: u32>(first: u8, second: u8) -> u32 {
    let lower = first.min(second);
    let upper = first.max(second);
    let lower = PitchClassN::<N>::new(u32::from(lower));
    let upper = PitchClassN::<N>::new(u32::from(upper));
    PitchClassN::<N>::interval(&lower, &upper).value()
}

fn is_consonant<const N: u32>(interval: u32) -> bool {
    [0_u32, 3, 4, 7, 8, 9]
        .into_iter()
        .map(|pc| ((pc * N) + 6) / 12 % N)
        .any(|pc| pc == interval)
}

fn pitch_sequence(simultaneity: &Simultaneity) -> Vec<u8> {
    simultaneity.notes.iter().map(|(_, pitch)| *pitch).collect()
}

fn levenshtein(left: &[u8], right: &[u8]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (left_index, left_pitch) in left.iter().enumerate() {
        let mut current = vec![left_index + 1; right.len() + 1];
        for (right_index, right_pitch) in right.iter().enumerate() {
            let substitution = previous[right_index] + usize::from(left_pitch != right_pitch);
            let insertion = current[right_index] + 1;
            let deletion = previous[right_index + 1] + 1;
            current[right_index + 1] = substitution.min(insertion).min(deletion);
        }
        previous = current;
    }
    previous[right.len()]
}

fn common_tone_distance(left: &[u8], right: &[u8]) -> usize {
    let mut remaining = right.to_vec();
    let mut common = 0;
    for pitch in left {
        if let Some(index) = remaining.iter().position(|other| other == pitch) {
            common += 1;
            remaining.remove(index);
        }
    }
    left.len().max(right.len()).saturating_sub(common)
}

#[cfg(test)]
mod tests {
    use neume_core::Ticks;

    use super::*;

    fn event(tick: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 120, pitch, 100, 0).unwrap()
    }

    fn voices(
        first: &[(Ticks, u8)],
        second: &[(Ticks, u8)],
    ) -> BTreeMap<String, Pattern<MidiEvent>> {
        BTreeMap::from([
            (
                "lower".into(),
                Pattern::from_events(
                    first.iter().map(|(tick, pitch)| event(*tick, *pitch)),
                    "lower",
                ),
            ),
            (
                "upper".into(),
                Pattern::from_events(
                    second.iter().map(|(tick, pitch)| event(*tick, *pitch)),
                    "upper",
                ),
            ),
        ])
    }

    fn one(rule: Rule) -> RuleSet {
        RuleSet::new("test", [rule])
    }

    #[test]
    fn parallel_fifths_are_flagged_in_both_directions_but_contrary_passes() {
        let rule = one(Rule::ForbidParallel { interval_pc: 7 });
        for fixture in [
            voices(&[(0, 48), (120, 50)], &[(0, 55), (120, 57)]),
            voices(&[(0, 50), (120, 48)], &[(0, 57), (120, 55)]),
        ] {
            let violations = check(&fixture, &rule);
            assert_eq!(violations.len(), 1);
            assert!(matches!(
                violations[0].kind,
                ViolationKind::Parallel { interval_pc: 7, .. }
            ));
        }
        let contrary = voices(&[(0, 48), (120, 57)], &[(0, 55), (120, 50)]);
        assert!(check(&contrary, &rule).is_empty());
    }

    #[test]
    fn hidden_fifth_is_flagged() {
        let fixture = voices(&[(0, 48), (120, 50)], &[(0, 52), (120, 57)]);
        let violations = check(&fixture, &one(Rule::ForbidHidden { interval_pc: 7 }));
        assert_eq!(violations.len(), 1);
        assert!(matches!(violations[0].kind, ViolationKind::Hidden { .. }));
    }

    #[test]
    fn leap_requires_contrary_step_resolution() {
        let unresolved = voices(
            &[(0, 60), (120, 72), (240, 74)],
            &[(0, 48), (120, 48), (240, 48)],
        );
        let resolved = voices(
            &[(0, 60), (120, 72), (240, 71)],
            &[(0, 48), (120, 48), (240, 48)],
        );
        let rules = one(Rule::MaxLeap {
            semitones: 7,
            then_contrary: true,
        });
        assert_eq!(check(&unresolved, &rules).len(), 1);
        assert!(check(&resolved, &rules).is_empty());
    }

    #[test]
    fn range_spacing_crossing_and_l2_displacement_are_typed() {
        let fixture = voices(&[(0, 48), (120, 63)], &[(0, 72), (120, 58)]);
        let rules = RuleSet::new(
            "vertical",
            [
                Rule::VoiceRange {
                    voice: VoiceId::from("lower"),
                    lo: 50,
                    hi: 62,
                },
                Rule::MaxSpacing { semitones: 12 },
                Rule::ForbidCrossing,
                Rule::MaxDisplacement {
                    metric: Metric {
                        kind: MetricKind::L2,
                        is_pseudometric: false,
                    },
                    bound: 10.0,
                },
            ],
        );
        let violations = check(&fixture, &rules);
        assert!(
            violations
                .iter()
                .any(|violation| matches!(violation.kind, ViolationKind::Range { .. }))
        );
        assert!(
            violations
                .iter()
                .any(|violation| matches!(violation.kind, ViolationKind::Spacing { .. }))
        );
        assert!(
            violations
                .iter()
                .any(|violation| matches!(violation.kind, ViolationKind::Crossing))
        );
        assert!(
            violations
                .iter()
                .any(|violation| matches!(violation.kind, ViolationKind::Displacement { .. }))
        );
    }

    #[test]
    fn l2_displacement_pins_three_four_five_triangle() {
        let fixture = voices(&[(0, 60), (120, 63)], &[(0, 64), (120, 68)]);
        let frames = crate::sweep::frames(&fixture);
        let distance = metric_displacement(
            &Metric {
                kind: MetricKind::L2,
                is_pseudometric: false,
            },
            &frames[0].simultaneity,
            &frames[1].simultaneity,
        );
        assert!((distance - 5.0).abs() < f64::EPSILON);
        assert_eq!(
            check(
                &fixture,
                &one(Rule::MaxDisplacement {
                    metric: Metric {
                        kind: MetricKind::L2,
                        is_pseudometric: false,
                    },
                    bound: 4.9,
                })
            )
            .len(),
            1
        );
    }

    #[test]
    fn simultaneous_onsets_are_distinct_from_sustained_overlap() {
        let fixture = BTreeMap::from([
            (
                "left".into(),
                Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "left"),
            ),
            (
                "right".into(),
                Pattern::from_events([event(0, 67), event(120, 69), event(240, 71)], "right"),
            ),
        ]);
        let violations = check(
            &fixture,
            &one(Rule::ForbidSimultaneousOnsets {
                voices: (VoiceId::from("left"), VoiceId::from("right")),
            }),
        );
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].tick, 0);
    }

    #[test]
    fn dissonance_requires_a_prepared_common_pitch() {
        let unprepared = voices(&[(0, 60)], &[(0, 66)]);
        let prepared = voices(&[(0, 60), (120, 60)], &[(0, 67), (120, 66)]);
        let rules = one(Rule::DissonancePreparation { window: 1 });
        assert_eq!(check(&unprepared, &rules).len(), 1);
        assert!(check(&prepared, &rules).is_empty());
    }

    #[test]
    fn rule_set_and_violations_round_trip_with_stable_order() {
        let fixture = voices(&[(0, 48), (120, 50)], &[(0, 55), (120, 57)]);
        let rules = RuleSet::new(
            "golden",
            [
                Rule::ForbidParallel { interval_pc: 7 },
                Rule::VoiceRange {
                    voice: VoiceId::from("lower"),
                    lo: 49,
                    hi: 60,
                },
                Rule::ForbidSimultaneousOnsets {
                    voices: (VoiceId::from("lower"), VoiceId::from("upper")),
                },
            ],
        );
        let encoded = serde_json::to_string(&rules).unwrap();
        assert!(encoded.contains("\"schema_version\":1"));
        let decoded: RuleSet = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, rules);
        let violations = check(&fixture, &rules);
        let golden: Vec<(i64, usize, Vec<String>)> = violations
            .iter()
            .map(|violation| {
                (
                    violation.tick,
                    violation.rule_index,
                    violation.voices.iter().map(ToString::to_string).collect(),
                )
            })
            .collect();
        assert_eq!(
            golden,
            vec![
                (0, 1, vec!["lower".into()]),
                (0, 2, vec!["lower".into(), "upper".into()]),
                (120, 0, vec!["lower".into(), "upper".into()]),
                (120, 2, vec!["lower".into(), "upper".into()]),
            ]
        );
    }

    #[test]
    fn rule_set_wire_requires_the_current_explicit_schema() {
        let missing_version = r#"{"name":"strict","rules":[]}"#;
        let error = serde_json::from_str::<RuleSet>(missing_version).unwrap_err();
        assert!(error.to_string().contains("schema_version"), "{error}");

        let unknown_field = r#"{"schema_version":1,"name":"strict","rules":[],"legacy_rules":[]}"#;
        let error = serde_json::from_str::<RuleSet>(unknown_field).unwrap_err();
        assert!(error.to_string().contains("legacy_rules"), "{error}");

        let obsolete_version = r#"{"schema_version":0,"name":"strict","rules":[]}"#;
        let error = serde_json::from_str::<RuleSet>(obsolete_version).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unsupported rule-set schema version 0"),
            "{error}"
        );
    }
}
