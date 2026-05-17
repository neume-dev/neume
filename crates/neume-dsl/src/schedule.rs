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
use neume_core::ticks::Ticks;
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

/// One materialised `automate :curve from FROM to TO over SPAN UNIT`
/// expression. `points` is the sampled CC stream the launcher fires
/// when the owning voice's clip fires.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutomationPlan {
    /// Curve identifier from the source (`:linear`, `:exp`, ...).
    pub curve: String,
    /// Starting value (0..=127 after clamping).
    pub from: f64,
    /// Ending value (0..=127 after clamping).
    pub to: f64,
    /// Total span in ticks.
    pub span_ticks: Ticks,
    /// Sample points the launcher fires. `(tick_offset, value)`.
    pub points: Vec<(Ticks, u8)>,
    /// CC number (default 1 = mod wheel).
    pub cc: u8,
}

/// One `mod name = lfo freq=F shape=S depth=D` declaration, evaluated.
/// The live runtime samples the LFO once per audio block and emits
/// CC events at the configured CC.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModulationPlan {
    /// LFO frequency in Hz.
    pub freq_hz: f64,
    /// Waveform identifier: `"sine"`, `"saw"`, `"triangle"`,
    /// `"square"`, or `"random"`. Anything unrecognised falls back
    /// to a sine wave.
    pub shape: String,
    /// Modulation depth `[0.0, 1.0]`; scales the LFO's amplitude.
    pub depth: f64,
    /// Target CC number (default `1` = mod wheel).
    pub cc: u8,
    /// MIDI channel `0..=15` (default `0`).
    pub channel: u8,
}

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
    /// Intensity value (1.0 = default; multiplied into clip
    /// velocities at launch time). `None` when the source did not
    /// include an `intensity ...` clause.
    pub intensity: Option<f64>,
    /// `theory <axis> : <recipe>` override, when present. The axis
    /// identifier and the resolved recipe name are stored verbatim
    /// so downstream tooling can rebind theory state at section
    /// boundaries.
    pub theory_override: Option<(String, String)>,
    /// Per-section click-track override. `Some(true)` forces the click
    /// on for this section, `Some(false)` forces it off, `None`
    /// follows the global `@click` default.
    pub click: Option<bool>,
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
    /// `@key 'C minor'` (free-form string). Empty when absent.
    pub key: String,
    /// `@scale 'dorian'`. Empty when absent.
    pub scale: String,
    /// `@meter 4/4` parsed as `(beats_per_bar, beat_unit)`. `None`
    /// when absent.
    pub meter: Option<(u32, u32)>,
    /// `@swing 0.12`. `None` when absent.
    pub swing: Option<f64>,
    /// `@root 'A2'`. Empty when absent.
    pub root: String,
    /// `on cue 'name': body` handlers. Each entry is the cue name
    /// mapped to the pre-evaluated handler pattern. Multiple
    /// handlers for the same cue merge into one pattern.
    pub cues: BTreeMap<String, Pattern>,
    /// `cue 'name' = trigger_expr` declarations. The pattern is the
    /// pre-evaluated trigger pattern; the live runtime fires the
    /// matching `on cue 'name'` handler whenever the trigger emits
    /// an event. Tooling that does not wish to auto-fire can ignore
    /// this map and continue to call `LiveRuntime::fire_cue`
    /// directly.
    pub cue_triggers: BTreeMap<String, Pattern>,
    /// Per-voice automation plans materialised from `Expr::Automate`
    /// inside voice bodies. Keyed by voice name. Each plan is a CC
    /// stream that the launcher converts to `SchedEvent::Cc` events
    /// when the voice's clip fires.
    pub automations: BTreeMap<String, AutomationPlan>,
    /// `mod name = lfo ...` modulation plans. Each entry is a named
    /// LFO source that the live runtime samples once per audio block
    /// and converts to `SchedEvent::Cc` events on the configured
    /// channel/CC.
    pub modulations: BTreeMap<String, ModulationPlan>,
    /// `@title 'Quartet in C'`. Empty when absent. File metadata only;
    /// downstream renderers expose this as the rendered work's title.
    pub title: String,
    /// `@composer 'J. S. Bach'`. Empty when absent.
    pub composer: String,
    /// `@album 'Inventions and Sinfonias'`. Empty when absent.
    pub album: String,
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
    /// A voice or `let` body referenced a name that was not bound.
    #[error("unknown pattern binding `{name}`")]
    UnknownBinding {
        /// The referenced name.
        name: String,
    },
    /// A pipe operator's right-hand side was not a known lens function.
    #[error("unknown lens `{name}`")]
    UnknownLens {
        /// The lens function name.
        name: String,
    },
    /// A call expression referenced an unknown pattern function.
    #[error("unknown pattern function `{name}`")]
    UnknownFunction {
        /// The function name.
        name: String,
    },
    /// A function received an argument it could not interpret.
    #[error("`{func}` expected {expected}, got {got}")]
    BadArg {
        /// Function name.
        func: String,
        /// Expected description (e.g. `"integer"`).
        expected: &'static str,
        /// Best-effort string rendering of the offending value.
        got: String,
    },
    /// A `theory axis : recipe` declaration named a recipe that is
    /// not in any known registry.
    #[error("`theory {axis} : {recipe}`: recipe not found in any registry")]
    UnknownRecipe {
        /// Axis name from the source.
        axis: String,
        /// Recipe name as written in the source.
        recipe: String,
    },
    /// `panproto_gat::colimit_by_name` reported the module pushout
    /// could not be computed.
    #[error("module `{module}` pushout failed: {message}")]
    ModulePushoutFailed {
        /// Child module name.
        module: String,
        /// Inner panproto error description.
        message: String,
    },
    /// `panproto_gat::check_model` reported a violation in the
    /// program's theory.
    #[error("theory check failed: {message}")]
    TheoryCheckFailed {
        /// Inner panproto error description.
        message: String,
    },
    /// A long-form lens's declared round-trip law failed an
    /// example evaluation.
    #[error("lens `{name}` law `{law}` failed: {message}")]
    LensLawViolation {
        /// Lens name.
        name: String,
        /// `"GetPut"`, `"PutGet"`, or `"PutPut"`.
        law: &'static str,
        /// Human-readable description of the failure.
        message: String,
    },
}

/// Environment threaded through the pattern evaluator. Holds every
/// `let`-bound pattern that earlier statements have introduced plus
/// the current bar / ppq / channel context.
struct PatternEnv<'a> {
    bindings: &'a BTreeMap<String, (Pattern, Ticks)>,
    /// User-defined lenses registered by `lens name = expr`. The
    /// expression's body is evaluated when the user pipes a pattern
    /// through the lens: `pat |> mylens` rebinds the pattern to a
    /// reserved identifier `__in__` and evaluates the body.
    lens_env: &'a BTreeMap<String, Expr>,
    /// Long-form lens rule tables. Each entry maps a lens name to
    /// its `(lhs, rhs)` rewrite rules. `apply_lens` rewrites pitch
    /// atoms by source equivalence when a piped pattern matches one
    /// of the rules.
    long_lenses: &'a BTreeMap<String, Vec<(Expr, Expr)>>,
    bars: u32,
    ppq: u32,
    channel: u8,
    voice_name: String,
}

