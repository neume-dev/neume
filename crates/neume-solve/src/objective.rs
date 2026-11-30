//! Cycle-free objective interpreter contracts for finite-domain search.
//!
//! Objective data belongs to `neume-analysis`. This module deliberately
//! defines only the executable interface needed by search so analysis can
//! depend on the solver without introducing a dependency cycle.

use crate::{Assignment, DomStore, ScoreCsp};

/// Failure while interpreting an objective against a search state.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ObjectiveEvalError {
    /// A concrete feature extractor or distance evaluator failed.
    #[error("objective evaluation failed: {0}")]
    Evaluation(String),
    /// Objective values and lower bounds must be finite and non-negative.
    #[error("{kind} returned invalid value {value}")]
    InvalidValue {
        /// Whether the invalid result was a score or lower bound.
        kind: &'static str,
        /// Invalid numeric result.
        value: f64,
    },
}

/// Executable interpretation of declarative objective data.
///
/// Implementations typically wrap `neume_analysis::Objective` together with
/// an `AnalyzerRegistry` and `AnalysisCtx`. The trait lives here so the
/// finite-domain kernel never depends on the higher-level analysis crate.
pub trait ObjectiveEvaluator: Send + Sync {
    /// Stable objective name used by diagnostics and registries.
    fn name(&self) -> &str;

    /// Score one complete assignment. Lower is better.
    ///
    /// # Errors
    ///
    /// Returns an error when realization, extraction, or distance evaluation
    /// fails.
    fn score(&self, csp: &ScoreCsp, assignment: &Assignment) -> Result<f64, ObjectiveEvalError>;

    /// Admissible lower bound for every completion of `store`.
    ///
    /// Returning zero is mathematically valid for non-negative objectives.
    /// Implementations should provide stronger interval bounds wherever an
    /// extractor permits them.
    ///
    /// # Errors
    ///
    /// Returns an error when a declared target cannot be resolved.
    fn lower_bound(&self, _csp: &ScoreCsp, _store: &DomStore) -> Result<f64, ObjectiveEvalError> {
        Ok(0.0)
    }
}

pub(crate) fn checked_objective_value(
    kind: &'static str,
    value: f64,
) -> Result<f64, ObjectiveEvalError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(ObjectiveEvalError::InvalidValue { kind, value })
    }
}
