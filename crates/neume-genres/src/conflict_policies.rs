//! Conflict-resolution policies for genre composition.
//!
//! In this implementation a policy is a panproto-Expr lambda
//! taking `(left, right)` to a resolved value, evaluated through the
//! pure `panproto._native.Expr` runtime. The Rust port keeps each
//! policy's identifying name and source string for documentation and
//! interchange, and implements the six built-in policies natively
//! over `serde_json::Value` so [`apply_policy`] runs without a
//! panproto-expr dependency.
//!
//! Custom policies can be registered with [`register_policy`]; their
//! source string is stored verbatim, and a callback resolves
//! conflicts. When the panproto-expr crate is wired in, the
//! source-string evaluation path will replace the callback.
//!
//! The built-in scalar policies have these algebraic properties:
//!
//! - `take_left`: returns the left value; associative and idempotent,
//!   but not commutative.
//! - `take_right`: returns the right value; associative and
//!   idempotent, but not commutative. This is the default used by
//!   genre composition.
//! - `mean_numeric`: returns the arithmetic mean of two numbers;
//!   commutative and idempotent, but not associative.
//! - `min_numeric`: returns the smaller number; associative,
//!   commutative, and idempotent.
//! - `max_numeric`: returns the larger number; associative,
//!   commutative, and idempotent.
//! - `error`: returns an equal pair unchanged and rejects every
//!   unequal pair, so it is an idempotent partial operation rather
//!   than a total monoid operation.
//!
//! These are properties of the scalar conflict resolvers. The whole
//! recursive merge also includes ordered array union, so only the
//! fixed-shape `take_right` feature algebra is currently certified
//! as a monoid.

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A named conflict-resolution policy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictPolicy {
    /// Unique identifier.
    pub name: String,
    /// Free-form description.
    pub description: String,
    /// Haskell-style lambda source (informational; future runtimes evaluate it through panproto-expr).
    pub source: String,
}

impl ConflictPolicy {
    /// Construct a policy with the given metadata.
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            source: source.into(),
        }
    }
}

/// Errors produced by [`apply_policy`].
#[derive(Debug, thiserror::Error)]
pub enum PolicyError {
    /// The named policy is not registered.
    #[error("unknown conflict policy `{0}`")]
    Unknown(String),
    /// `error` policy was asked to resolve a non-equal pair.
    #[error("`error` policy refuses to auto-resolve: {left} vs {right}")]
    Refused {
        /// The left value.
        left: Value,
        /// The right value.
        right: Value,
    },
    /// The policy is numeric but one of the inputs was not a number.
    #[error("policy `{name}` requires numeric inputs; got {value}")]
    NotNumeric {
        /// Policy name.
        name: String,
        /// The non-numeric input.
        value: Value,
    },
}

const TAKE_LEFT: &str = "take_left";
const TAKE_RIGHT: &str = "take_right";
const MEAN_NUMERIC: &str = "mean_numeric";
const MIN_NUMERIC: &str = "min_numeric";
const MAX_NUMERIC: &str = "max_numeric";
const ERROR: &str = "error";

#[allow(clippy::unnecessary_wraps)]
fn take_left(left: &Value, _right: &Value) -> Result<Value, PolicyError> {
    Ok(left.clone())
}

#[allow(clippy::unnecessary_wraps)]
fn take_right(_left: &Value, right: &Value) -> Result<Value, PolicyError> {
    Ok(right.clone())
}

fn require_number(name: &str, v: &Value) -> Result<f64, PolicyError> {
    v.as_f64().ok_or_else(|| PolicyError::NotNumeric {
        name: name.to_owned(),
        value: v.clone(),
    })
}

fn mean_numeric(left: &Value, right: &Value) -> Result<Value, PolicyError> {
    let a = require_number(MEAN_NUMERIC, left)?;
    let b = require_number(MEAN_NUMERIC, right)?;
    Ok(serde_json::json!(f64::midpoint(a, b)))
}

fn min_numeric(left: &Value, right: &Value) -> Result<Value, PolicyError> {
    let a = require_number(MIN_NUMERIC, left)?;
    let b = require_number(MIN_NUMERIC, right)?;
    Ok(if a < b { left.clone() } else { right.clone() })
}