impl PatternEnv<'_> {
    fn bar_ticks(&self) -> Ticks {
        Ticks::from(self.ppq) * Ticks::from(BEATS_PER_BAR)
    }
}

/// Evaluate a voice / let body to a `(Pattern, span)` pair. `span` is
/// the *declared* length in ticks, which matters for sequential
/// composition: a four-bar `rest(4)` pattern carries no events but
/// still occupies four bars when concatenated with `>>`.
fn eval_pattern_expr(
    expr: &Expr,
    env: &PatternEnv,
) -> Result<(Pattern, Ticks), ScheduleError> {
    match expr {
        Expr::MiniString { source } => {
            let opts = MiniOptions {
                duration_bars: env.bars,
                ppq: env.ppq,
                velocity: 100,
                channel: env.channel,
                name: "",
            };
            let pattern = parse_mini(source, &opts).map_err(|e| ScheduleError::Mini {
                voice: env.voice_name.clone(),
                source: e,
            })?;
            let span = Ticks::from(env.bars) * env.bar_ticks();
            Ok((pattern, span))
        }
        Expr::Identifier { name } => env
            .bindings
            .get(name)
            .cloned()
            .ok_or_else(|| ScheduleError::UnknownBinding { name: name.clone() }),
        Expr::Compose { left, right } => {
            let (pa, sa) = eval_pattern_expr(left, env)?;
            let (pb, sb) = eval_pattern_expr(right, env)?;
            let shifted = pb.shift(sa);
            Ok((pa.merge(&shifted), sa + sb))
        }
        Expr::Stack { left, right } => {
            let (pa, sa) = eval_pattern_expr(left, env)?;
            let (pb, sb) = eval_pattern_expr(right, env)?;
            Ok((pa.merge(&pb), sa.max(sb)))
        }
        Expr::Pipe { left, right } => {
            let (p, span) = eval_pattern_expr(left, env)?;
            apply_lens(&p, span, right, env)
        }
        Expr::WeightedChoice { items } => eval_weighted_choice(items, env),
        Expr::LoopForever { body } => {
            // Bounded expansion: repeat the body a fixed number of
            // times so the schedule terminates. The user typically
            // wraps `loop forever { ... }` inside an arrangement
            // section whose `bars` range tells the launcher how long
            // to play; we use that hint when available, falling back
            // to 16 repetitions otherwise.
            let (p, sb) = eval_pattern_expr(body, env)?;
            let n: u32 = 16;
            let period = sb.max(env.bar_ticks());
            Ok((p.repeat(n, period), period * Ticks::from(n)))
        }
        Expr::Cycle { body } => {
            // Same expansion as LoopForever for now; the distinction
            // matters only when the runtime can lazily generate
            // events on demand.
            let (p, sb) = eval_pattern_expr(body, env)?;
            let period = sb.max(env.bar_ticks());
            Ok((p.repeat(4, period), period * 4))
        }
        Expr::Call { func, args, .. } => apply_function(func, args, env),
        Expr::Do { body } => {
            // Sequential block: `let` steps add to the local
            // pattern-binding scope; `yield expr` and bare-expression
            // steps evaluate as patterns. The block's value is the
            // last yielded / evaluated pattern, or an empty pattern
            // of one bar when the block produces no yield.
            let mut local_bindings = env.bindings.clone();
            let mut last: Option<(Pattern, Ticks)> = None;
            for step in body {
                match step {
                    crate::ast::DoStmt::Let { name, value } => {
                        let inner_env = PatternEnv {
                            bindings: &local_bindings,
                            lens_env: env.lens_env,
                            long_lenses: env.long_lenses,
                            bars: env.bars,
                            ppq: env.ppq,
                            channel: env.channel,
                            voice_name: env.voice_name.clone(),
                        };
                        let (pat, span) = eval_pattern_expr(value, &inner_env)?;
                        local_bindings.insert(name.clone(), (pat, span));
                    }
                    crate::ast::DoStmt::Yield { value }
                    | crate::ast::DoStmt::Expr { value } => {
                        let inner_env = PatternEnv {
                            bindings: &local_bindings,
                            lens_env: env.lens_env,
                            long_lenses: env.long_lenses,
                            bars: env.bars,
                            ppq: env.ppq,
                            channel: env.channel,
                            voice_name: env.voice_name.clone(),
                        };
                        last = Some(eval_pattern_expr(value, &inner_env)?);
                    }
                }
            }
            Ok(last.unwrap_or_else(|| {
                (
                    Pattern::empty(""),
                    Ticks::from(env.bars) * env.bar_ticks(),
                )
            }))
        }
        Expr::Branch { tag: _, body } => {
            // Pure-evaluation policy: take the branch's body. The
            // runtime's improv kernel is the place to implement
            // nondeterministic choice; in pattern context every
            // branch evaluates to its body so the static schedule
            // is well-defined.
            eval_pattern_expr(body, env)
        }
        Expr::Commit { .. } => {
            // A `commit :tag` outside a `branch ... commit ...`
            // structure denotes the empty pattern at audio rate. The
            // kernel-level evaluator surfaces unmatched commits as
            // hard errors; here we treat it as a benign no-op since
            // pattern context has no notion of branch selection.
            Ok((
                Pattern::empty(""),
                Ticks::from(env.bars) * env.bar_ticks(),
            ))
        }
        Expr::Perform { .. } => {
            // `perform :op(args)` outside an improv kernel evaluates
            // to silence: the schedule layer has no effect handlers
            // to dispatch to. The kernel module's interpreter
            // dispatches inside `improv kernel ... handler do ...`.
            Ok((
                Pattern::empty(""),
                Ticks::from(env.bars) * env.bar_ticks(),
            ))
        }
        other => Err(ScheduleError::UnschedulableVoiceBody {
            voice: env.voice_name.clone(),
            form: expr_form_tag(other),
        }),
    }
}

