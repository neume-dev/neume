//! Stage composition lifecycle effects for an application to publish after success.

use std::fmt;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::ast::{Program, Span, Stmt};
use crate::eval::{Env, EvalError, HandlerStack, Value, eval_with_handlers};

/// Operation for which a host is accepting a composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookPhase {
    /// An execution-bearing compile or accepted editor revision.
    Compile,
    /// An explicit composition load.
    Load,
    /// A composition or project save.
    Save,
    /// An export using the composition.
    Export,
}

impl HookPhase {
    /// The directive for this phase, including its `@`.
    #[must_use]
    pub const fn directive(self) -> &'static str {
        match self {
            Self::Compile => "@on_compile",
            Self::Load => "@on_load",
            Self::Save => "@on_save",
            Self::Export => "@on_export",
        }
    }
}

impl fmt::Display for HookPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.directive())
    }
}

/// A typed failure while staging a lifecycle block.
#[derive(Debug, thiserror::Error)]
#[error("{phase}: {detail}")]
pub struct HookError {
    /// Hook whose body failed.
    pub phase: HookPhase,
    /// Body statement responsible for the diagnostic.
    pub span: Span,
    /// Evaluation or capability diagnostic.
    pub detail: String,
}

/// Reports for one host operation. The caller consumes them only after success.
#[derive(Debug, Default)]
pub struct HookPlan(Vec<(HookPhase, String)>);

impl HookPlan {
    /// Evaluate the requested phases in caller order and blocks in source order.
    ///
    /// Each block has its own lexical scope and reproduces the same choices for
    /// the same source. `perform report('text')` collects a notice and `perform
    /// require(condition, 'text')` rejects a false condition. If any block fails,
    /// no plan is returned, including notices from earlier phases.
    ///
    /// # Errors
    ///
    /// Returns the first matching block's unsupported statement, invalid effect,
    /// failed requirement, or expression evaluation error.
    pub fn stage(program: &Program, phases: &[HookPhase]) -> Result<Self, HookError> {
        let mut reports = Vec::new();
        for &phase in phases {
            for stmt in &program.statements {
                let Stmt::HookDecl { event, body, .. } = stmt else {
                    continue;
                };
                if event == phase.directive() {
                    reports.extend(
                        stage_body(body, phase)?
                            .into_iter()
                            .map(|notice| (phase, notice)),
                    );
                }
            }
        }
        Ok(Self(reports))
    }

    /// Whether this operation staged any reports.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Publish the plan once, in its evaluation order.
    pub fn emit(self, mut report: impl FnMut(HookPhase, String)) {
        for (phase, notice) in self.0 {
            report(phase, notice);
        }
    }
}

fn stage_body(body: &[Stmt], phase: HookPhase) -> Result<Vec<String>, HookError> {
    let mut env =
        Env::empty().bind_many([("true", Value::Bool(true)), ("false", Value::Bool(false))]);
    let mut rng = ChaCha8Rng::seed_from_u64(0x00C0_FFEE);
    let mut handlers = HandlerStack::lifecycle();
    for stmt in body {
        let Stmt::LetDecl { name, value, .. } = stmt else {
            return Err(HookError {
                phase,
                span: stmt.span(),
                detail: "expected a local `let` binding".into(),
            });
        };
        let value = eval_with_handlers(&env, value, &mut rng, &mut handlers).map_err(|error| {
            HookError {
                phase,
                span: stmt.span(),
                detail: error.to_string(),
            }
        })?;
        env = env.bind(name, value);
    }
    Ok(handlers.into_hook_notices())
}