fn max_numeric(left: &Value, right: &Value) -> Result<Value, PolicyError> {
    let a = require_number(MAX_NUMERIC, left)?;
    let b = require_number(MAX_NUMERIC, right)?;
    Ok(if a > b { left.clone() } else { right.clone() })
}

fn error_policy(left: &Value, right: &Value) -> Result<Value, PolicyError> {
    if left == right {
        Ok(left.clone())
    } else {
        Err(PolicyError::Refused {
            left: left.clone(),
            right: right.clone(),
        })
    }
}

type ResolveFn = fn(&Value, &Value) -> Result<Value, PolicyError>;

struct Registered {
    policy: ConflictPolicy,
    resolver: ResolveFn,
}

fn builtins() -> HashMap<String, Registered> {
    let mut m = HashMap::new();
    m.insert(
        TAKE_LEFT.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                TAKE_LEFT,
                "Always pick the left-side value (`ours`).",
                "\\a -> \\b -> a",
            ),
            resolver: take_left,
        },
    );
    m.insert(
        TAKE_RIGHT.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                TAKE_RIGHT,
                "Always pick the right-side value (`theirs`).",
                "\\a -> \\b -> b",
            ),
            resolver: take_right,
        },
    );
    m.insert(
        MEAN_NUMERIC.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                MEAN_NUMERIC,
                "Arithmetic mean of two numbers (assumes Float).",
                "\\a -> \\b -> (a + b) / 2.0",
            ),
            resolver: mean_numeric,
        },
    );
    m.insert(
        MIN_NUMERIC.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                MIN_NUMERIC,
                "Minimum of two numbers.",
                "\\a -> \\b -> if a < b then a else b",
            ),
            resolver: min_numeric,
        },
    );
    m.insert(
        MAX_NUMERIC.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                MAX_NUMERIC,
                "Maximum of two numbers.",
                "\\a -> \\b -> if a > b then a else b",
            ),
            resolver: max_numeric,
        },
    );
    m.insert(
        ERROR.to_owned(),
        Registered {
            policy: ConflictPolicy::new(
                ERROR,
                "Raise on any conflict; never auto-resolve.",
                "\\a -> \\b -> error \"conflict\"",
            ),
            resolver: error_policy,
        },
    );
    m
}

static REGISTRY: LazyLock<RwLock<HashMap<String, Registered>>> =
    LazyLock::new(|| RwLock::new(builtins()));

/// Return the names of every registered policy in sorted order.
pub fn list_policies() -> Vec<String> {
    let mut names: Vec<String> = REGISTRY
        .read()
        .expect("policies registry poisoned")
        .keys()
        .cloned()
        .collect();
    names.sort();
    names
}

/// Look up a registered policy's metadata; `None` if not registered.
pub fn policy(name: &str) -> Option<ConflictPolicy> {
    REGISTRY
        .read()
        .expect("policies registry poisoned")
        .get(name)
        .map(|r| r.policy.clone())
}

/// Apply the named policy to a `(left, right)` conflict.
///
/// Returns the resolved value, or a [`PolicyError`] when the policy
/// is not registered, refuses to resolve (`error` policy), or is
/// numeric and was given a non-number.
pub fn apply_policy(name: &str, left: &Value, right: &Value) -> Result<Value, PolicyError> {
    let guard = REGISTRY.read().expect("policies registry poisoned");
    let entry = guard
        .get(name)
        .ok_or_else(|| PolicyError::Unknown(name.to_owned()))?;
    (entry.resolver)(left, right)
}