fn apply_lens(
    p: &Pattern,
    span: Ticks,
    rhs: &Expr,
    env: &PatternEnv,
) -> Result<(Pattern, Ticks), ScheduleError> {
    let (func, args) = match rhs {
        Expr::Call { func, args, .. } => (func.as_str(), args.as_slice()),
        Expr::Identifier { name } => (name.as_str(), &[][..]),
        other => {
            return Err(ScheduleError::UnschedulableVoiceBody {
                voice: env.voice_name.clone(),
                form: expr_form_tag(other),
            });
        }
    };
    match func {
        "transpose" => {
            let n = expect_i32(args.first(), func)?;
            Ok((p.transpose(n), span))
        }
        "octave" => {
            let n = expect_i32(args.first(), func)?;
            Ok((p.transpose(n * 12), span))
        }
        "delay" => {
            let bars = expect_i32(args.first(), func)?;
            let offset = Ticks::from(bars) * env.bar_ticks();
            Ok((p.shift(offset), span + offset))
        }
        "repeat" => {
            let n = expect_u32(args.first(), func)?;
            let period = span.max(env.bar_ticks());
            Ok((p.repeat(n, period), span * Ticks::from(n)))
        }
        "channel" => {
            let n = expect_u32(args.first(), func)?;
            Ok((p.with_channel((n & 0x0F) as u8), span))
        }
        "humanize" => {
            let timing = expect_u32(args.first(), func)?;
            let velocity = expect_u32(args.get(1), func)?;
            let seed = args.get(2).and_then(eval_numeric_const).map(|v| v as u64);
            Ok((neume_lens::humanize(p, timing, velocity, seed), span))
        }
        "swing" => {
            let swing_ticks = i64::from(expect_i32(args.first(), func)?);
            let grid = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or_else(|| Ticks::from(env.ppq), |v| v as i64);
            Ok((neume_lens::swing(p, swing_ticks, grid), span))
        }
        "fade_in" => {
            let start_bar = i64::from(expect_i32(args.first(), func)?);
            let end_bar = i64::from(expect_i32(args.get(1), func)?);
            let min_velocity = expect_u32(args.get(2), func)? as u8;
            Ok((
                neume_lens::fade_in(p, start_bar, end_bar, min_velocity),
                span,
            ))
        }
        "fade_out" => {
            let start_bar = i64::from(expect_i32(args.first(), func)?);
            let end_bar = i64::from(expect_i32(args.get(1), func)?);
            let min_velocity = expect_u32(args.get(2), func)? as u8;
            Ok((
                neume_lens::fade_out(p, start_bar, end_bar, min_velocity),
                span,
            ))
        }
        "strip" => {
            let start_bar = i64::from(expect_i32(args.first(), func)?);
            let end_bar = i64::from(expect_i32(args.get(1), func)?);
            Ok((neume_lens::strip(p, start_bar, end_bar), span))
        }
        "vinyl_drift" => {
            let jitter = expect_u32(args.first(), func)?;
            let seed = args.get(1).and_then(eval_numeric_const).map(|v| v as u64);
            Ok((neume_lens::apply_vinyl_drift(p, jitter, seed), span))
        }
        "accent" => {
            let offsets: Vec<i32> = match args.first() {
                Some(Expr::ListExpr { items }) => items
                    .iter()
                    .filter_map(eval_numeric_const)
                    .map(|v| v as i32)
                    .collect(),
                _ => Vec::new(),
            };
            let grid = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or_else(|| Ticks::from(env.ppq) / 4, |v| v as i64);
            let strength = args
                .get(2)
                .and_then(eval_numeric_const)
                .unwrap_or(1.0);
            Ok((
                neume_lens::apply_accent_pattern(p, &offsets, grid, strength),
                span,
            ))
        }
        "ghost" => {
            let positions: Vec<i64> = match args.first() {
                Some(Expr::ListExpr { items }) => items
                    .iter()
                    .filter_map(eval_numeric_const)
                    .map(|v| v as i64)
                    .collect(),
                _ => Vec::new(),
            };
            let velocity = expect_u32(args.get(1), func)? as u8;
            let grid = args
                .get(2)
                .and_then(eval_numeric_const)
                .map_or_else(|| Ticks::from(env.ppq) / 4, |v| v as i64);
            let duration = args.get(3).and_then(eval_numeric_const).map(|v| v as i64);
            Ok((
                neume_lens::ghost(p, &positions, velocity, grid, duration),
                span,
            ))
        }
        "grace" => {
            // grace(probability, interval_semitones, [pre_ticks],
            //       [velocity_drop], [:above|:below|:either], [seed])
            let probability = args
                .first()
                .and_then(eval_numeric_const)
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let interval = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or(1, |v| v as i32);
            let pre_ticks = args
                .get(2)
                .and_then(eval_numeric_const)
                .map(|v| v as Ticks);
            let velocity_drop = args
                .get(3)
                .and_then(eval_numeric_const)
                .map_or(20, |v| v as i32);
            let direction = args
                .get(4)
                .map_or(neume_lens::GraceDirection::Above, parse_grace_direction);
            let seed = args.get(5).and_then(eval_numeric_const).map(|v| v as u64);
            Ok((
                neume_lens::add_grace_notes(
                    p,
                    probability,
                    interval,
                    pre_ticks,
                    velocity_drop,
                    direction,
                    seed,
                ),
                span,
            ))
        }
        "approach" => {
            // approach(target_position, approach_offset_ticks, velocity,
            //          duration_ticks, every_n_bars, direction_signum)
            let target_pos = args
                .first()
                .and_then(eval_numeric_const)
                .map_or(0, |v| v as i64);
            let offset = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or(Ticks::from(env.ppq) / 4, |v| v as Ticks);
            let velocity = args
                .get(2)
                .and_then(eval_numeric_const)
                .map_or(60, |v| v.clamp(0.0, 127.0) as u8);
            let duration = args
                .get(3)
                .and_then(eval_numeric_const)
                .map_or(Ticks::from(env.ppq) / 4, |v| v as Ticks);
            let every = args
                .get(4)
                .and_then(eval_numeric_const)
                .map_or(1, |v| v as i64);
            let direction = args
                .get(5)
                .and_then(eval_numeric_const)
                .map_or(-1, |v| v as i32);
            Ok((
                neume_lens::chromatic_approach(
                    p, target_pos, offset, velocity, duration, every, direction,
                ),
                span,
            ))
        }
        "phrase" => {
            // phrase(:contour, phrase_bars, strength)
            let contour = args
                .first()
                .map_or(neume_lens::PhraseContour::Breathe, parse_phrase_contour);
            let phrase_bars = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or(1, |v| v.max(1.0) as u32);
            let strength = args
                .get(2)
                .and_then(eval_numeric_const)
                .unwrap_or(0.5)
                .clamp(0.0, 1.0);
            Ok((
                neume_lens::apply_phrase_contour(p, phrase_bars, contour, strength),
                span,
            ))
        }
        "noise" => {
            // noise(:target, amplitude, [seed])
            let target = args
                .first()
                .map_or(neume_lens::LensTarget::Velocity, parse_lens_target);
            let amplitude = args
                .get(1)
                .and_then(eval_numeric_const)
                .unwrap_or(1.0);
            let seed = args.get(2).and_then(eval_numeric_const).map(|v| v as u64);
            Ok((
                neume_lens::uniform_noise(p, target, amplitude, seed),
                span,
            ))
        }
        "push_pull" => {
            // push_pull([(beat_idx, offset), ...], [grid_ticks])
            let offsets: std::collections::HashMap<i64, i64> = match args.first() {
                Some(Expr::ListExpr { items }) => items
                    .iter()
                    .filter_map(|item| match item {
                        Expr::TupleExpr { items: pair } if pair.len() == 2 => {
                            let k = eval_numeric_const(&pair[0])? as i64;
                            let v = eval_numeric_const(&pair[1])? as i64;
                            Some((k, v))
                        }
                        _ => None,
                    })
                    .collect(),
                _ => std::collections::HashMap::new(),
            };
            let grid = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or(Ticks::from(env.ppq), |v| v as Ticks);
            Ok((
                neume_lens::push_pull_beats(p, &offsets, grid),
                span,
            ))
        }
        "velocity_arc" => {
            // velocity_arc(start_bar, end_bar, [peak_bar], [min_scale])
            let start_bar = args
                .first()
                .and_then(eval_numeric_const)
                .map_or(0, |v| v as i64);
            let end_bar = args
                .get(1)
                .and_then(eval_numeric_const)
                .map_or(0, |v| v as i64);
            let peak_bar = args.get(2).and_then(eval_numeric_const).map(|v| v as i64);
            let min_scale = args
                .get(3)
                .and_then(eval_numeric_const)
                .unwrap_or(0.5)
                .clamp(0.0, 2.0);
            Ok((
                neume_lens::velocity_arc(p, start_bar, end_bar, peak_bar, min_scale),
                span,
            ))
        }
        other => {
            // Fall back to user-defined lens bindings, short or long
            // form.
            if let Some(body) = env.lens_env.get(other).cloned() {
                eval_pattern_expr_with_extra_bindings(&body, env, "__in__", p, span)
            } else if let Some(rules) = env.long_lenses.get(other) {
                Ok((apply_long_lens_rules(p, rules), span))
            } else {
                Err(ScheduleError::UnknownLens {
                    name: other.to_owned(),
                })
            }
        }
    }
}

