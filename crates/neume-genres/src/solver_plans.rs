//! Named finite-domain search plans for interaction idioms.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_solve::{AnchorRef, Explore, RestartSchedule, SearchPlan, ValOrder, VarOrder};

/// Search-plan registry. Musical styles select data; the solver remains
/// style-neutral.
pub static SOLVER_PLANS: LazyLock<HashMap<&'static str, SearchPlan>> = LazyLock::new(|| {
    HashMap::from([
        (
            "species",
            SearchPlan {
                var_order: VarOrder::MetricWeightFirst,
                val_order: ValOrder::NearestTo(AnchorRef::Voice("cantus".to_owned())),
                explore: Explore::Dfs { backjump: true },
                seed: None,
            },
        ),
        (
            "fauxbourdon",
            SearchPlan {
                var_order: VarOrder::MetricWeightFirst,
                val_order: ValOrder::Lex,
                explore: Explore::Dfs { backjump: true },
                seed: None,
            },
        ),
        (
            "kotekan",
            SearchPlan {
                var_order: VarOrder::InterlockPairsFirst,
                val_order: ValOrder::WeightedRandom,
                explore: Explore::Restart {
                    schedule: RestartSchedule::Luby { unit: 64 },
                    keep_nogoods: true,
                },
                seed: Some(0),
            },
        ),
        (
            "row_realization",
            SearchPlan {
                var_order: VarOrder::MinDomain,
                val_order: ValOrder::Lex,
                explore: Explore::Dfs { backjump: false },
                seed: None,
            },
        ),
        (
            "chorale",
            SearchPlan {
                var_order: VarOrder::MinDomain,
                val_order: ValOrder::NearestTo(AnchorRef::Voice("soprano".to_owned())),
                explore: Explore::Dfs { backjump: true },
                seed: None,
            },
        ),
    ])
});

/// Resolve a named search plan.
#[must_use]
pub fn solver_plan(name: &str) -> Option<&'static SearchPlan> {
    SOLVER_PLANS.get(name)
}

#[cfg(test)]
mod tests {
    use neume_core::{HarmonicContext, RhythmicContext, Ticks};
    use neume_solve::{
        Engine, FieldKind, PatternTemplate, ScoreCsp, Slot, SlotValue, VarId, VarSpec,
        VoiceTemplate,
    };

    use super::*;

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

    struct Meter;

    impl RhythmicContext for Meter {
        fn name(&self) -> &'static str {
            "registry test"
        }

        fn strong_positions(&self, start_tick: Ticks, end_tick: Ticks) -> Vec<Ticks> {
            (start_tick < end_tick)
                .then_some(start_tick)
                .into_iter()
                .collect()
        }

        fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, tick: Ticks) -> f64 {
            if tick == 0 { 1.0 } else { 0.5 }
        }
    }

    fn registry_problem() -> ScoreCsp {
        let variable_slot = |tick, var| {
            Slot::new(
                tick,
                SlotValue::Var(var),
                SlotValue::Fixed(0),
                SlotValue::Fixed(96),
            )
        };
        let template = PatternTemplate::new(
            "all-plans",
            vec![
                VoiceTemplate::new("soprano", vec![variable_slot(0, VarId(0))]),
                VoiceTemplate::new(
                    "cantus",
                    vec![Slot::new(
                        0,
                        SlotValue::Fixed(67),
                        SlotValue::Fixed(0),
                        SlotValue::Fixed(96),
                    )],
                ),
                VoiceTemplate::new("polos", vec![variable_slot(120, VarId(1))]),
                VoiceTemplate::new("sangsih", vec![variable_slot(120, VarId(2))]),
            ],
            (0..3)
                .map(|index| VarSpec::new(VarId(index), FieldKind::Pitch, [60, 62]))
                .collect(),
            vec![120],
        );
        ScoreCsp::from_template(&template, &Chromatic, &Meter).unwrap()
    }

    #[test]
    fn required_plans_are_registered_and_serde_stable() {
        for name in [
            "species",
            "fauxbourdon",
            "kotekan",
            "row_realization",
            "chorale",
        ] {
            let plan = solver_plan(name).unwrap();
            let encoded = serde_json::to_string(plan).unwrap();
            let decoded: SearchPlan = serde_json::from_str(&encoded).unwrap();
            assert_eq!(&decoded, plan);
        }
    }

    #[test]
    fn every_registered_plan_executes_on_a_small_score_csp() {
        let csp = registry_problem();
        for (name, plan) in SOLVER_PLANS.iter() {
            let solutions = Engine::new(&csp, plan, &Meter)
                .unwrap_or_else(|error| {
                    panic!("registered plan `{name}` is not executable: {error}")
                })
                .collect::<Vec<_>>();
            assert!(
                !solutions.is_empty(),
                "registered plan `{name}` must find the small problem"
            );
            assert!(
                solutions
                    .iter()
                    .all(|assignment| csp.certify(assignment).is_empty()),
                "registered plan `{name}` emitted an invalid assignment"
            );
        }
    }
}