/// Register a custom policy. Replaces any existing policy of the
/// same name. The resolver is called for every `(left, right)`
/// conflict; the source string is stored verbatim for documentation
/// and interchange.
pub fn register_policy(
    name: impl Into<String>,
    description: impl Into<String>,
    source: impl Into<String>,
    resolver: ResolveFn,
) {
    let name = name.into();
    let policy = ConflictPolicy::new(name.clone(), description, source);
    REGISTRY
        .write()
        .expect("policies registry poisoned")
        .insert(name, Registered { policy, resolver });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_built_in_policies_registered() {
        let names = list_policies();
        for required in [
            "take_left",
            "take_right",
            "mean_numeric",
            "min_numeric",
            "max_numeric",
            "error",
        ] {
            assert!(names.contains(&required.to_owned()));
        }
    }

    #[test]
    fn take_right_returns_right_value() {
        let l = serde_json::json!("ours");
        let r = serde_json::json!("theirs");
        assert_eq!(apply_policy("take_right", &l, &r).unwrap(), r);
    }

    #[test]
    fn mean_numeric_averages_two_numbers() {
        let l = serde_json::json!(2.0);
        let r = serde_json::json!(4.0);
        let avg = apply_policy("mean_numeric", &l, &r).unwrap();
        assert!((avg.as_f64().unwrap() - 3.0).abs() < f64::EPSILON);
    }

    #[test]
    fn mean_numeric_rejects_non_numeric_input() {
        let l = serde_json::json!("two");
        let r = serde_json::json!(4.0);
        assert!(matches!(
            apply_policy("mean_numeric", &l, &r),
            Err(PolicyError::NotNumeric { .. })
        ));
    }

    #[test]
    fn min_and_max_select_the_correct_side() {
        let l = serde_json::json!(2.0);
        let r = serde_json::json!(4.0);
        assert_eq!(apply_policy("min_numeric", &l, &r).unwrap(), l);
        assert_eq!(apply_policy("max_numeric", &l, &r).unwrap(), r);
    }

    #[test]
    fn error_policy_passes_equal_values_through() {
        let v = serde_json::json!(42);
        assert_eq!(apply_policy("error", &v, &v).unwrap(), v);
    }

    #[test]
    fn error_policy_refuses_unequal_values() {
        let l = serde_json::json!(1);
        let r = serde_json::json!(2);
        assert!(matches!(
            apply_policy("error", &l, &r),
            Err(PolicyError::Refused { .. })
        ));
    }

    #[test]
    fn built_in_scalar_law_profiles_are_pinned() {
        let a = serde_json::json!(1.0);
        let b = serde_json::json!(3.0);
        let c = serde_json::json!(7.0);

        for name in ["take_left", "take_right", "min_numeric", "max_numeric"] {
            let ab = apply_policy(name, &a, &b).unwrap();
            let bc = apply_policy(name, &b, &c).unwrap();
            assert_eq!(
                apply_policy(name, &ab, &c).unwrap(),
                apply_policy(name, &a, &bc).unwrap(),
                "{name} must be associative"
            );
        }

        for name in [
            "take_left",
            "take_right",
            "mean_numeric",
            "min_numeric",
            "max_numeric",
        ] {
            assert_eq!(
                apply_policy(name, &a, &a).unwrap(),
                a,
                "{name} must be idempotent"
            );
        }

        for name in ["mean_numeric", "min_numeric", "max_numeric"] {
            assert_eq!(
                apply_policy(name, &a, &b).unwrap(),
                apply_policy(name, &b, &a).unwrap(),
                "{name} must be commutative"
            );
        }

        let mean_ab = apply_policy("mean_numeric", &a, &b).unwrap();
        let mean_bc = apply_policy("mean_numeric", &b, &c).unwrap();
        assert_ne!(
            apply_policy("mean_numeric", &mean_ab, &c).unwrap(),
            apply_policy("mean_numeric", &a, &mean_bc).unwrap(),
            "mean_numeric is intentionally not associative"
        );
        assert_ne!(
            apply_policy("take_left", &a, &b).unwrap(),
            apply_policy("take_left", &b, &a).unwrap(),
            "take_left is intentionally not commutative"
        );
        assert_ne!(
            apply_policy("take_right", &a, &b).unwrap(),
            apply_policy("take_right", &b, &a).unwrap(),
            "take_right is intentionally not commutative"
        );
    }

    #[test]
    fn unknown_policy_raises() {
        let l = serde_json::json!(1);
        let r = serde_json::json!(2);
        assert!(matches!(
            apply_policy("does_not_exist", &l, &r),
            Err(PolicyError::Unknown(_))
        ));
    }
}