/// Evaluate a `weighted_choice [(p1, x1), (p2, x2), ...]` expression.
/// The items are expected to be tuple expressions `(weight, value)`;
/// the evaluator draws one entry with a seeded RNG derived from the
/// current voice name so the same source program always produces the
/// same pattern.
fn eval_weighted_choice(
    items: &[Expr],
    env: &PatternEnv,
) -> Result<(Pattern, Ticks), ScheduleError> {
    use rand::{RngExt, SeedableRng};
    use std::hash::{Hash, Hasher};

    let mut pairs: Vec<(f64, &Expr)> = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Expr::TupleExpr { items: t } if t.len() == 2 => {
                let weight = eval_numeric_const(&t[0]).unwrap_or(1.0);
                pairs.push((weight, &t[1]));
            }
            other => {
                pairs.push((1.0, other));
            }
        }
    }
    if pairs.is_empty() {
        return Ok((Pattern::empty(""), Ticks::from(env.bars) * env.bar_ticks()));
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    env.voice_name.hash(&mut hasher);
    let seed = hasher.finish();
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    let weights: Vec<f64> = pairs.iter().map(|(w, _)| *w).collect();
    let total: f64 = weights.iter().sum::<f64>().max(f64::EPSILON);
    let pick = rng.random::<f64>() * total;
    let mut acc = 0.0;
    for (w, expr) in &pairs {
        acc += w;
        if pick <= acc {
            return eval_pattern_expr(expr, env);
        }
    }
    eval_pattern_expr(pairs.last().unwrap().1, env)
}

fn eval_pattern_expr_with_extra_bindings(
    expr: &Expr,
    base: &PatternEnv,
    extra_name: &str,
    pattern: &Pattern,
    span: Ticks,
) -> Result<(Pattern, Ticks), ScheduleError> {
    let mut bindings = base.bindings.clone();
    bindings.insert(extra_name.to_owned(), (pattern.clone(), span));
    let env = PatternEnv {
        bindings: &bindings,
        lens_env: base.lens_env,
        long_lenses: base.long_lenses,
        bars: base.bars,
        ppq: base.ppq,
        channel: base.channel,
        voice_name: base.voice_name.clone(),
    };
    eval_pattern_expr(expr, &env)
}

fn apply_function(
    name: &str,
    args: &[Expr],
    env: &PatternEnv,
) -> Result<(Pattern, Ticks), ScheduleError> {
    use rand::{RngExt, SeedableRng};
    use std::hash::{Hash, Hasher};
    match name {
        "rest" => {
            let bars = expect_i32(args.first(), name)?;
            let span = Ticks::from(bars) * env.bar_ticks();
            Ok((Pattern::empty(""), span))
        }
        "mini" => {
            let source = match args.first() {
                Some(Expr::MiniString { source }) => source.clone(),
                other => {
                    return Err(ScheduleError::BadArg {
                        func: name.to_owned(),
                        expected: "mini-notation string",
                        got: render_expr_opt(other),
                    });
                }
            };
            let opts = MiniOptions {
                duration_bars: env.bars,
                ppq: env.ppq,
                velocity: 100,
                channel: env.channel,
                name: "",
            };
            let pattern = parse_mini(&source, &opts).map_err(|e| ScheduleError::Mini {
                voice: env.voice_name.clone(),
                source: e,
            })?;
            let span = Ticks::from(env.bars) * env.bar_ticks();
            Ok((pattern, span))
        }
        "random" => {
            // `random([lo, hi])` picks one element from a list with
            // uniform probability, seeded from the enclosing voice
            // name. Argument-less form: `random()` returns an empty
            // pattern (a *value* random would need a different
            // return type; the pattern-typed evaluator picks an
            // empty span). Two-arg form: `random(lo, hi)` picks one
            // expression at random from a list literal.
            //
            // The canonical form the grammar emits is
            //   `random [ "60 62 64", "60 64 67" ]`
            // which is `Expr::Call { func: "random", args: [List{..}] }`.
            // Single-list form: pick uniformly from list items.
            if args.len() == 1 {
                if let Expr::ListExpr { items } = &args[0] {
                    let count = items.len().max(1);
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    env.voice_name.hash(&mut hasher);
                    "random".hash(&mut hasher);
                    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(hasher.finish());
                    let pick = (rng.random::<f64>() * count as f64) as usize;
                    let pick = pick.min(count - 1);
                    return eval_pattern_expr(&items[pick], env);
                }
            }
            // Multi-arg form: treat positional args as the choice set.
            if !args.is_empty() {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                env.voice_name.hash(&mut hasher);
                "random".hash(&mut hasher);
                let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(hasher.finish());
                let pick = (rng.random::<f64>() * args.len() as f64) as usize;
                let pick = pick.min(args.len() - 1);
                return eval_pattern_expr(&args[pick], env);
            }
            Ok((
                Pattern::empty(""),
                Ticks::from(env.bars) * env.bar_ticks(),
            ))
        }
        "probability" => {
            // `probability(p, body)` evaluates `body` with probability
            // `p` (clamped to `[0, 1]`); otherwise returns an empty
            // pattern of the same span as `body` would have produced.
            // The Bernoulli draw is seeded from the voice name so the
            // pattern is deterministic per program.
            if args.len() < 2 {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "probability(p, body)",
                    got: format!("{} args", args.len()),
                });
            }
            let p = eval_numeric_const(&args[0])
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            env.voice_name.hash(&mut hasher);
            "probability".hash(&mut hasher);
            let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(hasher.finish());
            let draw = rng.random::<f64>();
            if draw < p {
                eval_pattern_expr(&args[1], env)
            } else {
                let (_, span) = eval_pattern_expr(&args[1], env)?;
                Ok((Pattern::empty(""), span))
            }
        }
        other => Err(ScheduleError::UnknownFunction {
            name: other.to_owned(),
        }),
    }
}

