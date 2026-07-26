//! Named multi-voice constraint rule sets.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_constraint::{Rule, RuleSet, VoiceId};
use neume_features::{Metric, MetricKind};

/// All named multi-voice constraint rule sets.
pub static RULE_SETS: LazyLock<HashMap<&'static str, RuleSet>> = LazyLock::new(|| {
    let mut sets = HashMap::new();

    sets.insert(
        "fux_species",
        RuleSet::new(
            "fux_species",
            [
                Rule::ForbidParallel { interval_pc: 7 },
                Rule::ForbidParallel { interval_pc: 0 },
                Rule::ForbidHidden { interval_pc: 7 },
                Rule::ForbidHidden { interval_pc: 0 },
                Rule::MaxLeap {
                    semitones: 7,
                    then_contrary: true,
                },
                Rule::MaxSpacing { semitones: 12 },
                Rule::ForbidCrossing,
                Rule::DissonancePreparation { window: 1 },
            ],
        ),
    );

    sets.insert(
        "chorale_voice_leading",
        RuleSet::new(
            "chorale_voice_leading",
            [
                Rule::ForbidParallel { interval_pc: 7 },
                Rule::ForbidParallel { interval_pc: 0 },
                Rule::ForbidHidden { interval_pc: 7 },
                Rule::ForbidHidden { interval_pc: 0 },
                Rule::MaxLeap {
                    semitones: 12,
                    then_contrary: false,
                },
                Rule::MaxSpacing { semitones: 12 },
                Rule::MaxDisplacement {
                    metric: Metric {
                        kind: MetricKind::L2,
                        is_pseudometric: false,
                    },
                    bound: 12.0,
                },
                Rule::ForbidCrossing,
            ],
        ),
    );

    sets.insert(
        "interlock",
        RuleSet::new(
            "interlock",
            [Rule::ForbidSimultaneousOnsets {
                voices: (VoiceId::from("left"), VoiceId::from("right")),
            }],
        ),
    );

    sets
});

/// Look up a rule set by its stable registry name.
#[must_use]
pub fn rule_set(name: &str) -> Option<&'static RuleSet> {
    RULE_SETS.get(name)
}

/// Return all rule-set names in deterministic order.
#[must_use]
pub fn list_rule_sets() -> Vec<&'static str> {
    let mut names: Vec<_> = RULE_SETS.keys().copied().collect();
    names.sort_unstable();
    names
}

/// Adapt one existing contrapuntal rule set with explicit structural-voice
/// ranges.
///
/// The named rule data remains the source of truth. This function only adds
/// the concrete MIDI range rules required by the SATB realization adapter.
#[must_use]
pub fn satb_rule_set(
    name: &str,
    ranges: impl IntoIterator<Item = (VoiceId, u8, u8)>,
) -> Option<RuleSet> {
    let mut adapted = rule_set(name)?.clone();
    adapted.name = format!("{name}.satb");
    adapted
        .rules
        .extend(
            ranges
                .into_iter()
                .map(|(voice, lo, hi)| Rule::VoiceRange { voice, lo, hi }),
        );
    Some(adapted)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use neume_constraint::ViolationKind;
    use neume_core::{MidiEvent, Pattern};

    use super::*;

    fn voice(notes: &[(i64, u8)]) -> Pattern<MidiEvent> {
        Pattern::from_events(
            notes
                .iter()
                .map(|&(start, pitch)| MidiEvent::new(start, 120, pitch, 100, 0).unwrap()),
            "fixture",
        )
    }

    #[test]
    fn registry_names_are_stable_and_sorted() {
        assert_eq!(
            list_rule_sets(),
            vec!["chorale_voice_leading", "fux_species", "interlock"]
        );
        for name in list_rule_sets() {
            assert_eq!(rule_set(name).map(|set| set.name.as_str()), Some(name));
        }
    }

    #[test]
    fn every_seeded_rule_set_runs_on_a_small_fixture() {
        let voices = BTreeMap::from([
            ("left".to_owned(), voice(&[(0, 48), (120, 50)])),
            ("right".to_owned(), voice(&[(0, 55), (120, 57)])),
        ]);

        let golden: Vec<_> = list_rule_sets()
            .into_iter()
            .map(|name| {
                let violations = rule_set(name).unwrap().check(&voices);
                (
                    name,
                    violations
                        .iter()
                        .map(|violation| {
                            (
                                violation.rule_index,
                                violation.tick,
                                violation
                                    .voices
                                    .iter()
                                    .map(ToString::to_string)
                                    .collect::<Vec<_>>(),
                            )
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .collect();

        assert_eq!(
            golden,
            vec![
                (
                    "chorale_voice_leading",
                    vec![(0, 120, vec!["left".to_owned(), "right".to_owned()])]
                ),
                (
                    "fux_species",
                    vec![(0, 120, vec!["left".to_owned(), "right".to_owned()])]
                ),
                (
                    "interlock",
                    vec![
                        (0, 0, vec!["left".to_owned(), "right".to_owned()]),
                        (0, 120, vec!["left".to_owned(), "right".to_owned()])
                    ]
                ),
            ]
        );
        assert!(matches!(
            rule_set("fux_species").unwrap().check(&voices)[0].kind,
            ViolationKind::Parallel { interval_pc: 7, .. }
        ));
    }

    #[test]
    fn satb_adapter_preserves_named_rules_and_adds_voice_ranges() {
        let base = rule_set("chorale_voice_leading").unwrap();
        let adapted = satb_rule_set(
            "chorale_voice_leading",
            [(VoiceId::from("soprano"), 60, 81)],
        )
        .unwrap();

        assert_eq!(adapted.name, "chorale_voice_leading.satb");
        assert_eq!(&adapted.rules[..base.rules.len()], base.rules);
        assert!(matches!(
            adapted.rules.last(),
            Some(Rule::VoiceRange { voice, lo: 60, hi: 81 })
                if voice.as_str() == "soprano"
        ));
    }
}
