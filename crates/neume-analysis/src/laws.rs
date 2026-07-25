//! Finite-battery equivariance checks for declared analyzer symmetries.

#![allow(clippy::unnecessary_literal_bound)]

use neume_core::{MidiEvent, Pattern};
use serde::{Deserialize, Serialize};

use crate::analyzer::{AnalysisCtx, Analyzer, FeatureVec, Symmetry};

/// Default absolute coordinate tolerance used by the law battery.
pub const DEFAULT_TOLERANCE: f64 = 1.0e-9;

/// One failed symmetry equation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquivarianceViolation {
    /// Analyzer whose declaration failed.
    pub analyzer: String,
    /// Declared law being checked.
    pub symmetry: Symmetry,
    /// Index of the pattern in the finite carrier.
    pub carrier_index: usize,
    /// Human-readable group action.
    pub action: String,
    /// Right side of the declared equation.
    pub expected: FeatureVec,
    /// Observed analysis of the transformed input.
    pub actual: FeatureVec,
    /// Largest absolute coordinate error.
    pub max_abs_error: f64,
}

/// Check all symmetries declared by an analyzer on a finite carrier.
///
/// Transposition laws enumerate the complete finite cyclic group. Shift
/// invariance samples zero through three positive whole-cycle translations,
/// a deterministic finite battery for the otherwise unbounded tick group.
#[must_use]
pub fn check_equivariance(
    analyzer: &dyn Analyzer,
    ctx: &AnalysisCtx,
    carrier: &[Pattern<MidiEvent>],
) -> Vec<EquivarianceViolation> {
    check_equivariance_with_tolerance(analyzer, ctx, carrier, DEFAULT_TOLERANCE)
}

/// Check all declared symmetries with an explicit coordinate tolerance.
#[must_use]
pub fn check_equivariance_with_tolerance(
    analyzer: &dyn Analyzer,
    ctx: &AnalysisCtx,
    carrier: &[Pattern<MidiEvent>],
    tolerance: f64,
) -> Vec<EquivarianceViolation> {
    let mut violations = Vec::new();
    for symmetry in analyzer.space().symmetries {
        match symmetry {
            Symmetry::ShiftInvariant => {
                let Some(period) = ctx.meter.cycle_ticks(ctx.ppq) else {
                    continue;
                };
                for (carrier_index, pattern) in carrier.iter().enumerate() {
                    let expected = analyzer.analyze(pattern, ctx);
                    for cycles in 0_i64..=3 {
                        let action_ticks = period.saturating_mul(cycles);
                        let actual = analyzer.analyze(&pattern.shift(action_ticks), ctx);
                        record_if_unequal(
                            &mut violations,
                            analyzer,
                            Symmetry::ShiftInvariant,
                            carrier_index,
                            format!("shift({action_ticks})"),
                            expected.clone(),
                            actual,
                            tolerance,
                        );
                    }
                }
            }
            Symmetry::TransposeInvariant => {
                for (carrier_index, pattern) in carrier.iter().enumerate() {
                    let expected = analyzer.analyze(pattern, ctx);
                    for semitones in 0..ctx.edo {
                        let actual = analyzer.analyze(&pattern.transpose(semitones as i32), ctx);
                        record_if_unequal(
                            &mut violations,
                            analyzer,
                            Symmetry::TransposeInvariant,
                            carrier_index,
                            format!("transpose({semitones})"),
                            expected.clone(),
                            actual,
                            tolerance,
                        );
                    }
                }
            }
            Symmetry::TransposeEquivariant { modulus } => {
                for (carrier_index, pattern) in carrier.iter().enumerate() {
                    let base = analyzer.analyze(pattern, ctx);
                    for transposition in 0..modulus {
                        let expected = rotate_bins(&base, transposition, modulus);
                        let actual =
                            analyzer.analyze(&pattern.transpose(transposition as i32), ctx);
                        record_if_unequal(
                            &mut violations,
                            analyzer,
                            Symmetry::TransposeEquivariant { modulus },
                            carrier_index,
                            format!("transpose({transposition})"),
                            expected,
                            actual,
                            tolerance,
                        );
                    }
                }
            }
        }
    }
    violations
}

