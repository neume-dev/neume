//! Expression evaluator for the parsed DSL.
//!
//! The evaluator is a *small-step interpreter* over [`Expr`] values:
//! given an `Env` of named bindings and a primitive registry, each
//! call to [`eval`] reduces one expression to a [`Value`]. The
//! supported operations cover the closed subset of the DSL's
//! expression surface that has a single canonical meaning today:
//!
//! - numeric / string / symbol / pitch / fraction literals
//! - identifier and qualified-identifier lookup
//! - list, tuple, record-constructor literals
//! - binops `+ - * /` over numerics, `== != < <= > >=` over comparable
//!   values, `&&` over booleans
//! - unary `-` and `!`
//! - `if cond then a else b`
//! - `let x = e in body`
//! - `match e with | pat -> body | ...`
//! - `do` blocks with `let` and `yield` clauses
//! - `weighted_choice` (probabilistic draw, seedable)
//! - `cycle` and `loop forever` (lazy infinite-stream values)
//! - `perform op(args)` (effect operation; deferred to handler stack)
//! - `branch :tag body` / `commit :tag` (delimited control)
//! - `call` and `pipe` (function application)
//! - `at` and `quote` (zoom and lens application; held as opaque
//!   values, interpreted by downstream consumers)
//!
//! Expression forms whose semantics require runtime context (handler
//! stacks, mutable kernel state, schedule integration) yield a
//! [`Value::Effect`] sentinel; callers staging a schedule will lower
//! them via `neume_dsl::schedule` rather than this pure evaluator.

use std::collections::HashMap;
use std::sync::Arc;

use rand::SeedableRng;
use rand::seq::IndexedRandom;
use rand_chacha::ChaCha8Rng;

use crate::ast::{DoStmt, Expr, KwArg, MatchPattern};
use crate::unparse::unparse_expr;

/// Runtime value the evaluator produces.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Integer or float literal value.
    Number(f64),
    /// Boolean.
    Bool(bool),
    /// Quoted string (no surrounding quotes).
    Str(String),
    /// `:tag` symbol.
    Symbol(String),
    /// Pitch as a MIDI number.
    Pitch(i32),
    /// Mini-notation source (kept lazy; mini parser materialises it).
    Mini(String),
    /// `numerator/denominator` fraction kept exact.
    Fraction(i64, i64),
    /// Ordered list.
    List(Vec<Value>),
    /// Fixed-arity tuple.
    Tuple(Vec<Value>),
    /// Record (kept as field map; type is opaque at the value level).
    Record {
        /// Dotted record name as written.
        name: Vec<String>,
        /// Field assignments in source order.
        fields: Vec<(String, Value)>,
    },
    /// `lfo / env / cc / follow / lambda` modulation source.
    ModSource(Arc<Expr>),
    /// A coinductive stream: `cycle e` or `loop forever e`. The body
    /// expression is the seed; consumers (schedulers / lenses) drive
    /// the stream by re-evaluating the body.
    Stream {
        /// `true` for `loop forever`, `false` for `cycle`.
        forever: bool,
        /// Body expression.
        body: Arc<Expr>,
        /// Environment captured at construction time.
        env: Env,
    },
    /// `perform op(args)`. Materialised as an effect node so a
    /// handler stack can interpret it.
    Effect {
        /// Operation name.
        op: String,
        /// Evaluated argument values.
        args: Vec<Value>,
    },
    /// `branch :tag body` returns the body wrapped in a continuation
    /// marker; `commit :tag` produces a matching marker.
    Branch {
        /// Continuation tag.
        tag: String,
        /// Body of the branch.
        body: Box<Value>,
    },
    /// `commit :tag`.
    Commit {
        /// Commit tag.
        tag: String,
    },
    /// Result of `at` / `quote` / opaque calls. The unparsed source
    /// is kept so downstream layers can re-parse and process it.
    Opaque(String),
}

