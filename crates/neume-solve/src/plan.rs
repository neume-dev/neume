//! Serializable descriptions of finite-domain search.

use serde::{Deserialize, Serialize};

/// A complete description of how a score search tree is traversed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchPlan {
    /// Variable selection policy.
    pub var_order: VarOrder,
    /// Candidate value ordering policy.
    pub val_order: ValOrder,
    /// Tree exploration policy.
    pub explore: Explore,
    /// Reproducibility seed for randomized policies.
    pub seed: Option<u64>,
}

impl Default for SearchPlan {
    fn default() -> Self {
        Self {
            var_order: VarOrder::Lex,
            val_order: ValOrder::Lex,
            explore: Explore::Dfs { backjump: false },
            seed: None,
        }
    }
}

/// Variable selection policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarOrder {
    /// First non-singleton variable in declaration order.
    Lex,
    /// Smallest non-singleton domain, with declaration order as the tie-break.
    MinDomain,
    /// Domain size divided by accumulated constraint failure weight.
    DomWdeg,
    /// Variables at stronger metric positions before weaker positions.
    MetricWeightFirst,
    /// Variables participating in paired interlocking voices first.
    InterlockPairsFirst,
}

/// A reference pitch or voice used by proximity orderings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorRef {
    /// Fixed MIDI pitch.
    Pitch(u16),
    /// Named source voice.
    Voice(String),
    /// Variable declaration index.
    Variable(usize),
}

/// Stable identifier for a rule set used as a value heuristic.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RuleSetId(pub String);

/// Stable identifier for an optimization objective.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectiveId(pub String);

/// Candidate value ordering policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValOrder {
    /// Ascending finite-domain value.
    Lex,
    /// Increasing distance from an anchor.
    NearestTo(AnchorRef),
    /// Seeded random permutation of every candidate domain.
    WeightedRandom,
    /// Increasing soft-rule penalty.
    HeuristicScore(RuleSetId),
}

/// Restart budget progression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartSchedule {
    /// Restart after a fixed number of visited nodes.
    Fixed {
        /// Node budget for every restart.
        nodes: u64,
    },
    /// Geometrically increase the node budget.
    Geometric {
        /// Initial node budget.
        initial: u64,
        /// Positive growth factor.
        factor: f64,
    },
    /// Scale the Luby universal restart sequence by this many nodes.
    Luby {
        /// Node-budget multiplier.
        unit: u64,
    },
}

/// Search-tree exploration policy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Explore {
    /// Complete depth-first traversal.
    Dfs {
        /// Enable conflict-directed backjumping where conflict scopes permit it.
        backjump: bool,
    },
    /// Limited discrepancy search.
    Lds {
        /// Largest allowed discrepancy count.
        max_discrepancies: u8,
    },
    /// Restart search according to a node schedule.
    Restart {
        /// Restart node budgets.
        schedule: RestartSchedule,
        /// Retain learned nogoods across restarts.
        keep_nogoods: bool,
    },
    /// Prune branches against the current objective incumbent.
    BranchAndBound {
        /// Registered objective.
        objective: ObjectiveId,
    },
}

impl Explore {
    /// Whether this exploration policy exhaustively enumerates the search tree.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        matches!(
            self,
            Self::Dfs { .. }
                | Self::Restart {
                    keep_nogoods: true,
                    ..
                }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_serde_round_trips_every_declared_variant() {
        let variable_policies = [
            VarOrder::Lex,
            VarOrder::MinDomain,
            VarOrder::DomWdeg,
            VarOrder::MetricWeightFirst,
            VarOrder::InterlockPairsFirst,
        ];
        let candidate_policies = [
            ValOrder::Lex,
            ValOrder::NearestTo(AnchorRef::Pitch(64)),
            ValOrder::NearestTo(AnchorRef::Voice("cantus".into())),
            ValOrder::NearestTo(AnchorRef::Variable(3)),
            ValOrder::WeightedRandom,
            ValOrder::HeuristicScore(RuleSetId("timbre".into())),
        ];
        let explores = [
            Explore::Dfs { backjump: false },
            Explore::Dfs { backjump: true },
            Explore::Lds {
                max_discrepancies: 3,
            },
            Explore::Restart {
                schedule: RestartSchedule::Fixed { nodes: 100 },
                keep_nogoods: false,
            },
            Explore::Restart {
                schedule: RestartSchedule::Geometric {
                    initial: 64,
                    factor: 1.5,
                },
                keep_nogoods: true,
            },
            Explore::Restart {
                schedule: RestartSchedule::Luby { unit: 32 },
                keep_nogoods: true,
            },
            Explore::BranchAndBound {
                objective: ObjectiveId("smooth".into()),
            },
        ];

        for var_order in variable_policies {
            for val_order in &candidate_policies {
                for explore in &explores {
                    let plan = SearchPlan {
                        var_order: var_order.clone(),
                        val_order: val_order.clone(),
                        explore: explore.clone(),
                        seed: Some(42),
                    };
                    let encoded = serde_json::to_string(&plan).unwrap();
                    let decoded: SearchPlan = serde_json::from_str(&encoded).unwrap();
                    assert_eq!(decoded, plan);
                }
            }
        }
    }

    #[test]
    fn only_retained_nogood_restarts_are_complete() {
        assert!(
            Explore::Restart {
                schedule: RestartSchedule::Luby { unit: 8 },
                keep_nogoods: true,
            }
            .is_complete()
        );
        assert!(
            !Explore::Restart {
                schedule: RestartSchedule::Fixed { nodes: 8 },
                keep_nogoods: false,
            }
            .is_complete()
        );
    }
}