fn expect_i32(arg: Option<&Expr>, func: &str) -> Result<i32, ScheduleError> {
    let Some(expr) = arg else {
        return Err(ScheduleError::BadArg {
            func: func.to_owned(),
            expected: "integer",
            got: "<missing>".to_owned(),
        });
    };
    // Constant-fold arithmetic so `transpose(7 + 5)`, `octave(-2)`,
    // `repeat(2 * 4)` work as expected.
    let empty = BTreeMap::new();
    if let Some(v) = eval_numeric_top(expr, &empty) {
        return Ok(v as i32);
    }
    Err(ScheduleError::BadArg {
        func: func.to_owned(),
        expected: "integer",
        got: render_expr(expr),
    })
}

fn expect_u32(arg: Option<&Expr>, func: &str) -> Result<u32, ScheduleError> {
    let n = expect_i32(arg, func)?;
    if n < 0 {
        return Err(ScheduleError::BadArg {
            func: func.to_owned(),
            expected: "non-negative integer",
            got: n.to_string(),
        });
    }
    Ok(n as u32)
}

fn render_expr_opt(arg: Option<&Expr>) -> String {
    arg.map_or_else(|| "<missing>".to_owned(), render_expr)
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
    crate::theory_check::check_theory_decls(prog)?;
    crate::theory_check::check_module_pushouts(prog)?;
    crate::theory_check::check_program_theory(prog, "schedule")?;
    crate::lens_laws::check_lens_laws(prog)?;
    crate::kernel::check_kernels(prog)?;
    crate::constraint_check::check_constraints(prog)?;
    // Module body lifting precedes macro expansion so a module's
    // exported `let`-binding becomes available to any caller in the
    // host scope. The lifted decls participate in macro expansion
    // and pattern eval just like top-level decls.
    let merged = crate::module_merge::merge_modules(prog);
    // Macro expansion runs after structural checks but before pattern
    // evaluation so the rest of `schedule()` only ever sees
    // already-expanded expression trees.
    let expanded = crate::macros::expand_macros(&merged)?;
    let prog = &expanded;
    let mut bpm = DEFAULT_BPM;
    let mut ppq = DEFAULT_PPQ;
    let mut bars_per_voice: u32 = 1;
    let mut voices: BTreeMap<String, Pattern> = BTreeMap::new();
    let mut sections: Vec<SectionPlan> = Vec::new();
    let mut key = String::new();
    let mut scale = String::new();
    let mut meter: Option<(u32, u32)> = None;
    let mut swing: Option<f64> = None;
    let mut root = String::new();
    let mut title = String::new();
    let mut composer = String::new();
    let mut album = String::new();
    // Pattern environment: every `let` that evaluates to a pattern is
    // stored here together with its declared span (ticks). Voice
    // bodies look up these bindings, allowing the user to compose a
    // fugue (or any other multi-voice form) from named subjects and
    // countersubjects via `>>`, `||`, and `|>`.
    let mut bindings: BTreeMap<String, (Pattern, Ticks)> = BTreeMap::new();
    // User-defined lens bindings: every `lens name = body` registers
    // its body here. When `apply_lens` sees an unknown lens name, it
    // falls back to evaluating the stored body with `__in__` bound
    // to the input pattern.
    let mut lens_env: BTreeMap<String, Expr> = BTreeMap::new();
    // Long-form lens rules: each entry is the list of `(lhs, rhs)`
    // pairs declared in a `lens name : src -> tgt where ...` block.
    // `apply_lens` rewrites pitch atoms by source-equivalence when a
    // piped pattern resolves to a long-form lens.
    let mut long_lenses: BTreeMap<String, Vec<(Expr, Expr)>> = BTreeMap::new();
    // `on cue 'name': body` handlers. Stored as merged patterns
    // keyed by cue name; firing a cue at runtime schedules the
    // pattern at the current transport tick.
    let mut cues: BTreeMap<String, Pattern> = BTreeMap::new();
    // `cue 'name' = trigger` declarations. Same pre-evaluation as
    // `on cue` handlers, but the resulting pattern is the *trigger*
    // (a clock-driven pulse stream) rather than the *response*.
    let mut cue_triggers: BTreeMap<String, Pattern> = BTreeMap::new();
    let mut automations: BTreeMap<String, AutomationPlan> = BTreeMap::new();
    let mut modulations: BTreeMap<String, ModulationPlan> = BTreeMap::new();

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
                "@bars" => {
                    bars_per_voice = expect_positive_u32(value).ok_or_else(|| {
                        ScheduleError::BadPpq {
                            got: render_expr(value),
                        }
                    })?;
                }
                "@key" => key = expect_string(value).unwrap_or_default(),
                "@scale" => scale = expect_string(value).unwrap_or_default(),
                "@root" => root = expect_string(value).unwrap_or_default(),
                "@meter" => {
                    if let Some((n, d)) = expect_meter(value) {
                        meter = Some((n, d));
                    }
                }
                "@swing" => {
                    if let Some(v) = expect_f64(value) {
                        swing = Some(v);
                    }
                }
                "@title" => title = expect_string(value).unwrap_or_default(),
                "@composer" => composer = expect_string(value).unwrap_or_default(),
                "@album" => album = expect_string(value).unwrap_or_default(),
                _ => {}
            },
            Stmt::LetDecl { name, value } => {
                let env = PatternEnv {
                    bindings: &bindings,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    bars: bars_per_voice.max(1),
                    ppq,
                    channel: 0,
                    voice_name: name.clone(),
                };
                let (pattern, span) = eval_pattern_expr(value, &env)?;
                bindings.insert(name.clone(), (pattern, span));
            }
            Stmt::LensDecl {
                name,
                body: crate::ast::LensBody::Short { expr },
            } => {
                lens_env.insert(name.clone(), expr.clone());
            }
            Stmt::LensDecl {
                name,
                body: crate::ast::LensBody::Long { rules, .. },
            } => {
                long_lenses.insert(
                    name.clone(),
                    rules
                        .iter()
                        .map(|r| (r.lhs.clone(), r.rhs.clone()))
                        .collect(),
                );
            }
            Stmt::CueDecl { name, trigger } => {
                let env = PatternEnv {
                    bindings: &bindings,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    bars: bars_per_voice.max(1),
                    ppq,
                    channel: 0,
                    voice_name: format!("cue-trigger:{name}"),
                };
                // The trigger expression must evaluate to a pattern;
                // forms that don't (numbers, identifiers without
                // patterns, etc.) surface as UnschedulableVoiceBody.
                let (pattern, _span) = eval_pattern_expr(trigger, &env)?;
                cue_triggers.insert(name.clone(), pattern);
            }
            Stmt::OnCueDecl { name, body } => {
                let env = PatternEnv {
                    bindings: &bindings,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    bars: bars_per_voice.max(1),
                    ppq,
                    channel: 0,
                    voice_name: format!("cue:{name}"),
                };
                let (pattern, _span) = eval_pattern_expr(body, &env)?;
                cues
                    .entry(name.clone())
                    .and_modify(|existing| *existing = existing.merge(&pattern))
                    .or_insert(pattern);
            }
            Stmt::VoiceDecl { name, bus, body } => {
                let channel = channel_for_bus(bus);
                // Top-level `Expr::Automate` voice body materialises
                // as an AutomationPlan; the voice still gets an
                // empty pattern entry so downstream tooling sees the
                // voice listed.
                if let Expr::Automate {
                    curve,
                    from,
                    to,
                    span,
                    unit,
                } = body
                {
                    let bar_t = Ticks::from(bars_per_voice.max(1)) * Ticks::from(ppq)
                        * Ticks::from(BEATS_PER_BAR);
                    let plan = build_automation_plan(
                        curve, from, to, span, unit, &bindings, ppq, bar_t,
                    )?;
                    automations.insert(name.clone(), plan);
                    voices.insert(name.clone(), Pattern::empty(""));
                    continue;
                }
                let env = PatternEnv {
                    bindings: &bindings,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    bars: bars_per_voice.max(1),
                    ppq,
                    channel,
                    voice_name: name.clone(),
                };
                let (pattern, _span) = eval_pattern_expr(body, &env)?;
                // Re-stamp the pattern's events with the bus channel so
                // downstream routing matches the bus declaration even
                // when the inner expression was built up under a
                // different channel (e.g. a let binding).
                let pattern = pattern.with_channel(channel);
                voices.insert(name.clone(), pattern);
            }
            Stmt::ModDecl { name, source } => {
                if let Some(plan) = build_modulation_plan(source) {
                    modulations.insert(name.clone(), plan);
                }
            }
            Stmt::SectionDecl {
                name,
                unit,
                range,
                voices: vs,
                strategy,
                scene,
                intensity,
                theory_override,
                click,
                ..
            } => {
                let intensity_value = match intensity.as_ref() {
                    Some(e) => eval_numeric_top(e, &bindings),
                    None => None,
                };
                let theory = theory_override.as_ref().map(|t| {
                    let recipe_name = match &t.value {
                        Expr::StringLit { value } => value.clone(),
                        Expr::Identifier { name } | Expr::Symbol { name } => name.clone(),
                        Expr::QualifiedIdent { parts } => parts.join("."),
                        _ => String::new(),
                    };
                    (t.axis.clone(), recipe_name)
                });
                sections.push(SectionPlan {
                    name: name.clone(),
                    unit: *unit,
                    range: *range,
                    voices: vs.clone(),
                    strategy: strategy.clone(),
                    scene: scene.clone(),
                    intensity: intensity_value,
                    theory_override: theory,
                    click: *click,
                });
            }
            _ => {}
        }
    }

    Ok(Schedule {
        bpm,
        ppq,
        voices,
        sections,
        key,
        scale,
        meter,
        swing,
        root,
        cues,
        cue_triggers,
        automations,
        modulations,
        title,
        composer,
        album,
    })
}