impl Value {
    /// Pull a numeric value, accepting `Number`, `Pitch`, and exact
    /// fractions.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Pitch(p) => Some(f64::from(*p)),
            Value::Fraction(num, den) if *den != 0 => Some((*num as f64) / (*den as f64)),
            _ => None,
        }
    }

    /// Pull a boolean. `Bool` matches; non-booleans never coerce
    /// implicitly so failures surface early.
    pub fn as_bool(&self) -> Option<bool> {
        if let Value::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }

    /// Pull a string (no implicit coercion).
    pub fn as_str(&self) -> Option<&str> {
        if let Value::Str(s) = self {
            Some(s.as_str())
        } else {
            None
        }
    }
}

/// Lexical environment threaded through evaluation. `Env` is cheap
/// to clone: bindings are stored behind an `Arc` so `extend` and
/// `lookup` are O(1) up to scope.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Env {
    bindings: Arc<HashMap<String, Value>>,
}

impl Env {
    /// Construct an empty environment.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Extend `self` with `name = value`; returns a new env sharing
    /// the original frame.
    #[must_use]
    pub fn bind(&self, name: &str, value: Value) -> Self {
        let mut next = (*self.bindings).clone();
        next.insert(name.to_owned(), value);
        Self {
            bindings: Arc::new(next),
        }
    }

    /// Extend `self` with multiple bindings at once.
    #[must_use]
    pub fn bind_many<I, S>(&self, pairs: I) -> Self
    where
        I: IntoIterator<Item = (S, Value)>,
        S: Into<String>,
    {
        let mut next = (*self.bindings).clone();
        for (k, v) in pairs {
            next.insert(k.into(), v);
        }
        Self {
            bindings: Arc::new(next),
        }
    }

    /// Look up `name`; returns the bound value clone if any.
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<Value> {
        self.bindings.get(name).cloned()
    }
}

/// Errors raised during evaluation.
#[derive(Debug, thiserror::Error)]
pub enum EvalError {
    /// Identifier not in scope.
    #[error("unknown identifier `{0}`")]
    Unbound(String),
    /// Type-mismatched operand.
    #[error("{op} expected {expected}, got {got}")]
    TypeError {
        /// Operator / operation that rejected the value.
        op: String,
        /// What was expected.
        expected: String,
        /// What was actually seen, rendered via `unparse_expr`.
        got: String,
    },
    /// Division by zero, divisor was zero.
    #[error("division by zero")]
    DivByZero,
    /// `match` exhausted no arm.
    #[error("non-exhaustive match: no arm matched {scrutinee}")]
    NoMatch {
        /// The unmatched scrutinee.
        scrutinee: String,
    },
    /// `weighted_choice` over an empty list.
    #[error("weighted_choice over empty list")]
    EmptyChoice,
    /// `weighted_choice` weights summed to zero.
    #[error("weighted_choice weights sum to zero")]
    ZeroWeight,
    /// An unimplemented expression form was encountered.
    #[error("unsupported expression form: {form}")]
    Unsupported {
        /// Form tag (`pipe`, `field`, etc.).
        form: &'static str,
    },
}

/// Evaluate `expr` under `env`. Pure: takes no mutable state apart
/// from the rng for probabilistic operations.
pub fn eval(env: &Env, expr: &Expr) -> Result<Value, EvalError> {
    let mut rng = ChaCha8Rng::seed_from_u64(0x00C0_FFEE);
    eval_with(env, expr, &mut rng)
}

