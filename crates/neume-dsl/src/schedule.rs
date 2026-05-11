//! Schedule a parsed `Program` into concrete MIDI patterns.
//!
//! This module materialises the subset of the DSL surface that
//! resolves directly to `neume_core::Pattern` without a runtime
//! evaluator: directives that bind project-wide tempo and ticks,
//! voice declarations whose body is a mini-notation literal, and
//! the section bindings that arrange voices over bar ranges.
//!
//! Voice bodies that need an evaluator (lens application via `|>`,
//! identifier dereferences, calls, branches, ...) are surfaced via
//! [`ScheduleError::UnschedulableVoiceBody`] so callers can either
//! drive the pre-evaluated subset from here or signal back to the
//! user that an expression form falls outside this materialiser.

use std::collections::BTreeMap;

use neume_core::Pattern;
use thiserror::Error;

use crate::ast::{BarRange, Expr, Program, SectionUnit, Stmt};
use crate::mini::{MiniError, MiniOptions, parse_mini};

/// Default tempo, in beats per minute.
pub const DEFAULT_BPM: f64 = 120.0;

/// Default pulses per quarter.
pub const DEFAULT_PPQ: u32 = 480;

/// Number of beats in one bar that the scheduler assumes when a
/// piece does not declare a different meter. Today the meter axis is
/// not yet materialised; downstream consumers may multiply through
/// against their own meter.
pub const BEATS_PER_BAR: u32 = 4;

/// A scheduled section: which voices play across which bars under
/// which strategy and scene.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionPlan {
    /// Section identifier.
    pub name: String,
    /// Time-unit of the range; `None` for `free`.
    pub unit: SectionUnit,
    /// `[start, end)` range in the chosen unit; `None` for `free`.
    pub range: Option<BarRange>,
    /// Voice clause: explicit list, `all`, or absent.
    pub voices: crate::ast::SectionVoices,
    /// Strategy identifier (empty when omitted).
    pub strategy: String,
    /// Scene identifier (empty when omitted).
    pub scene: String,
}

/// A fully-resolved schedule for a parsed program.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    /// Tempo in BPM, from `@bpm` or [`DEFAULT_BPM`].
    pub bpm: f64,
    /// Pulses per quarter, from `@ppq` or [`DEFAULT_PPQ`].
    pub ppq: u32,
    /// Voice name -> rendered Pattern.
    pub voices: BTreeMap<String, Pattern>,
    /// Section plans in source order.
    pub sections: Vec<SectionPlan>,
}

/// Errors raised by [`schedule`].
#[derive(Debug, Error)]
pub enum ScheduleError {
    /// A voice body is not a mini-notation literal.
    #[error("voice `{voice}` has an unschedulable body: {form}")]
    UnschedulableVoiceBody {
        /// Voice name.
        voice: String,
        /// Short form-tag of the body (e.g. `pipe`, `ident`, `call`).
        form: &'static str,
    },
    /// A mini-notation literal failed to parse.
    #[error("voice `{voice}`: {source}")]
    Mini {
        /// Voice name.
        voice: String,
        /// Inner mini-parser error.
        #[source]
        source: MiniError,
    },
    /// A `@bpm` directive carried something other than a positive number.
    #[error("`@bpm` requires a positive number, got {got}")]
    BadBpm {
        /// Best-effort string rendering of the offending value.
        got: String,
    },
    /// A `@ppq` directive carried something other than a positive integer.
    #[error("`@ppq` requires a positive integer, got {got}")]
    BadPpq {
        /// Best-effort string rendering of the offending value.
        got: String,
    },
}

/// Walk a parsed Program and materialise every mini-string voice
/// into a Pattern keyed by voice name; collect every section binding
/// into a `SectionPlan`; pick up `@bpm` / `@ppq` directives along the
/// way. Other top-level statements (theory, bus, device, surface,
/// mapping, lens, let, import, export, module, cue, on_cue,
/// constraint, zoom, hook, album, macro, mod, send, scene, improv)
/// are recorded only insofar as they affect downstream voice/section
/// rendering, which today means they are visible but skipped.
pub fn schedule(prog: &Program) -> Result<Schedule, ScheduleError> {
    let mut bpm = DEFAULT_BPM;
    let mut ppq = DEFAULT_PPQ;
    let mut voices: BTreeMap<String, Pattern> = BTreeMap::new();
    let mut sections: Vec<SectionPlan> = Vec::new();

    for stmt in &prog.statements {
        match stmt {
            Stmt::Directive { name, value } => match name.as_str() {
                "@bpm" => bpm = expect_positive_f64(value).ok_or_else(|| {
                    ScheduleError::BadBpm {
                        got: render_expr(value),
                    }
                })?,
                "@ppq" => {
                    ppq = expect_positive_u32(value).ok_or_else(|| {
                        ScheduleError::BadPpq {
                            got: render_expr(value),
                        }
                    })?;
                }
                _ => {}
            },
            Stmt::VoiceDecl { name, bus, body } => {
                let mini_source = match body {
                    Expr::MiniString { source } => source.clone(),
                    other => {
                        return Err(ScheduleError::UnschedulableVoiceBody {
                            voice: name.clone(),
                            form: expr_form_tag(other),
                        });
                    }
                };
                let channel = channel_for_bus(bus);
                let opts = MiniOptions {
                    duration_bars: 1,
                    ppq,
                    velocity: 100,
                    channel,
                    name: name.as_str(),
                };
                let pattern = parse_mini(&mini_source, &opts).map_err(|e| ScheduleError::Mini {
                    voice: name.clone(),
                    source: e,
                })?;
                voices.insert(name.clone(), pattern);
            }
            Stmt::SectionDecl {
                name,
                unit,
                range,
                voices: vs,
                strategy,
                scene,
                ..
            } => sections.push(SectionPlan {
                name: name.clone(),
                unit: *unit,
                range: *range,
                voices: vs.clone(),
                strategy: strategy.clone(),
                scene: scene.clone(),
            }),
            _ => {}
        }
    }

    Ok(Schedule {
        bpm,
        ppq,
        voices,
        sections,
    })
}