/// Rewrite a pattern's pitches using a long-form lens's rules.
///
/// A rule with both sides as integer pitches (e.g. `60 |-> 67`) maps
/// every event whose pitch matches the lhs to a new event with the
/// rhs pitch. Rules whose lhs is an identifier (a "scale degree"
/// name) without a runtime mapping table are no-ops at the value
/// level - they were already validated structurally by the
/// `lens_laws` checker.
fn apply_long_lens_rules(pattern: &Pattern, rules: &[(Expr, Expr)]) -> Pattern {
    let mut map: std::collections::HashMap<u8, u8> = std::collections::HashMap::new();
    for (lhs, rhs) in rules {
        let lhs_pitch = match lhs {
            Expr::PitchAtom { midi, .. } => Some((*midi).clamp(0, 127) as u8),
            Expr::Number { value, .. } if value.fract() == 0.0 => {
                Some((*value as i64).clamp(0, 127) as u8)
            }
            _ => None,
        };
        let rhs_pitch = match rhs {
            Expr::PitchAtom { midi, .. } => Some((*midi).clamp(0, 127) as u8),
            Expr::Number { value, .. } if value.fract() == 0.0 => {
                Some((*value as i64).clamp(0, 127) as u8)
            }
            _ => None,
        };
        if let (Some(l), Some(r)) = (lhs_pitch, rhs_pitch) {
            map.insert(l, r);
        }
    }
    if map.is_empty() {
        return pattern.clone();
    }
    pattern.map(|ev| {
        let mut e = ev;
        if let Some(new_p) = map.get(&ev.pitch) {
            e.pitch = *new_p;
        }
        e
    })
}

#[allow(clippy::match_same_arms)]
fn parse_grace_direction(e: &Expr) -> neume_lens::GraceDirection {
    match e {
        Expr::Symbol { name } | Expr::Identifier { name } => match name.as_str() {
            "above" => neume_lens::GraceDirection::Above,
            "below" => neume_lens::GraceDirection::Below,
            "either" => neume_lens::GraceDirection::Either,
            _ => neume_lens::GraceDirection::Above,
        },
        _ => neume_lens::GraceDirection::Above,
    }
}