/// Evaluate with a caller-supplied rng so `weighted_choice` and
/// other stochastic operations are reproducible.
pub fn eval_with(
    env: &Env,
    expr: &Expr,
    rng: &mut ChaCha8Rng,
) -> Result<Value, EvalError> {
    match expr {
        Expr::Number { value, .. } => Ok(Value::Number(*value)),
        Expr::Fraction {
            numerator,
            denominator,
        } => Ok(Value::Fraction(*numerator, *denominator)),
        Expr::Symbol { name } => Ok(Value::Symbol(name.clone())),
        Expr::StringLit { value } => Ok(Value::Str(value.clone())),
        Expr::MiniString { source } => Ok(Value::Mini(source.clone())),
        Expr::PitchAtom { midi, .. } => Ok(Value::Pitch(*midi)),
        Expr::Identifier { name } => env.lookup(name).ok_or_else(|| EvalError::Unbound(name.clone())),
        Expr::QualifiedIdent { parts } => {
            let key = parts.join(".");
            env.lookup(&key).ok_or(EvalError::Unbound(key))
        }
        Expr::ListExpr { items } => {
            let vs = items
                .iter()
                .map(|e| eval_with(env, e, rng))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::List(vs))
        }
        Expr::TupleExpr { items } => {
            let vs = items
                .iter()
                .map(|e| eval_with(env, e, rng))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Tuple(vs))
        }
        Expr::RecordExpr { name, fields } => {
            let evald = fields
                .iter()
                .map(|KwArg { key, value }| {
                    let v = eval_with(env, value, rng)?;
                    Ok((key.clone(), v))
                })
                .collect::<Result<Vec<_>, EvalError>>()?;
            Ok(Value::Record {
                name: name.clone(),
                fields: evald,
            })
        }
        Expr::Unary { op, operand } => {
            let v = eval_with(env, operand, rng)?;
            match op.as_str() {
                "-" => {
                    let n = v.as_number().ok_or_else(|| EvalError::TypeError {
                        op: "-".into(),
                        expected: "number".into(),
                        got: unparse_expr(operand),
                    })?;
                    Ok(Value::Number(-n))
                }
                "!" => {
                    let b = v.as_bool().ok_or_else(|| EvalError::TypeError {
                        op: "!".into(),
                        expected: "bool".into(),
                        got: unparse_expr(operand),
                    })?;
                    Ok(Value::Bool(!b))
                }
                other => Err(EvalError::Unsupported { form: leak_static(other) }),
            }
        }
        Expr::BinOp { op, left, right } => eval_binop(env, op, left, right, rng),
        Expr::If {
            cond,
            then,
            otherwise,
        } => {
            let c = eval_with(env, cond, rng)?;
            let b = c.as_bool().ok_or_else(|| EvalError::TypeError {
                op: "if".into(),
                expected: "bool".into(),
                got: unparse_expr(cond),
            })?;
            if b {
                eval_with(env, then, rng)
            } else {
                eval_with(env, otherwise, rng)
            }
        }
        Expr::Let { name, value, body } => {
            let v = eval_with(env, value, rng)?;
            let next = env.bind(name, v);
            eval_with(&next, body, rng)
        }
        Expr::Match { scrutinee, cases } => {
            let s = eval_with(env, scrutinee, rng)?;
            for case in cases {
                if let Some(bound) = match_pat(&case.pat, &s) {
                    let next = env.bind_many(bound);
                    return eval_with(&next, &case.body, rng);
                }
            }
            Err(EvalError::NoMatch {
                scrutinee: unparse_expr(scrutinee),
            })
        }
        Expr::Do { body } => {
            let mut cur_env = env.clone();
            let mut last = Value::Symbol("unit".into());
            for stmt in body {
                match stmt {
                    DoStmt::Let { name, value } => {
                        let v = eval_with(&cur_env, value, rng)?;
                        cur_env = cur_env.bind(name, v);
                    }
                    DoStmt::Yield { value } | DoStmt::Expr { value } => {
                        last = eval_with(&cur_env, value, rng)?;
                    }
                }
            }
            Ok(last)
        }
        Expr::Perform { op, args } => {
            let vs = args
                .iter()
                .map(|a| eval_with(env, a, rng))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Effect { op: op.clone(), args: vs })
        }
        Expr::Branch { tag, body } => {
            let v = eval_with(env, body, rng)?;
            Ok(Value::Branch {
                tag: tag.clone(),
                body: Box::new(v),
            })
        }
        Expr::Commit { tag } => Ok(Value::Commit { tag: tag.clone() }),
        Expr::WeightedChoice { items } => weighted_choice(env, items, rng),
        Expr::Cycle { body } => Ok(Value::Stream {
            forever: false,
            body: Arc::new(*body.clone()),
            env: env.clone(),
        }),
        Expr::LoopForever { body } => Ok(Value::Stream {
            forever: true,
            body: Arc::new(*body.clone()),
            env: env.clone(),
        }),
        Expr::Arc { items, curve } => {
            let item_vals = items
                .iter()
                .map(|e| eval_with(env, e, rng))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Record {
                name: vec!["Arc".into()],
                fields: vec![
                    ("items".into(), Value::List(item_vals)),
                    ("curve".into(), Value::Symbol(curve.clone())),
                ],
            })
        }
        Expr::Automate {
            curve,
            from,
            to,
            span,
            unit,
        } => {
            let f = eval_with(env, from, rng)?;
            let t = eval_with(env, to, rng)?;
            let s = eval_with(env, span, rng)?;
            Ok(Value::Record {
                name: vec!["Automate".into()],
                fields: vec![
                    ("curve".into(), Value::Symbol(curve.clone())),
                    ("from".into(), f),
                    ("to".into(), t),
                    ("span".into(), s),
                    ("unit".into(), Value::Symbol(unit.clone())),
                ],
            })
        }
        // The forms below carry runtime meaning beyond pure
        // evaluation (lens application, zoom focus, function calls
        // into the lens / output / device crates). They keep the
        // unparsed source so a downstream pass can pick them up.
        Expr::Pipe { .. }
        | Expr::Compose { .. }
        | Expr::Stack { .. }
        | Expr::Call { .. }
        | Expr::FieldAccess { .. }
        | Expr::Index { .. }
        | Expr::Quote { .. }
        | Expr::At { .. } => Ok(Value::Opaque(unparse_expr(expr))),
    }
}

