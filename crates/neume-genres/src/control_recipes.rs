//! Named [`ControlFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{ControlFeatures, Determinism, Parameters, ShapeKind, Smoothness};

fn build(
    name: &str,
    shape: ShapeKind,
    determinism: Determinism,
    smoothness: Smoothness,
    mut tweak: impl FnMut(&mut ControlFeatures),
) -> ControlFeatures {
    let mut c = ControlFeatures {
        name: name.to_owned(),
        shape,
        determinism,
        smoothness,
        ..Default::default()
    };
    tweak(&mut c);
    c
}

/// All named control-trajectory recipes.
pub static CONTROL_RECIPES: LazyLock<HashMap<&'static str, ControlFeatures>> =
    LazyLock::new(|| {
        use Determinism::{Deterministic, Playback, Stochastic};
        use ShapeKind as S;
        use Smoothness::{C0, C2, CInfinity, Discontinuous, NowhereDifferentiable};

        let mut m = HashMap::new();
        m.insert(
            "free",
            ControlFeatures {
                name: "free".into(),
                ..Default::default()
            },
        );
        m.insert(
            "constant",
            build("constant", S::Constant, Deterministic, CInfinity, |_| {}),
        );
        m.insert("ramp", build("ramp", S::Ramp, Deterministic, C0, |_| {}));
        m.insert(
            "step",
            build("step", S::Step, Deterministic, Discontinuous, |_| {}),
        );
        m.insert(
            "linear_segments",
            build(
                "linear_segments",
                S::PiecewiseLinear,
                Deterministic,
                C0,
                |_| {},
            ),
        );
        m.insert(
            "exponential_segments",
            build(
                "exponential_segments",
                S::PiecewiseExponential,
                Deterministic,
                C0,
                |_| {},
            ),
        );
        m.insert(
            "cubic_spline",
            build("cubic_spline", S::CubicSpline, Deterministic, C2, |_| {}),
        );
        m.insert(
            "bezier",
            build("bezier", S::Bezier, Deterministic, CInfinity, |_| {}),
        );
        m.insert(
            "lfo_sine",
            build("lfo_sine", S::LfoSine, Deterministic, CInfinity, |c| {
                c.is_periodic = true;
                c.period_seconds = Some(1.0);
            }),
        );
        m.insert(
            "lfo_triangle",
            build("lfo_triangle", S::LfoTriangle, Deterministic, C0, |c| {
                c.is_periodic = true;
                c.period_seconds = Some(1.0);
            }),
        );
        m.insert(
            "lfo_saw",
            build("lfo_saw", S::LfoSaw, Deterministic, C0, |c| {
                c.is_periodic = true;
                c.period_seconds = Some(1.0);
            }),
        );
        m.insert(
            "lfo_square",
            build(
                "lfo_square",
                S::LfoSquare,
                Deterministic,
                Discontinuous,
                |c| {
                    c.is_periodic = true;
                    c.period_seconds = Some(1.0);
                    let mut p = Parameters::new();
                    p.insert("duty_cycle".into(), serde_json::json!(0.5));
                    c.parameters = p;
                },
            ),
        );
        m.insert(
            "brownian",
            build(
                "brownian",
                S::Stochastic,
                Stochastic,
                NowhereDifferentiable,
                |c| {
                    c.is_stochastic_process = true;
                    let mut p = Parameters::new();
                    p.insert("step_stddev".into(), serde_json::json!(0.05));
                    c.parameters = p;
                },
            ),
        );
        m.insert(
            "ornstein_uhlenbeck",
            build(
                "ornstein_uhlenbeck",
                S::Stochastic,
                Stochastic,
                NowhereDifferentiable,
                |c| {
                    c.is_stochastic_process = true;
                    c.is_mean_reverting = true;
                    let mut p = Parameters::new();
                    p.insert("theta".into(), serde_json::json!(0.5));
                    p.insert("mu".into(), serde_json::json!(0.0));
                    p.insert("sigma".into(), serde_json::json!(0.1));
                    c.parameters = p;
                },
            ),
        );
        m.insert(
            "expr_lambda",
            build(
                "expr_lambda",
                S::ExprLambda,
                Deterministic,
                Smoothness::Free,
                |c| {
                    c.is_expr_driven = true;
                },
            ),
        );
        m.insert(
            "recorded_gesture",
            build(
                "recorded_gesture",
                S::Recorded,
                Playback,
                Smoothness::Free,
                |c| {
                    c.is_playback = true;
                },
            ),
        );

        m
    });

/// Look up a control recipe by name.
pub fn control_recipe(name: &str) -> Option<&'static ControlFeatures> {
    CONTROL_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_recipes_registered() {
        assert_eq!(CONTROL_RECIPES.len(), 16);
    }

    #[test]
    fn lfo_sine_is_periodic_with_one_second_period() {
        let c = control_recipe("lfo_sine").unwrap();
        assert!(c.is_periodic);
        assert_eq!(c.period_seconds, Some(1.0));
    }

    #[test]
    fn ornstein_uhlenbeck_carries_three_parameters() {
        let c = control_recipe("ornstein_uhlenbeck").unwrap();
        assert!(c.is_mean_reverting);
        assert_eq!(c.parameters.len(), 3);
    }
}
