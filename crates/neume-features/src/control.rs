//! Control-axis features.

use serde::{Deserialize, Serialize};

use crate::Parameters;

/// Shape of a control trajectory.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShapeKind {
    /// Constant value.
    #[serde(rename = "constant")]
    Constant,
    /// Single ramp.
    #[serde(rename = "ramp")]
    Ramp,
    /// Step function.
    #[serde(rename = "step")]
    Step,
    /// Piecewise-linear interpolation.
    #[serde(rename = "piecewise_linear")]
    PiecewiseLinear,
    /// Piecewise-exponential interpolation.
    #[serde(rename = "piecewise_exponential")]
    PiecewiseExponential,
    /// Cubic-spline interpolation.
    #[serde(rename = "cubic_spline")]
    CubicSpline,
    /// Bezier curve.
    #[serde(rename = "bezier")]
    Bezier,
    /// Sinusoidal LFO.
    #[serde(rename = "lfo_sine")]
    LfoSine,
    /// Triangular LFO.
    #[serde(rename = "lfo_triangle")]
    LfoTriangle,
    /// Saw LFO.
    #[serde(rename = "lfo_saw")]
    LfoSaw,
    /// Square LFO.
    #[serde(rename = "lfo_square")]
    LfoSquare,
    /// Stochastic process.
    #[serde(rename = "stochastic")]
    Stochastic,
    /// Trajectory computed by a panproto-Expr lambda.
    #[serde(rename = "expr_lambda")]
    ExprLambda,
    /// Captured-and-replayed live gesture.
    #[serde(rename = "recorded")]
    Recorded,
    /// Unspecified (default sentinel).
    #[serde(rename = "free")]
    #[default]
    Free,
}

/// Determinism of a control trajectory.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Determinism {
    /// Deterministic given the input parameters.
    Deterministic,
    /// Stochastic.
    Stochastic,
    /// Live-gesture playback.
    Playback,
    /// Unspecified (default sentinel).
    #[default]
    Free,
}

/// Smoothness class of a control trajectory.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Smoothness {
    /// Infinitely differentiable.
    #[serde(rename = "C_infinity")]
    CInfinity,
    /// Twice differentiable.
    #[serde(rename = "C_2")]
    C2,
    /// Continuous but not differentiable.
    #[serde(rename = "C_0")]
    C0,
    /// Discontinuous.
    #[serde(rename = "discontinuous")]
    Discontinuous,
    /// Nowhere differentiable.
    #[serde(rename = "nowhere_differentiable")]
    NowhereDifferentiable,
    /// Unspecified (default sentinel).
    #[serde(rename = "free")]
    #[default]
    Free,
}

/// Orthogonal feature dimensions of a control theory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ControlFeatures {
    /// Identifier for registries / debugging.
    pub name: String,
    /// Trajectory shape.
    pub shape: ShapeKind,
    /// Determinism class.
    pub determinism: Determinism,
    /// Smoothness class.
    pub smoothness: Smoothness,
    /// Periodic LFO-style trajectory.
    pub is_periodic: bool,
    /// Period in seconds when periodic.
    pub period_seconds: Option<f64>,
    /// Wiener / OU process driving the trajectory.
    pub is_stochastic_process: bool,
    /// OU-style drift toward a target.
    pub is_mean_reverting: bool,
    /// panproto-Expr lambda computes the value.
    pub is_expr_driven: bool,
    /// Captured live gesture replayed at performance.
    pub is_playback: bool,
    /// Open extension point.
    pub parameters: Parameters,
    /// Free-form notes.
    pub notes: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_kind_round_trips_lfo_sine() {
        let s = ShapeKind::LfoSine;
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(j, "\"lfo_sine\"");
        let back: ShapeKind = serde_json::from_str(&j).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn smoothness_serialises_with_underscored_capitals() {
        assert_eq!(
            serde_json::to_string(&Smoothness::CInfinity).unwrap(),
            "\"C_infinity\""
        );
        assert_eq!(serde_json::to_string(&Smoothness::C2).unwrap(), "\"C_2\"");
        assert_eq!(serde_json::to_string(&Smoothness::C0).unwrap(), "\"C_0\"");
    }
}