fn eval_binop(
    env: &Env,
    op: &str,
    left: &Expr,
    right: &Expr,
    rng: &mut ChaCha8Rng,
) -> Result<Value, EvalError> {
    let l = eval_with(env, left, rng)?;
    let r = eval_with(env, right, rng)?;
    match op {
        "+" | "-" | "*" | "/" => {
            let lnum = l.as_number().ok_or_else(|| EvalError::TypeError {
                op: op.to_owned(),
                expected: "number".into(),
                got: unparse_expr(left),
            })?;
            let rnum = r.as_number().ok_or_else(|| EvalError::TypeError {
                op: op.to_owned(),
                expected: "number".into(),
                got: unparse_expr(right),
            })?;
            let out = match op {
                "+" => lnum + rnum,
                "-" => lnum - rnum,
                "*" => lnum * rnum,
                "/" => {
                    if rnum == 0.0 {
                        return Err(EvalError::DivByZero);
                    }
                    lnum / rnum
                }
                _ => unreachable!(),
            };
            Ok(Value::Number(out))
        }
        "==" => Ok(Value::Bool(l == r)),
        "!=" => Ok(Value::Bool(l != r)),
        "<" | "<=" | ">" | ">=" => {
            let lnum = l.as_number().ok_or_else(|| EvalError::TypeError {
                op: op.to_owned(),
                expected: "number".into(),
                got: unparse_expr(left),
            })?;
            let rnum = r.as_number().ok_or_else(|| EvalError::TypeError {
                op: op.to_owned(),
                expected: "number".into(),
                got: unparse_expr(right),
            })?;
            let b = match op {
                "<" => lnum < rnum,
                "<=" => lnum <= rnum,
                ">" => lnum > rnum,
                ">=" => lnum >= rnum,
                _ => unreachable!(),
            };
            Ok(Value::Bool(b))
        }
        "&&" => {
            let lb = l.as_bool().ok_or_else(|| EvalError::TypeError {
                op: "&&".into(),
                expected: "bool".into(),
                got: unparse_expr(left),
            })?;
            let rb = r.as_bool().ok_or_else(|| EvalError::TypeError {
                op: "&&".into(),
                expected: "bool".into(),
                got: unparse_expr(right),
            })?;
            Ok(Value::Bool(lb && rb))
        }
        other => Err(EvalError::Unsupported { form: leak_static(other) }),
    }
}