#[allow(clippy::match_same_arms)]
fn parse_phrase_contour(e: &Expr) -> neume_lens::PhraseContour {
    match e {
        Expr::Symbol { name } | Expr::Identifier { name } => match name.as_str() {
            "breathe" => neume_lens::PhraseContour::Breathe,
            "swell" => neume_lens::PhraseContour::Swell,
            "accent_one" | "accent-one" | "accentone" => {
                neume_lens::PhraseContour::AccentOne
            }
            _ => neume_lens::PhraseContour::Breathe,
        },
        _ => neume_lens::PhraseContour::Breathe,
    }
}

#[allow(clippy::match_same_arms)]
fn parse_lens_target(e: &Expr) -> neume_lens::LensTarget {
    match e {
        Expr::Symbol { name } | Expr::Identifier { name } => match name.as_str() {
            "onset" | "timing" => neume_lens::LensTarget::Onset,
            "velocity" | "vel" => neume_lens::LensTarget::Velocity,
            "pitch" => neume_lens::LensTarget::Pitch,
            "duration" | "dur" => neume_lens::LensTarget::Duration,
            _ => neume_lens::LensTarget::Velocity,
        },
        _ => neume_lens::LensTarget::Velocity,
    }
}

#[allow(clippy::too_many_arguments, clippy::unnecessary_wraps)]
fn build_automation_plan(
    curve: &str,
    from: &Expr,
    to: &Expr,
    span: &Expr,
    unit: &str,
    bindings: &BTreeMap<String, (Pattern, Ticks)>,
    ppq: u32,
    bar_ticks: Ticks,
) -> Result<AutomationPlan, ScheduleError> {
    let from_v = eval_numeric_top(from, bindings).unwrap_or(0.0);
    let to_v = eval_numeric_top(to, bindings).unwrap_or(127.0);
    let span_v = eval_numeric_top(span, bindings).unwrap_or(1.0);
    #[allow(clippy::match_same_arms)]
    let span_ticks = match unit.to_ascii_lowercase().as_str() {
        "bars" | "bar" => Ticks::from((span_v.max(0.0) as u32).max(1)) * bar_ticks,
        "beats" | "beat" => Ticks::from((span_v.max(0.0) as u32).max(1)) * Ticks::from(ppq),
        "ms" => Ticks::from(((span_v / 1000.0) * f64::from(ppq) * 2.0).max(1.0) as u32),
        "ticks" | "tick" => Ticks::from((span_v.max(1.0) as u32).max(1)),
        _ => Ticks::from((span_v.max(0.0) as u32).max(1)) * bar_ticks,
    };
    // Sample at one point per 1/16th note for fluid curves, capped to
    // 256 samples so very long automations stay reasonable.
    let resolution = Ticks::from(ppq / 4).max(Ticks::from(1u32));
    let mut samples = (span_ticks / resolution) as usize;
    samples = samples.clamp(2, 256);
    let mut points = Vec::with_capacity(samples);
    for i in 0..samples {
        let t = i as f64 / (samples - 1).max(1) as f64;
        let v = curve_interp(curve, from_v, to_v, t);
        let cc = (v.clamp(0.0, 127.0)).round() as u8;
        let offset = (Ticks::from(i as u32) * span_ticks) / Ticks::from(samples as u32);
        points.push((offset, cc));
    }
    Ok(AutomationPlan {
        curve: curve.to_string(),
        from: from_v,
        to: to_v,
        span_ticks,
        points,
        cc: 1,
    })
}

#[allow(clippy::match_same_arms)]
fn curve_interp(curve: &str, from: f64, to: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let curved = match curve {
        ":linear" | "linear" => t,
        ":exp" | "exp" => t.powf(2.5),
        ":log" | "log" => 1.0 - (1.0 - t).powf(2.5),
        ":cos" | "cos" => 0.5 - 0.5 * (std::f64::consts::PI * t).cos(),
        ":sine" | "sine" => (std::f64::consts::FRAC_PI_2 * t).sin(),
        _ => t,
    };
    from + (to - from) * curved
}

fn build_modulation_plan(source: &crate::ast::ModSource) -> Option<ModulationPlan> {
    use crate::ast::ModSource;
    let ModSource::Lfo { kwargs } = source else {
        return None;
    };
    let mut freq = 1.0_f64;
    let mut shape = String::from("sine");
    let mut depth = 1.0_f64;
    let mut cc = 1_u8;
    let mut channel = 0_u8;
    for kw in kwargs {
        match kw.key.as_str() {
            "freq" | "hz" => {
                if let Some(v) = eval_numeric_const(&kw.value) {
                    freq = v;
                }
            }
            "shape" => match &kw.value {
                Expr::Identifier { name } | Expr::Symbol { name } => {
                    shape.clone_from(name);
                }
                Expr::StringLit { value } => shape.clone_from(value),
                _ => {}
            },
            "depth" => {
                if let Some(v) = eval_numeric_const(&kw.value) {
                    depth = v.clamp(0.0, 1.0);
                }
            }
            "cc" => {
                if let Some(v) = eval_numeric_const(&kw.value) {
                    cc = v.clamp(0.0, 127.0) as u8;
                }
            }
            "channel" | "ch" => {
                if let Some(v) = eval_numeric_const(&kw.value) {
                    channel = v.clamp(0.0, 15.0) as u8;
                }
            }
            _ => {}
        }
    }
    Some(ModulationPlan {
        freq_hz: freq,
        shape,
        depth,
        cc,
        channel,
    })
}

fn expect_string(e: &Expr) -> Option<String> {
    match e {
        Expr::StringLit { value } => Some(value.clone()),
        Expr::Identifier { name } | Expr::Symbol { name } => Some(name.clone()),
        _ => None,
    }
}