/// Channel-9 (zero-indexed) is the General MIDI percussion channel.
/// Buses named `drums`, `perc`, or `percussion` route there; all
/// other buses default to channel 0. The mapping is intentionally
/// minimal: device-aware channel resolution lands once
/// `neume_devices` ChannelLayout is wired through.
fn channel_for_bus(bus: &str) -> u8 {
    match bus {
        "drums" | "perc" | "percussion" => 9,
        _ => 0,
    }
}

fn expect_positive_f64(e: &Expr) -> Option<f64> {
    match e {
        Expr::Number { value, .. } if *value > 0.0 => Some(*value),
        _ => None,
    }
}

fn expect_positive_u32(e: &Expr) -> Option<u32> {
    match e {
        Expr::Number { value, .. } if *value > 0.0 && value.fract() == 0.0 => {
            let truncated = value.trunc();
            if truncated <= f64::from(u32::MAX) {
                Some(truncated as u32)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn render_expr(e: &Expr) -> String {
    crate::unparse::unparse_expr(e)
}

fn expr_form_tag(e: &Expr) -> &'static str {
    match e {
        Expr::PitchAtom { .. } => "pitch",
        Expr::Number { .. } => "number",
        Expr::Fraction { .. } => "fraction",
        Expr::Symbol { .. } => "symbol",
        Expr::MiniString { .. } => "mini",
        Expr::StringLit { .. } => "string",
        Expr::Identifier { .. } => "ident",
        Expr::Pipe { .. } => "pipe",
        Expr::Compose { .. } => "compose",
        Expr::Stack { .. } => "stack",
        Expr::BinOp { .. } => "binop",
        Expr::Unary { .. } => "unary",
        Expr::Call { .. } => "call",
        Expr::FieldAccess { .. } => "field",
        Expr::Index { .. } => "index",
        Expr::ListExpr { .. } => "list",
        Expr::TupleExpr { .. } => "tuple",
        Expr::QualifiedIdent { .. } => "qualified",
        Expr::If { .. } => "if",
        Expr::Let { .. } => "let_in",
        Expr::Match { .. } => "match",
        Expr::Do { .. } => "do",
        Expr::Quote { .. } => "quote",
        Expr::At { .. } => "at",
        Expr::Perform { .. } => "perform",
        Expr::Branch { .. } => "branch",
        Expr::Commit { .. } => "commit",
        Expr::Arc { .. } => "arc",
        Expr::Automate { .. } => "automate",
        Expr::LoopForever { .. } => "loop",
        Expr::Cycle { .. } => "cycle",
        Expr::WeightedChoice { .. } => "weighted_choice",
        Expr::RecordExpr { .. } => "record",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn mini_voice_schedules() {
        let prog = parse("@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert!((sched.bpm - 120.0).abs() < f64::EPSILON);
        assert_eq!(sched.ppq, DEFAULT_PPQ);
        let kick = sched.voices.get("kick").expect("kick scheduled");
        assert!(!kick.events().is_empty(), "kick has events");
    }

    #[test]
    fn ppq_directive_overrides_default() {
        let prog = parse("@ppq 960\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.ppq, 960);
    }

    #[test]
    fn section_plan_is_recorded_in_source_order() {
        let src = "voice k on drums = \"bd\"\nvoice s on drums = \"sd\"\n\
                   section 'A' bars 0..16 voices [k]\n\
                   section 'B' cycles 16..32 voices [s] strategy basic\n";
        let prog = parse(src).unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.sections.len(), 2);
        assert_eq!(sched.sections[0].name, "A");
        assert_eq!(sched.sections[0].unit, SectionUnit::Bars);
        assert_eq!(sched.sections[1].unit, SectionUnit::Cycles);
        assert_eq!(sched.sections[1].strategy, "basic");
    }

    #[test]
    fn pipe_voice_body_is_unschedulable() {
        let prog =
            parse("voice k on drums = \"bd\" |> humanize\n").unwrap();
        let err = schedule(&prog).unwrap_err();
        match err {
            ScheduleError::UnschedulableVoiceBody { voice, form } => {
                assert_eq!(voice, "k");
                assert_eq!(form, "pipe");
            }
            other => panic!("expected UnschedulableVoiceBody, got {other:?}"),
        }
    }

    #[test]
    fn negative_bpm_errors() {
        let prog = parse("@bpm -10\nvoice k on drums = \"bd\"\n").unwrap();
        let err = schedule(&prog).unwrap_err();
        match err {
            ScheduleError::BadBpm { .. } => {}
            other => panic!("expected BadBpm, got {other:?}"),
        }
    }

    #[test]
    fn drums_bus_uses_gm_percussion_channel() {
        let prog = parse("voice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        let kick = sched.voices.get("k").unwrap();
        for ev in kick.events() {
            assert_eq!(ev.channel, 9);
        }
    }

    #[test]
    fn other_bus_uses_channel_zero() {
        let prog = parse("voice lead on synth = \"60 62 64\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("lead").unwrap();
        for ev in pat.events() {
            assert_eq!(ev.channel, 0);
        }
    }
}