fn rotate_bins(feature: &FeatureVec, by: u32, modulus: u32) -> FeatureVec {
    if modulus == 0 || feature.values.len() != modulus as usize {
        return feature.clone();
    }
    let mut values = vec![0.0; feature.values.len()];
    for (index, value) in feature.values.iter().enumerate() {
        values[(index + by as usize) % modulus as usize] = *value;
    }
    FeatureVec::new(feature.space.clone(), values)
}

#[allow(clippy::too_many_arguments)]
fn record_if_unequal(
    violations: &mut Vec<EquivarianceViolation>,
    analyzer: &dyn Analyzer,
    symmetry: Symmetry,
    carrier_index: usize,
    action: String,
    expected: FeatureVec,
    actual: FeatureVec,
    tolerance: f64,
) {
    let max_abs_error = vector_error(&expected, &actual);
    if expected.space != actual.space
        || expected.values.len() != actual.values.len()
        || !max_abs_error.is_finite()
        || max_abs_error > tolerance
    {
        violations.push(EquivarianceViolation {
            analyzer: analyzer.name().to_owned(),
            symmetry,
            carrier_index,
            action,
            expected,
            actual,
            max_abs_error,
        });
    }
}

fn vector_error(left: &FeatureVec, right: &FeatureVec) -> f64 {
    if left.values.len() != right.values.len() {
        return f64::INFINITY;
    }
    left.values
        .iter()
        .zip(&right.values)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use neume_core::{MidiEvent, Ticks};

    use super::*;
    use crate::analyzer::AnalyzerRegistry;

    fn event(tick: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 120, pitch, 100, 0).unwrap()
    }

    fn carrier() -> Vec<Pattern<MidiEvent>> {
        vec![
            Pattern::empty("empty"),
            Pattern::from_events([event(0, 60)], "one"),
            Pattern::from_events([event(0, 60), event(480, 64)], "two-up"),
            Pattern::from_events([event(0, 64), event(480, 60)], "two-down"),
            Pattern::from_events([event(0, 60), event(480, 64), event(960, 67)], "triad"),
            Pattern::from_events(
                [event(120, 61), event(600, 61), event(1_080, 66)],
                "offbeat",
            ),
            Pattern::from_events(
                [
                    event(0, 48),
                    event(240, 55),
                    event(720, 52),
                    event(1_440, 59),
                ],
                "bass",
            ),
            Pattern::from_events(
                [
                    event(0, 72),
                    event(360, 69),
                    event(840, 71),
                    event(1_320, 67),
                ],
                "line",
            ),
        ]
    }

    #[test]
    fn every_builtin_passes_its_declared_laws_on_eight_patterns() {
        let registry = AnalyzerRegistry::default_registry();
        let context = AnalysisCtx::standard();
        let carrier = carrier();
        assert!(carrier.len() >= 8);
        for name in registry.names() {
            let analyzer = registry.get(&name).unwrap();
            let violations = check_equivariance(analyzer.as_ref(), &context, &carrier);
            assert!(violations.is_empty(), "{name}: {violations:#?}");
        }
    }

    #[test]
    fn histogram_equivariance_rotates_bins() {
        let registry = AnalyzerRegistry::default_registry();
        let analyzer = registry.get("pc_histogram").unwrap();
        assert!(
            check_equivariance(analyzer.as_ref(), &AnalysisCtx::standard(), &carrier()).is_empty()
        );
    }

    #[test]
    fn false_symmetry_produces_a_structured_violation() {
        struct AbsolutePitch;

        impl Analyzer for AbsolutePitch {
            fn name(&self) -> &str {
                "absolute_pitch"
            }

            fn space(&self) -> crate::analyzer::FeatureSpace {
                crate::analyzer::FeatureSpace {
                    name: self.name().to_owned(),
                    axis: crate::analyzer::Axis::Pitch,
                    dims: 1,
                    metric: neume_features::Metric {
                        kind: neume_features::MetricKind::L1,
                        is_pseudometric: false,
                    },
                    symmetries: vec![Symmetry::TransposeInvariant],
                }
            }

            fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
                FeatureVec::new(
                    self.name(),
                    vec![
                        pattern
                            .events()
                            .first()
                            .map_or(0.0, |event| f64::from(event.pitch())),
                    ],
                )
            }
        }

        let violations =
            check_equivariance(&AbsolutePitch, &AnalysisCtx::standard(), &carrier()[1..2]);
        assert!(!violations.is_empty());
        assert_eq!(violations[0].analyzer, "absolute_pitch");
    }
}