fn expect_f64(e: &Expr) -> Option<f64> {
    match e {
        Expr::Number { value, .. } => Some(*value),
        Expr::Unary { op, operand } if op == "-" => {
            if let Expr::Number { value, .. } = operand.as_ref() {
                Some(-*value)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn expect_meter(e: &Expr) -> Option<(u32, u32)> {
    match e {
        Expr::Fraction {
            numerator,
            denominator,
        } => {
            if *numerator <= 0 || *denominator <= 0 {
                return None;
            }
            Some((*numerator as u32, *denominator as u32))
        }
        _ => None,
    }
}

/// Top-level numeric evaluation for directive / section arguments.
/// Handles literal numbers, signed unary, and the four arithmetic
/// binops. Returns `None` for anything richer than constant folding.
fn eval_numeric_top(
    e: &Expr,
    bindings: &BTreeMap<String, (Pattern, Ticks)>,
) -> Option<f64> {
    let _ = bindings; // Reserved for a future numeric-binding lookup.
    eval_numeric_const(e)
}

fn eval_numeric_const(e: &Expr) -> Option<f64> {
    match e {
        Expr::Number { value, .. } => Some(*value),
        Expr::Fraction {
            numerator,
            denominator,
        } if *denominator != 0 => Some(*numerator as f64 / *denominator as f64),
        Expr::Unary { op, operand } => {
            let v = eval_numeric_const(operand)?;
            match op.as_str() {
                "-" => Some(-v),
                "+" => Some(v),
                _ => None,
            }
        }
        Expr::BinOp { op, left, right } => {
            let l = eval_numeric_const(left)?;
            let r = eval_numeric_const(right)?;
            match op.as_str() {
                "+" => Some(l + r),
                "-" => Some(l - r),
                "*" => Some(l * r),
                "/" if r != 0.0 => Some(l / r),
                _ => None,
            }
        }
        _ => None,
    }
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
    fn pipe_voice_body_with_unknown_lens_reports_unknown_lens() {
        let prog = parse("voice k on drums = \"bd\" |> nonexistent_lens\n").unwrap();
        let err = schedule(&prog).unwrap_err();
        match err {
            ScheduleError::UnknownLens { name } => assert_eq!(name, "nonexistent_lens"),
            other => panic!("expected UnknownLens, got {other:?}"),
        }
    }

    #[test]
    fn voice_body_pipe_transpose_applies() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> transpose(7)\n").unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![67, 69, 71, 72]);
    }

    #[test]
    fn voice_body_compose_concatenates_in_time() {
        let prog = parse(concat!(
            "@bars 1\n",
            "voice v on drums = \"60 62 64 65\" >> \"67 69 71 72\"\n",
        ))
        .unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("v").unwrap();
        let events = pat.events();
        // 8 notes total, second half starts at bar 1 (1920 ticks at PPQ 480).
        assert_eq!(events.len(), 8);
        assert_eq!(events[0].start_tick, 0);
        assert_eq!(events[4].start_tick, 1920);
    }

    #[test]
    fn let_binding_referenced_by_voice() {
        let prog = parse(concat!(
            "let subj = \"60 62 64 65\"\n",
            "voice s on keys = subj\n",
        ))
        .unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("s").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn rest_function_takes_space_in_concat() {
        let prog = parse(concat!(
            "@bars 1\n",
            "voice v on drums = rest(2) >> \"60 62 64 65\"\n",
        ))
        .unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("v").unwrap();
        // First event starts at bar 2 (2 bars of rest = 3840 ticks).
        assert_eq!(pat.events()[0].start_tick, 3840);
    }

    #[test]
    fn directives_populate_schedule_fields() {
        let prog = parse(concat!(
            "@bpm 92\n",
            "@ppq 480\n",
            "@bars 4\n",
            "@key 'C minor'\n",
            "@scale 'dorian'\n",
            "@meter 7/8\n",
            "@swing 0.18\n",
            "@root 'A2'\n",
        ))
        .unwrap();
        let s = schedule(&prog).unwrap();
        assert!((s.bpm - 92.0).abs() < 1e-9);
        assert_eq!(s.ppq, 480);
        assert_eq!(s.key, "C minor");
        assert_eq!(s.scale, "dorian");
        assert_eq!(s.meter, Some((7, 8)));
        assert!(s.swing.is_some_and(|x| (x - 0.18).abs() < 1e-9));
        assert_eq!(s.root, "A2");
    }

    #[test]
    fn arithmetic_in_lens_args_constant_folds() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> transpose(5 + 2)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![67, 69, 71, 72]);
    }

    #[test]
    fn weighted_choice_picks_a_pattern_deterministically() {
        // The choice is seeded from the voice name so re-running the
        // same source program produces the same pattern. We can't
        // assert which arm is picked without committing to a seed
        // implementation, but we can assert the result is non-empty
        // and matches one of the alternatives.
        let prog = parse(
            "voice v on drums = weighted_choice [(1, \"60 62\"), (1, \"64 65\")]\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch).collect();
        assert!(pitches == vec![60, 62] || pitches == vec![64, 65]);
    }

    #[test]
    fn random_picks_one_alternative_deterministically() {
        let prog = parse(
            "voice v on drums = random([\"60 62\", \"64 65\", \"67 69\"])\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch).collect();
        assert!(
            pitches == vec![60, 62] || pitches == vec![64, 65] || pitches == vec![67, 69],
            "got {pitches:?}"
        );
        // Re-parse and re-schedule: same program → same pattern.
        let s2 = schedule(&parse(
            "voice v on drums = random([\"60 62\", \"64 65\", \"67 69\"])\n",
        ).unwrap()).unwrap();
        let p2: Vec<u8> = s2.voices.get("v").unwrap().events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, p2);
    }

    #[test]
    fn probability_zero_yields_empty_pattern() {
        let prog = parse(
            "voice v on drums = probability(0.0, \"60 62 64 65\")\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert!(pat.events().is_empty(), "p=0 should drop the pattern");
    }

    #[test]
    fn probability_one_yields_full_pattern() {
        let prog = parse(
            "voice v on drums = probability(1.0, \"60 62 64 65\")\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn grace_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> grace(1.0, 1, 30, 20, :above, 42)\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        // probability 1.0 should add a grace note before each event.
        assert!(pat.events().len() >= 8, "got {} events", pat.events().len());
    }

    #[test]
    fn phrase_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> phrase(:breathe, 1, 0.5)\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn noise_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> noise(:velocity, 8, 7)\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn push_pull_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> push_pull([(0, 10), (2, -5)])\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn velocity_arc_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> velocity_arc(0, 1, 0, 0.3)\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn long_form_lens_rewrites_pitches_by_numeric_rule() {
        let src = concat!(
            "lens drop_oct : raga -> diatonic where\n",
            "    72 \u{21A6} 60\n",
            "voice v on drums = \"72 72 72 72\" |> drop_oct\n",
        );
        let prog = parse(src).unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        // Every event's pitch is rewritten from 72 to 60.
        assert!(pat.events().iter().all(|ev| ev.pitch == 60));
    }

    #[test]
    fn humanize_lens_runs_through_neume_lens() {
        let prog = parse(
            "voice v on drums = \"60 62 64 65\" |> humanize(10, 5)\n",
        )
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn user_defined_lens_short_form_aliases_a_chain() {
        let prog = parse(concat!(
            "lens up_a_fifth = __in__ |> transpose(7)\n",
            "voice v on drums = \"60 62 64 65\" |> up_a_fifth\n",
        ))
        .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![67, 69, 71, 72]);
    }

    #[test]
    fn section_intensity_lands_on_section_plan() {
        let prog = parse(concat!(
            "voice kick on drums = \"bd ~ bd ~\"\n",
            "section 'A' bars 0..16 voices [kick] intensity 0.5\n",
        ))
        .unwrap();
        let s = schedule(&prog).unwrap();
        let sect = s.sections.first().unwrap();
        assert!(sect.intensity.is_some_and(|x| (x - 0.5).abs() < 1e-9));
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