pub(crate) fn dispatch_hook_effect(
    op: &str,
    args: &[Value],
    reports: &mut Vec<String>,
) -> Result<(), EvalError> {
    let detail = match (op, args) {
        ("report", [Value::Str(message)]) => {
            reports.push(message.clone());
            return Ok(());
        }
        ("require", [Value::Bool(true), Value::Str(_)]) => return Ok(()),
        ("require", [Value::Bool(false), Value::Str(message)]) => message.clone(),
        ("report", _) => "expected one single-quoted text argument".into(),
        ("require", _) => "expected a boolean condition and single-quoted text".into(),
        _ => "unknown lifecycle effect; available effects are `report` and `require`".into(),
    };
    Err(EvalError::LifecycleEffect {
        op: op.into(),
        detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_blocks_and_effects_are_ordered_by_phase_then_source() {
        let parsed = crate::parse(
            r"
@on_load
    let message = 'loaded'
    let notice = perform report(message)

@on_compile
    let first = if 1 < 2 then perform report('first') else perform report('unreachable')
    let check = perform require(1 < 2, 'invalid math')
    let second = perform report('second')

@on_compile
    let notice = perform report('third')
",
        )
        .unwrap();
        let plan = HookPlan::stage(&parsed, &[HookPhase::Compile, HookPhase::Load]).unwrap();
        let mut actual = Vec::new();
        plan.emit(|phase, notice| actual.push((phase, notice)));
        assert_eq!(
            actual,
            [
                (HookPhase::Compile, "first".into()),
                (HookPhase::Compile, "second".into()),
                (HookPhase::Compile, "third".into()),
                (HookPhase::Load, "loaded".into()),
            ]
        );
    }

    #[test]
    fn requirement_failure_discards_any_earlier_reports() {
        let parsed = crate::parse("@on_compile\n    let notice = perform report('early')\n\n@on_export\n    let check = perform require(false, 'blocked')\n").unwrap();
        let error = HookPlan::stage(&parsed, &[HookPhase::Compile, HookPhase::Export]).unwrap_err();
        assert_eq!(error.phase, HookPhase::Export);
        assert_eq!(error.detail, "perform require: blocked");
        assert!(!error.span.is_empty());
    }

    #[test]
    fn nested_do_keeps_reports_from_intermediate_expressions() {
        let parsed = crate::parse(
            "@on_compile\n    let notices = do\n        perform report('first')\n        perform require(1 < 2, 'blocked')\n        yield perform report('second')\n\nvoice lead on synth = \"60\"\n",
        ).unwrap();
        let plan = HookPlan::stage(&parsed, &[HookPhase::Compile]).unwrap();
        let mut reports = Vec::new();
        plan.emit(|_, message| reports.push(message));
        assert_eq!(reports, ["first", "second"]);
    }

    #[test]
    fn unsupported_actions_and_wrong_types_are_errors_only_when_run() {
        for expression in [
            "perform write_file('outside.neu')",
            "perform report(8)",
            "perform require(1, 'bad condition')",
            "write_file('outside.neu')",
        ] {
            let parsed =
                crate::parse(&format!("@on_save\n    let result = {expression}\n")).unwrap();
            assert!(
                HookPlan::stage(&parsed, &[HookPhase::Load])
                    .unwrap()
                    .is_empty()
            );
            assert!(HookPlan::stage(&parsed, &[HookPhase::Save]).is_err());
        }
    }

    #[test]
    fn checked_in_pure_value_hooks_are_valid() {
        let source = include_str!("../../../examples/small/directives/hooks_demo.neu");
        let parsed = crate::parse(source).unwrap();
        assert!(
            HookPlan::stage(
                &parsed,
                &[
                    HookPhase::Compile,
                    HookPhase::Load,
                    HookPhase::Export,
                    HookPhase::Save
                ]
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn imported_modules_do_not_register_implicit_hooks() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("other.neu"),
            "@on_load\n    let notice = perform report('imported')\n",
        )
        .unwrap();
        let parsed = crate::parse(
            "import 'other.neu'\n\n@on_load\n    let notice = perform report('root')\n",
        )
        .unwrap();
        let resolved = crate::resolver::resolve_imports(&parsed, dir.path()).unwrap();
        let plan = HookPlan::stage(&resolved, &[HookPhase::Load]).unwrap();
        let mut actual = Vec::new();
        plan.emit(|_, notice| actual.push(notice));
        assert_eq!(actual, ["root"]);
    }
}