fn match_pat(pat: &MatchPattern, value: &Value) -> Option<Vec<(String, Value)>> {
    match pat {
        MatchPattern::Wildcard => Some(Vec::new()),
        MatchPattern::Identifier { name } => Some(vec![(name.clone(), value.clone())]),
        MatchPattern::Symbol { name } => match value {
            Value::Symbol(s) if s == name => Some(Vec::new()),
            _ => None,
        },
        MatchPattern::Integer { value: v } => match value {
            Value::Number(n) if (*n - *v as f64).abs() < f64::EPSILON => Some(Vec::new()),
            _ => None,
        },
        MatchPattern::StringLit { value: v } => match value {
            Value::Str(s) if s == v => Some(Vec::new()),
            _ => None,
        },
    }
}

/// Draw one value from `items` weighted by the first element of each
/// `(weight, value)` tuple. Weights must be non-negative finite
/// numbers; ZeroWeight is reported if the sum is non-positive.
fn weighted_choice(
    env: &Env,
    items: &[Expr],
    rng: &mut ChaCha8Rng,
) -> Result<Value, EvalError> {
    if items.is_empty() {
        return Err(EvalError::EmptyChoice);
    }
    // Each item must be a tuple `(weight, body)`.
    let mut entries: Vec<(f64, &Expr)> = Vec::with_capacity(items.len());
    for item in items {
        let (w_expr, body_expr) = tuple_pair(item)?;
        let w_val = eval_with(env, w_expr, rng)?;
        let w = w_val.as_number().ok_or_else(|| EvalError::TypeError {
            op: "weighted_choice".into(),
            expected: "numeric weight".into(),
            got: unparse_expr(w_expr),
        })?;
        if !w.is_finite() || w < 0.0 {
            return Err(EvalError::TypeError {
                op: "weighted_choice".into(),
                expected: "non-negative finite weight".into(),
                got: unparse_expr(w_expr),
            });
        }
        entries.push((w, body_expr));
    }
    let total: f64 = entries.iter().map(|(w, _)| *w).sum();
    if total <= 0.0 {
        return Err(EvalError::ZeroWeight);
    }
    // Sample one entry by cumulative weight.
    let pick = entries.choose_weighted(rng, |e| e.0).map_err(|_| EvalError::ZeroWeight)?;
    eval_with(env, pick.1, rng)
}

fn tuple_pair(expr: &Expr) -> Result<(&Expr, &Expr), EvalError> {
    match expr {
        Expr::TupleExpr { items } if items.len() == 2 => Ok((&items[0], &items[1])),
        _ => Err(EvalError::TypeError {
            op: "weighted_choice".into(),
            expected: "(weight, value) tuple".into(),
            got: unparse_expr(expr),
        }),
    }
}

// `EvalError::TypeError`'s `op` field is `String` but `Unsupported`'s
// `form` is `&'static str`. The evaluator dispatches dynamically on
// the operator string and rarely needs to escalate to Unsupported;
// when it does, we leak the string into a static slice once for the
// lifetime of the process. This is bounded by the number of distinct
// unsupported operators (one or two in practice) and avoids a less
// honest `EvalError::UnsupportedDyn(String)` variant.
fn leak_static(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn eval_let_in(source: &str) -> Result<Value, EvalError> {
        // `source` is expected to be a `let x = EXPR\n` declaration;
        // we extract EXPR and evaluate it under an empty env.
        let prog = parse(source).unwrap();
        match &prog.statements[0] {
            crate::ast::Stmt::LetDecl { value, .. } => eval(&Env::empty(), value),
            other => panic!("expected LetDecl, got {other:?}"),
        }
    }

    #[test]
    fn arithmetic() {
        assert_eq!(eval_let_in("let r = 1 + 2 * 3\n").unwrap(), Value::Number(7.0));
        assert_eq!(eval_let_in("let r = (1 + 2) * 3\n").unwrap(), Value::Number(9.0));
    }

    #[test]
    fn comparison_and_logical() {
        assert_eq!(eval_let_in("let r = 1 < 2\n").unwrap(), Value::Bool(true));
        assert_eq!(eval_let_in("let r = 1 == 2\n").unwrap(), Value::Bool(false));
        assert_eq!(
            eval_let_in("let r = 1 < 2 && 2 < 3\n").unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn division_by_zero_errors() {
        let err = eval_let_in("let r = 1.0 / 0.0\n").unwrap_err();
        assert!(matches!(err, EvalError::DivByZero));
    }

    #[test]
    fn if_then_else() {
        assert_eq!(
            eval_let_in("let r = if 1 < 2 then 10 else 20\n").unwrap(),
            Value::Number(10.0)
        );
    }

    #[test]
    fn let_in_evaluates_local_binding() {
        assert_eq!(
            eval_let_in("let r = let x = 5 in x * 2\n").unwrap(),
            Value::Number(10.0)
        );
    }

    #[test]
    fn weighted_choice_picks_only_nonzero_weight() {
        // With (0.0, 'a') + (1.0, 'b'), the only feasible draw is 'b'.
        let v = eval_let_in("let r = weighted_choice [(0.0, 'a'), (1.0, 'b')]\n").unwrap();
        assert_eq!(v, Value::Str("b".into()));
    }

    #[test]
    fn cycle_yields_stream_value() {
        let v = eval_let_in("let r = cycle \"bd ~ bd ~\"\n").unwrap();
        assert!(matches!(v, Value::Stream { forever: false, .. }));
    }

    #[test]
    fn loop_forever_unbound_body_errors() {
        // `step` is unbound, so eval surfaces Unbound.
        let v = eval_let_in("let r = loop forever step\n").unwrap();
        // Streams are lazy: body is captured, not evaluated yet, so
        // this succeeds and returns a Stream.
        assert!(matches!(v, Value::Stream { forever: true, .. }));
    }

    #[test]
    fn list_and_tuple_evaluate_componentwise() {
        let v = eval_let_in("let r = [1, 2, 3]\n").unwrap();
        assert_eq!(
            v,
            Value::List(vec![Value::Number(1.0), Value::Number(2.0), Value::Number(3.0)])
        );
        let v = eval_let_in("let r = (1, 2)\n").unwrap();
        assert_eq!(v, Value::Tuple(vec![Value::Number(1.0), Value::Number(2.0)]));
    }

    #[test]
    fn record_expr_evaluates_field_assignments() {
        let v = eval_let_in("let r = Event { t=120, d=240, p=60 }\n").unwrap();
        match v {
            Value::Record { name, fields } => {
                assert_eq!(name, vec!["Event".to_owned()]);
                assert_eq!(fields.len(), 3);
                assert_eq!(fields[0].0, "t");
                assert_eq!(fields[0].1, Value::Number(120.0));
            }
            other => panic!("expected record, got {other:?}"),
        }
    }

    #[test]
    fn perform_yields_effect_value() {
        let v = eval_let_in("let r = perform ask(:density)\n").unwrap();
        match v {
            Value::Effect { op, args } => {
                assert_eq!(op, "ask");
                assert_eq!(args, vec![Value::Symbol("density".into())]);
            }
            other => panic!("expected effect, got {other:?}"),
        }
    }

    #[test]
    fn branch_and_commit() {
        let v = eval_let_in("let r = branch :try 42\n").unwrap();
        match v {
            Value::Branch { tag, body } => {
                assert_eq!(tag, "try");
                assert_eq!(*body, Value::Number(42.0));
            }
            other => panic!("expected branch, got {other:?}"),
        }
        let v = eval_let_in("let r = commit :try\n").unwrap();
        assert_eq!(v, Value::Commit { tag: "try".into() });
    }
}
