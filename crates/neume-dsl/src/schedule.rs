//! Schedule a parsed `Program` into concrete MIDI patterns.
//!
//! This module materialises the subset of the DSL surface that
//! resolves directly to `neume_core::Pattern<MidiEvent>` without a runtime
//! evaluator: directives that bind project-wide tempo and ticks,
//! voice declarations whose body is a mini-notation literal, and
//! the section bindings that arrange voices over bar ranges.
//!
//! Voice bodies that need an evaluator (lens application via `|>`,
//! identifier dereferences, calls, branches, ...) are surfaced via
//! [`ScheduleError::UnschedulableVoiceBody`] so callers can either
//! drive the pre-evaluated subset from here or signal back to the
//! user that an expression form falls outside this materialiser.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use neume_cat::instances::sieve::Sieve;
use neume_core::ticks::{Meter, Ticks};
use neume_core::{CycleForm, HarmonicContext, MidiEvent, Pattern, StrokeClass, TickRange};
use neume_harmony::{HarmonicTimeline, parse_chord_symbol};
use neume_lens::registry::{LensArg, LensCtx};
use neume_stoch::{MarkovChain, Mass, SeedLabel, SeedPath, Smoothing, StochKernel};
use thiserror::Error;

use crate::ast::{BarRange, Expr, Program, SectionUnit, Span, Stmt, TempoCurve, TempoKind};
use crate::mini::{MiniError, MiniOptions, parse_mini};

/// Translate a DSL [`Expr`] argument to a [`neume_lens::LensArg`] for the
/// registry dispatcher. Returns `LensArg::Expr` (encoding the expression's
/// form tag) for shapes that don't fit the typed variants; the receiving
/// lens may inspect this and either accept or error.
fn expr_to_lens_arg(e: &Expr) -> LensArg {
    match e {
        Expr::Number {
            value, is_float, ..
        } => {
            if *is_float || value.fract() != 0.0 {
                LensArg::Float(*value)
            } else {
                LensArg::Int(*value as i32)
            }
        }
        Expr::StringLit { value } => LensArg::Str(value.clone()),
        Expr::Symbol { name } => LensArg::Symbol(name.clone()),
        Expr::Identifier { name, .. } => LensArg::Symbol(name.clone()),
        Expr::ListExpr { items } => LensArg::List(items.iter().map(expr_to_lens_arg).collect()),
        Expr::TupleExpr { items } => LensArg::Tuple(items.iter().map(expr_to_lens_arg).collect()),
        _ => {
            // Constant-fold arithmetic and unary-minus expressions where
            // possible (the historical `eval_numeric_const` behaviour).
            if let Some(v) = eval_numeric_const(e) {
                if v.fract() == 0.0 && v.abs() < f64::from(i32::MAX) {
                    LensArg::Int(v as i32)
                } else {
                    LensArg::Float(v)
                }
            } else {
                LensArg::Expr(expr_form_tag(e).to_owned())
            }
        }
    }
}

fn lens_args_field(args: &[Expr]) -> Option<&str> {
    match args.first() {
        Some(Expr::Symbol { name } | Expr::Identifier { name, .. }) => Some(name),
        _ => None,
    }
}

/// Default tempo, in beats per minute.
pub const DEFAULT_BPM: f64 = 120.0;

/// Default pulses per quarter.
pub const DEFAULT_PPQ: u32 = 480;

/// Ticks in one bar under `meter`, scaled to `ppq`. This is the single
/// bar-length derivation the scheduler's pattern evaluator, the
/// mini-notation span, the automation span, and the export bar math all
/// consume, so that a `@meter 6/8` piece lays notes out and pads its end
/// on the same six-eighths bar. The formula is `ppq * 4 * beats_per_bar
/// / beat_unit`, which equals [`Meter::ticks_per_bar`] at the default
/// 480 PPQ and scales linearly with a `@ppq` override.
pub fn meter_bar_ticks(meter: Meter, ppq: u32) -> Ticks {
    let ticks = i128::from(ppq) * 4 * i128::from(meter.beats_per_bar.max(1))
        / i128::from(meter.beat_unit.max(1));
    ticks.clamp(1, i128::from(Ticks::MAX)) as Ticks
}

/// Resolve a schedule's `(numerator, denominator)` meter pair into a
/// [`Meter`], defaulting to 4/4 when the program declares no `@meter`.
pub fn schedule_meter(meter: Option<(u32, u32)>) -> Meter {
    meter.map_or_else(Meter::standard, |(n, d)| Meter::new(n, d))
}

fn meter_cycle(
    groups: Vec<u32>,
    denominator: u32,
    ppq: u32,
) -> Result<CycleForm, neume_core::CycleError> {
    let pulse_ticks = Ticks::from(ppq)
        .checked_mul(4)
        .and_then(|ticks| ticks.checked_div(Ticks::from(denominator)))
        .filter(|ticks| *ticks > 0)
        .ok_or(neume_core::CycleError::ZeroPulseTicks)?;
    let labels = (0..groups.len())
        .map(|index| {
            if index == 0 {
                StrokeClass::Anchor
            } else {
                StrokeClass::Stressed
            }
        })
        .collect();
    CycleForm::new(pulse_ticks, groups, 0, labels)
}

fn standard_cycle(ppq: u32) -> CycleForm {
    meter_cycle(vec![1, 1, 1, 1], 4, ppq)
        .expect("the standard meter is valid at every positive u32 PPQ")
}

fn rescale_cycle(
    cycle: &CycleForm,
    old_ppq: u32,
    new_ppq: u32,
) -> Result<CycleForm, neume_core::CycleError> {
    let pulse_ticks = cycle
        .pulse_ticks()
        .checked_mul(Ticks::from(new_ppq))
        .and_then(|ticks| ticks.checked_div(Ticks::from(old_ppq)))
        .filter(|ticks| *ticks > 0)
        .ok_or(neume_core::CycleError::ZeroPulseTicks)?;
    CycleForm::new(
        pulse_ticks,
        cycle.groups().to_vec(),
        cycle.anchor(),
        cycle.group_labels().to_vec(),
    )
}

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

impl ModulationPlan {
    /// Sample this LFO at `t_seconds` and return the 0..=127 CC value
    /// it drives. This is the single waveform-and-scaling implementation
    /// the live runtime and the offline MIDI exporter both call, so a
    /// `mod name = lfo ...` declaration renders the same curve whether it
    /// plays live or writes to a file. `phase` runs `[0, 1)` per period;
    /// the depth scales the bipolar waveform before it is folded into the
    /// unipolar `[0, 1]` CC range and quantised to 7 bits.
    #[must_use]
    pub fn sample_cc(&self, t_seconds: f64) -> u8 {
        let phase = (t_seconds * self.freq_hz).fract();
        let raw = match self.shape.as_str() {
            "saw" => 2.0 * phase - 1.0,
            "triangle" | "tri" => {
                if phase < 0.5 {
                    4.0 * phase - 1.0
                } else {
                    3.0 - 4.0 * phase
                }
            }
            "square" | "sq" => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            "random" | "rand" => {
                let step = (t_seconds * self.freq_hz).floor() as i64;
                let draw = SeedPath::root(0)
                    .child(SeedLabel::Name("modulation".to_owned()))
                    .child(SeedLabel::Index(step as u64))
                    .draw_u64();
                (draw as f64 / u64::MAX as f64) * 2.0 - 1.0
            }
            _ => (2.0 * std::f64::consts::PI * phase).sin(),
        };
        let v = ((raw * self.depth) * 0.5 + 0.5).clamp(0.0, 1.0);
        (v * 127.0).round() as u8
    }
}

/// Outgoing ramp from a [`TempoPoint`]. When present, BPM interpolates
/// from the owning point's `bpm` at its `at_tick` to `target_bpm` at
/// `target_tick` under `curve`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TempoRamp {
    /// Tick at which the ramp completes.
    pub target_tick: Ticks,
    /// BPM at `target_tick`.
    pub target_bpm: f64,
    /// Curve identifier (`hold`, `linear`, `ease-in`, `ease-out`,
    /// `ease-in-out`).
    pub curve: String,
}

/// One control point on a schedule's tempo timeline. Materialised from
/// `@tempo` / `tempo at bar ...` statements. The timeline is
/// chronological and always seeded with `(0, sched.bpm, None)` so a
/// program that only uses ramp directives still has a defined starting
/// BPM. The live [`crate`] and the offline MIDI exporter both derive
/// their tempo maps from this single timeline.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TempoPoint {
    /// Absolute tick at which this BPM applies.
    pub at_tick: Ticks,
    /// BPM value at `at_tick`.
    pub bpm: f64,
    /// Outgoing ramp, when this point opens a tempo automation segment.
    pub ramp: Option<TempoRamp>,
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
    /// Voice name -> rendered Pattern<MidiEvent>.
    pub voices: BTreeMap<String, Pattern<MidiEvent>>,
    /// Named harmonic fields available to context-taking lenses.
    pub harmonies: BTreeMap<String, HarmonicTimeline>,
    /// Section plans in source order.
    pub sections: Vec<SectionPlan>,
    /// `@key 'C minor'` (free-form string). Empty when absent.
    pub key: String,
    /// `@scale 'dorian'`. Empty when absent.
    pub scale: String,
    /// `@tuning '24edo'`. `None` restores ordinary MIDI 12-EDO.
    pub tuning: Option<String>,
    /// `@meter 4/4` parsed as `(beats_per_bar, beat_unit)`. `None`
    /// when absent.
    pub meter: Option<(u32, u32)>,
    /// Pointed, grouped cycle active for every bar-denominated
    /// scheduler and downstream operation.
    pub cycle: CycleForm,
    /// `@swing 0.12`. `None` when absent.
    pub swing: Option<f64>,
    /// Chronological tempo timeline, materialised from `@tempo` /
    /// `tempo at bar ...` statements. Always seeded with a
    /// `(0, bpm, None)` point. Both the live `SessionTempoMap` and the
    /// offline MIDI tempo metas derive from this one timeline.
    pub tempo: Vec<TempoPoint>,
    /// `@root 'A2'`. Empty when absent.
    pub root: String,
    /// `on cue 'name': body` handlers. Each entry is the cue name
    /// mapped to the pre-evaluated handler pattern. Multiple
    /// handlers for the same cue merge into one pattern.
    pub cues: BTreeMap<String, Pattern<MidiEvent>>,
    /// `cue 'name' = trigger_expr` declarations. The pattern is the
    /// pre-evaluated trigger pattern; the live runtime fires the
    /// matching `on cue 'name'` handler whenever the trigger emits
    /// an event. Tooling that does not wish to auto-fire can ignore
    /// this map and continue to call `LiveRuntime::fire_cue`
    /// directly.
    pub cue_triggers: BTreeMap<String, Pattern<MidiEvent>>,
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

/// One lens invocation observed while materialising a schedule.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LensApplicationTrace {
    /// Voice whose pattern was transformed.
    pub voice: String,
    /// Registry or source-defined lens name.
    pub lens: String,
    /// Canonical source forms of the supplied arguments.
    pub args: Vec<String>,
    /// Explicit effective seed, when the invocation supplies one.
    pub seed: Option<u64>,
}

/// One schema pushout performed for a module with multiple parents.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PushoutTrace {
    /// Parent modules in source order.
    pub inputs: Vec<String>,
    /// Conflict policy, when one is explicitly selected.
    pub policy: Option<String>,
}

/// Deterministic semantic decisions made during scheduling.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RenderTrace {
    /// Lens applications in voice and pipe evaluation order.
    pub lens_applications: Vec<LensApplicationTrace>,
    /// Module schema pushouts in source order.
    pub genre_pushouts: Vec<PushoutTrace>,
}

/// A materialised schedule paired with its semantic render trace.
#[derive(Clone, Debug, PartialEq)]
pub struct TracedSchedule {
    /// Concrete schedule.
    pub schedule: Schedule,
    /// Decisions that produced the schedule.
    pub trace: RenderTrace,
}

/// Errors raised by [`schedule`].
#[derive(Debug, Error)]
pub enum ScheduleError {
    /// Internal consistency violation in the Term/Handler pipeline.
    /// Surfaces when the canonical `schedule` wrapper observes an
    /// invariant break in [`crate::handlers::DslSchedHandler`].
    #[error("schedule: internal pipeline error: {detail}")]
    Internal {
        /// Human-readable description of the broken invariant.
        detail: String,
    },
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
    /// An `@seed` directive carried something other than a non-negative integer.
    #[error("`@seed` requires a non-negative integer, got {got}")]
    BadSeed {
        /// Best-effort rendering of the invalid expression.
        got: String,
    },
    /// An `@meter` expression did not form a positive representable cycle.
    #[error("`@meter` requires a positive representable meter, got {got}")]
    BadMeter {
        /// Best-effort rendering of the invalid expression.
        got: String,
    },
    /// An `@tuning` directive did not name a registered tuning table.
    #[error("unknown tuning `{name}`")]
    UnknownTuning {
        /// Name as written in the directive.
        name: String,
        /// Exact directive source range when available.
        span: Option<Span>,
    },
    /// A voice or `let` body referenced a name that was not bound.
    #[error("unknown pattern binding `{name}`")]
    UnknownBinding {
        /// The referenced name.
        name: String,
        /// Exact source range of the reference, when it came from parsed input.
        span: Option<Span>,
    },
    /// A pipe operator's right-hand side was not a known lens function.
    #[error("unknown lens `{name}`")]
    UnknownLens {
        /// The lens function name.
        name: String,
        /// Exact source range of the lens expression, when available.
        span: Option<Span>,
    },
    /// A lens registered in the panproto-vcs lens registry raised an error
    /// during application.
    #[error("lens `{lens}`: {detail}")]
    LensError {
        /// The lens name.
        lens: String,
        /// Renderable detail string from [`neume_lens::LensError`].
        detail: String,
        /// Exact source range of the lens expression, when available.
        span: Option<Span>,
    },
    /// A call expression referenced an unknown pattern function.
    #[error("unknown pattern function `{name}`")]
    UnknownFunction {
        /// The function name.
        name: String,
        /// Exact source range of the call expression, when available.
        span: Option<Span>,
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
    /// A finite-distribution expression could not be constructed or evaluated.
    #[error("distribution `{op}` failed: {detail}")]
    Distribution {
        /// Distribution operation or binding name.
        op: String,
        /// Evaluator or exact-mass failure.
        detail: String,
        /// Exact distribution expression source range, when available.
        span: Option<Span>,
    },
    /// A Markov declaration or realization was invalid.
    #[error("markov `{name}` failed: {detail}")]
    Markov {
        /// Chain binding or operation name.
        name: String,
        /// Checked kernel diagnostic.
        detail: String,
        /// Exact source range, when available.
        span: Option<Span>,
    },
    /// A residue-class sieve expression or interpretation was invalid.
    #[error("sieve `{op}` failed: {detail}")]
    Sieve {
        /// Sieve binding or interpretation name.
        op: String,
        /// Checked construction or evaluation diagnostic.
        detail: String,
        /// Exact source range, when available.
        span: Option<Span>,
    },
    /// A `theory axis : recipe` declaration named a recipe that is
    /// not in any known registry.
    #[error("`theory {axis} : {recipe}`: recipe not found in any registry")]
    UnknownRecipe {
        /// Axis name from the source.
        axis: String,
        /// Recipe name as written in the source.
        recipe: String,
        /// Exact source range of the recipe expression, when available.
        span: Option<Span>,
    },
    /// A harmonic declaration contained an invalid chord or timeline.
    #[error("harmony `{name}`: {detail}")]
    InvalidHarmony {
        /// Field name.
        name: String,
        /// Validation detail.
        detail: String,
        /// Exact declaration source range.
        span: Option<Span>,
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
    /// A `module NAME(params) ...` declared a non-empty parameter
    /// list. Parametric instantiation is not part of the schedule
    /// layer, so a parametric module cannot be lifted into the host
    /// scope without silently discarding its parameters.
    #[error("module `{module}` declares parameters that cannot be instantiated")]
    ParametricModule {
        /// The parametric module's name.
        module: String,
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
    bindings: &'a BTreeMap<String, (Pattern<MidiEvent>, Ticks)>,
    /// Registry used for built-in and extension-provided lens dispatch.
    registry: &'a neume_lens::registry::LensRegistry,
    /// Ordered semantic trace shared by nested evaluators.
    lens_trace: &'a RefCell<Vec<LensApplicationTrace>>,
    /// Exact finite distributions introduced by earlier `let` declarations.
    distributions: &'a BTreeMap<String, Mass<i64>>,
    /// Named sequential stochastic processes introduced by `markov`.
    markov_chains: &'a BTreeMap<String, MarkovChain<u8>>,
    /// Named residue-class Boolean expressions.
    sieves: &'a BTreeMap<String, Sieve>,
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
    /// Named harmonic fields declared earlier in the program.
    harmonic_fields: &'a BTreeMap<String, HarmonicTimeline>,
    bars: u32,
    ppq: u32,
    /// Pointed, grouped cycle in force for the current pattern.
    cycle: CycleForm,
    channel: u8,
    voice_name: String,
    /// Piece and voice seed prefix.
    seed_path: SeedPath,
    /// Source-order coordinates for every call or weighted draw in this body.
    seed_sites: &'a [u32],
    /// Fallback occurrence index for ASTs without source spans.
    ///
    /// Indices are stable until a stochastic site is inserted before this
    /// one. Use an explicit label for edit-stable identity.
    seed_occurrence: &'a Cell<u64>,
}

impl PatternEnv<'_> {
    fn bar_ticks(&self) -> Ticks {
        self.cycle.cycle_ticks()
    }

    fn beat_ticks(&self) -> Ticks {
        Ticks::from(self.ppq)
    }

    fn draw_path(&self, category: &str, label: Option<&str>, span: Option<Span>) -> SeedPath {
        let occurrence = span.filter(|span| !span.is_empty()).map_or_else(
            || {
                let occurrence = self.seed_occurrence.get();
                self.seed_occurrence.set(occurrence.saturating_add(1));
                occurrence
            },
            |span| {
                self.seed_sites
                    .iter()
                    .position(|start| *start == span.start)
                    .map_or(u64::from(span.start), |index| index as u64)
            },
        );
        let site = label.map_or(SeedLabel::Index(occurrence), |name| {
            SeedLabel::Name(name.to_owned())
        });
        self.seed_path
            .child(SeedLabel::Name(category.to_owned()))
            .child(site)
    }
}

/// Evaluate a voice / let body to a `(Pattern<MidiEvent>, span)` pair. `span` is
/// the *declared* length in ticks, which matters for sequential
/// composition: a four-bar `rest(4)` pattern carries no events but
/// still occupies four bars when concatenated with `>>`.
fn eval_pattern_expr(
    expr: &Expr,
    env: &PatternEnv,
) -> Result<(Pattern<MidiEvent>, Ticks), ScheduleError> {
    match expr {
        Expr::MiniString { source } => {
            let opts = MiniOptions {
                duration_bars: env.bars,
                bar_ticks: env.bar_ticks(),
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
        Expr::Identifier { name, span } => {
            env.bindings
                .get(name)
                .cloned()
                .ok_or_else(|| ScheduleError::UnknownBinding {
                    name: name.clone(),
                    span: Some(*span),
                })
        }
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
        Expr::Pipe { left, right, .. } => {
            let (p, span) = eval_pattern_expr(left, env)?;
            apply_lens(&p, span, right, env)
        }
        Expr::WeightedChoice {
            span, label, items, ..
        } => eval_weighted_choice(items, label.as_deref(), Some(*span), env),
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
            // A cycle expands to four repetitions for the finite
            // schedule materialiser.
            let (p, sb) = eval_pattern_expr(body, env)?;
            let period = sb.max(env.bar_ticks());
            Ok((p.repeat(4, period), period * 4))
        }
        Expr::Call {
            func,
            args,
            kwargs,
            span,
        } => apply_function(func, args, kwargs, Some(*span), env),
        Expr::Seed { label, body } => {
            let seed_path = env.seed_path.child(SeedLabel::Name(label.clone()));
            let inner = PatternEnv {
                bindings: env.bindings,
                registry: env.registry,
                lens_trace: env.lens_trace,
                distributions: env.distributions,
                markov_chains: env.markov_chains,
                sieves: env.sieves,
                lens_env: env.lens_env,
                long_lenses: env.long_lenses,
                harmonic_fields: env.harmonic_fields,
                bars: env.bars,
                ppq: env.ppq,
                cycle: env.cycle.clone(),
                channel: env.channel,
                voice_name: env.voice_name.clone(),
                seed_path,
                seed_sites: env.seed_sites,
                seed_occurrence: env.seed_occurrence,
            };
            eval_pattern_expr(body, &inner)
        }
        Expr::Do { body } => {
            // Sequential block: `let` steps add to the local
            // pattern-binding scope; `yield expr` and bare-expression
            // steps evaluate as patterns. The block's value is the
            // last yielded / evaluated pattern, or an empty pattern
            // of one bar when the block produces no yield.
            let mut local_bindings = env.bindings.clone();
            let mut last: Option<(Pattern<MidiEvent>, Ticks)> = None;
            for step in body {
                match step {
                    crate::ast::DoStmt::Let { name, value } => {
                        let inner_env = PatternEnv {
                            bindings: &local_bindings,
                            registry: env.registry,
                            lens_trace: env.lens_trace,
                            distributions: env.distributions,
                            markov_chains: env.markov_chains,
                            sieves: env.sieves,
                            lens_env: env.lens_env,
                            long_lenses: env.long_lenses,
                            harmonic_fields: env.harmonic_fields,
                            bars: env.bars,
                            ppq: env.ppq,
                            cycle: env.cycle.clone(),
                            channel: env.channel,
                            voice_name: env.voice_name.clone(),
                            seed_path: env.seed_path.clone(),
                            seed_sites: env.seed_sites,
                            seed_occurrence: env.seed_occurrence,
                        };
                        let (pat, span) = eval_pattern_expr(value, &inner_env)?;
                        local_bindings.insert(name.clone(), (pat, span));
                    }
                    crate::ast::DoStmt::Yield { value } | crate::ast::DoStmt::Expr { value } => {
                        let inner_env = PatternEnv {
                            bindings: &local_bindings,
                            registry: env.registry,
                            lens_trace: env.lens_trace,
                            distributions: env.distributions,
                            markov_chains: env.markov_chains,
                            sieves: env.sieves,
                            lens_env: env.lens_env,
                            long_lenses: env.long_lenses,
                            harmonic_fields: env.harmonic_fields,
                            bars: env.bars,
                            ppq: env.ppq,
                            cycle: env.cycle.clone(),
                            channel: env.channel,
                            voice_name: env.voice_name.clone(),
                            seed_path: env.seed_path.clone(),
                            seed_sites: env.seed_sites,
                            seed_occurrence: env.seed_occurrence,
                        };
                        last = Some(eval_pattern_expr(value, &inner_env)?);
                    }
                }
            }
            Ok(last
                .unwrap_or_else(|| (Pattern::empty(""), Ticks::from(env.bars) * env.bar_ticks())))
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
            Ok((Pattern::empty(""), Ticks::from(env.bars) * env.bar_ticks()))
        }
        Expr::Perform { .. } => {
            // `perform :op(args)` outside an improv kernel evaluates
            // to silence: the schedule layer has no effect handlers
            // to dispatch to. The kernel module's interpreter
            // dispatches inside `improv kernel ... handler do ...`.
            Ok((Pattern::empty(""), Ticks::from(env.bars) * env.bar_ticks()))
        }
        other => Err(ScheduleError::UnschedulableVoiceBody {
            voice: env.voice_name.clone(),
            form: expr_form_tag(other),
        }),
    }
}

fn apply_lens(
    p: &Pattern<MidiEvent>,
    span: Ticks,
    rhs: &Expr,
    env: &PatternEnv,
) -> Result<(Pattern<MidiEvent>, Ticks), ScheduleError> {
    let error_span = rhs.span();
    let (func, args, kwargs) = match rhs {
        Expr::Call {
            func, args, kwargs, ..
        } => (func.as_str(), args.as_slice(), kwargs.as_slice()),
        Expr::Identifier { name, .. } => (name.as_str(), &[][..], &[][..]),
        other => {
            return Err(ScheduleError::UnschedulableVoiceBody {
                voice: env.voice_name.clone(),
                form: expr_form_tag(other),
            });
        }
    };

    let occurrence = error_span.filter(|span| !span.is_empty()).map_or_else(
        || {
            let occurrence = env.seed_occurrence.get();
            env.seed_occurrence.set(occurrence.saturating_add(1));
            occurrence
        },
        |span| {
            env.seed_sites
                .iter()
                .position(|start| *start == span.start)
                .map_or(u64::from(span.start), |index| index as u64)
        },
    );
    let seed_override = kwargs
        .iter()
        .find(|kw| kw.key == "seed")
        .and_then(|kw| eval_numeric_const(&kw.value))
        .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
        .map(|value| value as u64);

    // `compose(l1, l2, ..., lN)` is the lens-of-lenses combinator
    // documented in the categorical-content header of the example
    // programs. Apply each lens in left-to-right order, threading the
    // pattern through. Empty `compose()` is the identity lens.
    if func == "compose" {
        let mut out = p.clone();
        let mut cur_span = span;
        let compose_path = seed_override.map_or_else(
            || {
                env.seed_path
                    .child(SeedLabel::Name("compose".to_owned()))
                    .child(SeedLabel::Index(occurrence))
            },
            SeedPath::root,
        );
        let compose_env = PatternEnv {
            bindings: env.bindings,
            registry: env.registry,
            lens_trace: env.lens_trace,
            distributions: env.distributions,
            markov_chains: env.markov_chains,
            sieves: env.sieves,
            lens_env: env.lens_env,
            long_lenses: env.long_lenses,
            harmonic_fields: env.harmonic_fields,
            bars: env.bars,
            ppq: env.ppq,
            cycle: env.cycle.clone(),
            channel: env.channel,
            voice_name: env.voice_name.clone(),
            seed_path: compose_path,
            seed_sites: env.seed_sites,
            seed_occurrence: env.seed_occurrence,
        };
        for arg in args {
            let (next, next_span) = apply_lens(&out, cur_span, arg, &compose_env)?;
            out = next;
            cur_span = next_span;
        }
        return Ok((out, cur_span));
    }

    // Dispatch through the panproto-vcs-friendly lens registry.
    // Built-in lens names live in `neume_lens::default_registry()`; the
    // user-defined `lens_env` / `long_lenses` paths remain as fallback for
    // short-form `let f = humanize(...)` lenses (which expand to expression
    // bodies that re-enter the evaluator) and long-form `lens NAME : src -> tgt`
    // rule tables (which apply pitch rewrites against a recipe domain).
    let registry = env.registry;
    let harmonic_context = if func == "chord" {
        lens_args_field(args)
            .and_then(|name| env.harmonic_fields.get(name))
            .cloned()
            .map(|timeline| {
                Arc::new(timeline) as Arc<dyn neume_core::HarmonicContext + Send + Sync>
            })
    } else {
        None
    };
    let ctx = LensCtx {
        span,
        cycle: env.cycle.clone(),
        ppq: env.ppq,
        channel: env.channel,
        voice_name: env.voice_name.clone(),
        seed_path: env.seed_path.clone(),
        seed_occurrence: occurrence,
        seed_override,
        harmonic_context,
    };
    let lens_args: Vec<LensArg> = args.iter().map(expr_to_lens_arg).collect();
    if let Some(_lens) = registry.get(func) {
        record_lens_application(env, func, args, kwargs, seed_override);
        return registry
            .apply(func, p, &lens_args, &ctx)
            .map_err(|e| ScheduleError::LensError {
                lens: func.to_owned(),
                detail: e.to_string(),
                span: error_span,
            });
    }
    // Fallback: user-defined lenses (short form or long form).
    if let Some(body) = env.lens_env.get(func).cloned() {
        record_lens_application(env, func, args, kwargs, seed_override);
        let invocation_path = seed_override.map_or_else(
            || {
                env.seed_path
                    .child(SeedLabel::Name(func.to_owned()))
                    .child(SeedLabel::Index(occurrence))
            },
            SeedPath::root,
        );
        return eval_pattern_expr_with_extra_bindings(
            &body,
            env,
            "__in__",
            p,
            span,
            invocation_path,
        );
    }
    if let Some(rules) = env.long_lenses.get(func) {
        record_lens_application(env, func, args, kwargs, seed_override);
        return Ok((apply_long_lens_rules(p, rules), span));
    }
    // No built-in registry hit and no user-defined fallback: unknown lens.
    Err(ScheduleError::UnknownLens {
        name: func.to_owned(),
        span: error_span,
    })
}

fn record_lens_application(
    env: &PatternEnv<'_>,
    lens: &str,
    args: &[Expr],
    kwargs: &[crate::ast::KwArg],
    seed: Option<u64>,
) {
    let mut canonical_args = args.iter().map(render_expr).collect::<Vec<_>>();
    canonical_args.extend(
        kwargs
            .iter()
            .map(|kwarg| format!("{}={}", kwarg.key, render_expr(&kwarg.value))),
    );
    env.lens_trace.borrow_mut().push(LensApplicationTrace {
        voice: env.voice_name.clone(),
        lens: lens.to_owned(),
        args: canonical_args,
        seed,
    });
}

/// Evaluate a `weighted_choice [(p1, x1), (p2, x2), ...]` expression.
/// The items are expected to be tuple expressions `(weight, value)`;
/// the evaluator draws one entry from the current voice's hierarchical
/// draw-site path.
fn eval_weighted_choice(
    items: &[Expr],
    label: Option<&str>,
    span: Option<Span>,
    env: &PatternEnv,
) -> Result<(Pattern<MidiEvent>, Ticks), ScheduleError> {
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
    let weights = quantize_schedule_weights(
        &pairs.iter().map(|(weight, _)| *weight).collect::<Vec<_>>(),
        "weighted_choice",
        span,
    )?;
    let mass = Mass::weighted(weights.into_iter().zip(0..pairs.len())).map_err(|error| {
        ScheduleError::Distribution {
            op: "weighted_choice".to_owned(),
            detail: error.to_string(),
            span,
        }
    })?;
    let picked = mass.sample(&env.draw_path("weighted_choice", label, span));
    eval_pattern_expr(pairs[picked].1, env)
}

fn quantize_schedule_weights(
    weights: &[f64],
    op: &str,
    span: Option<Span>,
) -> Result<Vec<u64>, ScheduleError> {
    if weights
        .iter()
        .any(|weight| !weight.is_finite() || *weight < 0.0)
    {
        return Err(ScheduleError::Distribution {
            op: op.to_owned(),
            detail: "weights must be non-negative and finite".to_owned(),
            span,
        });
    }
    let total = weights.iter().sum::<f64>();
    if weights.is_empty() || total <= 0.0 || !total.is_finite() {
        return Err(ScheduleError::Distribution {
            op: op.to_owned(),
            detail: "weights must have positive finite total mass".to_owned(),
            span,
        });
    }
    const GRID: f64 = (1_u64 << 32) as f64;
    Ok(weights
        .iter()
        .map(|weight| {
            if *weight == 0.0 {
                0
            } else {
                ((*weight / total) * GRID).round().max(1.0) as u64
            }
        })
        .collect())
}

fn eval_pattern_expr_with_extra_bindings(
    expr: &Expr,
    base: &PatternEnv,
    extra_name: &str,
    pattern: &Pattern<MidiEvent>,
    span: Ticks,
    seed_path: SeedPath,
) -> Result<(Pattern<MidiEvent>, Ticks), ScheduleError> {
    let mut bindings = base.bindings.clone();
    bindings.insert(extra_name.to_owned(), (pattern.clone(), span));
    let seed_sites = stochastic_site_spans(expr);
    let env = PatternEnv {
        bindings: &bindings,
        registry: base.registry,
        lens_trace: base.lens_trace,
        distributions: base.distributions,
        markov_chains: base.markov_chains,
        sieves: base.sieves,
        lens_env: base.lens_env,
        long_lenses: base.long_lenses,
        harmonic_fields: base.harmonic_fields,
        bars: base.bars,
        ppq: base.ppq,
        cycle: base.cycle.clone(),
        channel: base.channel,
        voice_name: base.voice_name.clone(),
        seed_path,
        seed_sites: &seed_sites,
        seed_occurrence: base.seed_occurrence,
    };
    eval_pattern_expr(expr, &env)
}

fn is_distribution_expr(expr: &Expr, distributions: &BTreeMap<String, Mass<i64>>) -> bool {
    match expr {
        Expr::Identifier { name, .. } => distributions.contains_key(name),
        Expr::Call { func, .. } => {
            matches!(func.as_str(), "dist" | "mix" | "condition" | "temper")
        }
        _ => false,
    }
}

fn is_markov_expr(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Call { func, .. } if matches!(func.as_str(), "markov_estimate" | "markov_inline")
    )
}

fn is_sieve_expr(expr: &Expr, sieves: &BTreeMap<String, Sieve>) -> bool {
    match expr {
        Expr::Identifier { name, .. } => sieves.contains_key(name),
        Expr::Call { func, .. } => matches!(
            func.as_str(),
            "sieve_class"
                | "sieve_union"
                | "sieve_intersection"
                | "sieve_complement"
                | "sieve_empty"
                | "sieve_full"
        ),
        _ => false,
    }
}

fn eval_sieve_expr(expression: &Expr, sieves: &BTreeMap<String, Sieve>) -> Result<Sieve, String> {
    match expression {
        Expr::Identifier { name, .. } => sieves
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown sieve binding `{name}`")),
        Expr::Call { func, args, .. } => match (func.as_str(), args.as_slice()) {
            ("sieve_class", [modulus, shift]) => {
                let modulus = expect_u64(modulus)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or_else(|| "sieve modulus must fit a positive u32".to_owned())?;
                let shift = expect_u64(shift)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or_else(|| "sieve shift must fit u32".to_owned())?;
                Sieve::class(modulus, shift).map_err(|error| error.to_string())
            }
            ("sieve_union", [left, right]) => {
                Ok(eval_sieve_expr(left, sieves)?.union(eval_sieve_expr(right, sieves)?))
            }
            ("sieve_intersection", [left, right]) => {
                Ok(eval_sieve_expr(left, sieves)?.intersection(eval_sieve_expr(right, sieves)?))
            }
            ("sieve_complement", [body]) => Ok(eval_sieve_expr(body, sieves)?.complement()),
            ("sieve_empty", []) => Ok(Sieve::Empty),
            ("sieve_full", []) => Ok(Sieve::Full),
            _ => Err(format!("malformed sieve operation `{func}`")),
        },
        other => Err(format!(
            "expected a sieve expression, got {}",
            render_expr(other)
        )),
    }
}

fn markov_pitch(expression: &Expr) -> Result<u8, String> {
    match expression {
        Expr::Number {
            value, is_float, ..
        } if !is_float
            && value.fract() == 0.0
            && value.is_finite()
            && (0.0..=127.0).contains(value) =>
        {
            Ok(*value as u8)
        }
        Expr::PitchAtom { midi, .. } => u8::try_from(*midi)
            .ok()
            .filter(|pitch| *pitch <= 127)
            .ok_or_else(|| format!("pitch {midi} is outside MIDI range")),
        Expr::StringLit { value } | Expr::MiniString { source: value } => {
            let canonical = match value.as_str() {
                "k" => "bd",
                "s" => "sd",
                "h" => "hh",
                other => other,
            };
            crate::mini::drum_pitch(canonical)
                .ok_or_else(|| format!("unknown Markov drum symbol `{value}`"))
        }
        other => Err(format!(
            "expected MIDI pitch or drum symbol, got {}",
            render_expr(other)
        )),
    }
}

fn eval_markov_expr(
    expression: &Expr,
    patterns: &BTreeMap<String, (Pattern<MidiEvent>, Ticks)>,
    voices: &BTreeMap<String, Pattern<MidiEvent>>,
) -> Result<MarkovChain<u8>, String> {
    let Expr::Call { func, args, .. } = expression else {
        return Err("expected a Markov declaration".to_owned());
    };
    let order = args
        .first()
        .and_then(expect_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "order must be a non-negative platform-sized integer".to_owned())?;
    match (func.as_str(), args.as_slice()) {
        (
            "markov_estimate",
            [
                _,
                Expr::Symbol { name: axis },
                Expr::Identifier { name: voice, .. },
            ],
        ) => {
            if axis != "pitch" {
                return Err(format!(
                    "unsupported estimation axis :{axis}; only :pitch is defined"
                ));
            }
            let pattern = voices
                .get(voice)
                .or_else(|| patterns.get(voice).map(|(pattern, _)| pattern))
                .ok_or_else(|| format!("source voice `{voice}` must be declared earlier"))?;
            let corpus = vec![
                pattern
                    .events()
                    .iter()
                    .map(MidiEvent::pitch)
                    .collect::<Vec<_>>(),
            ];
            let kernel = StochKernel::estimate(order, &corpus, Smoothing::None)
                .map_err(|error| error.to_string())?;
            MarkovChain::new(order, kernel).map_err(|error| error.to_string())
        }
        ("markov_inline", [_, Expr::ListExpr { items: states }]) => {
            if order != 1 {
                return Err(
                    "inline scalar-key tables currently require order 1; use estimation for higher orders"
                        .to_owned(),
                );
            }
            let mut table = BTreeMap::new();
            let mut fallback_weights = BTreeMap::<u8, u64>::new();
            for state in states {
                let Expr::TupleExpr { items } = state else {
                    return Err(
                        "inline table state must be a (state, transitions) tuple".to_owned()
                    );
                };
                let [state_symbol, Expr::ListExpr { items: transitions }] = items.as_slice() else {
                    return Err("inline table state must contain a transition list".to_owned());
                };
                let state_pitch = markov_pitch(state_symbol)?;
                let mut weighted = Vec::with_capacity(transitions.len());
                for transition in transitions {
                    let Expr::TupleExpr { items } = transition else {
                        return Err("transition must be a (symbol, weight) tuple".to_owned());
                    };
                    let [next_symbol, weight_expr] = items.as_slice() else {
                        return Err("transition must contain a symbol and weight".to_owned());
                    };
                    let next = markov_pitch(next_symbol)?;
                    let weight = expect_u64(weight_expr).ok_or_else(|| {
                        "transition weight must be a non-negative integer".to_owned()
                    })?;
                    let total = fallback_weights.entry(next).or_default();
                    *total = total
                        .checked_add(weight)
                        .ok_or_else(|| "transition weight total overflowed".to_owned())?;
                    weighted.push((weight, next));
                }
                let mass = Mass::weighted(weighted).map_err(|error| error.to_string())?;
                if table.insert(vec![state_pitch], mass).is_some() {
                    return Err(format!("duplicate inline state {state_pitch}"));
                }
            }
            let fallback = Mass::weighted(
                fallback_weights
                    .into_iter()
                    .map(|(symbol, weight)| (weight, symbol)),
            )
            .map_err(|error| error.to_string())?;
            MarkovChain::new(order, StochKernel::new(table, fallback))
                .map_err(|error| error.to_string())
        }
        _ => Err("malformed Markov declaration".to_owned()),
    }
}

fn eval_distribution_expr(
    expr: &Expr,
    distributions: &BTreeMap<String, Mass<i64>>,
    sieves: &BTreeMap<String, Sieve>,
    harmonic_fields: &BTreeMap<String, HarmonicTimeline>,
) -> Result<Mass<i64>, String> {
    match expr {
        Expr::Identifier { name, .. } => distributions
            .get(name)
            .cloned()
            .ok_or_else(|| format!("unknown distribution binding `{name}`")),
        Expr::Call { func, args, .. } if func == "mix" => {
            let [Expr::ListExpr { items }] = args.as_slice() else {
                return Err("mix expects a list of (weight, distribution) tuples".to_owned());
            };
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                let Expr::TupleExpr { items: tuple } = item else {
                    return Err("mix expects a list of (weight, distribution) tuples".to_owned());
                };
                if tuple.len() != 2 {
                    return Err("mix expects a list of (weight, distribution) tuples".to_owned());
                }
                let weight = eval_numeric_const(&tuple[0])
                    .filter(|value| {
                        value.is_finite()
                            && *value >= 0.0
                            && value.fract() == 0.0
                            && *value <= u64::MAX as f64
                    })
                    .ok_or_else(|| "mix weights must be non-negative integers".to_owned())?
                    as u64;
                let part =
                    eval_distribution_expr(&tuple[1], distributions, sieves, harmonic_fields)?;
                parts.push((weight, part));
            }
            Mass::mix(&parts).map_err(|error| error.to_string())
        }
        Expr::Call { func, args, .. } if func == "condition" => {
            let [dist_expr, predicate_expr] = args.as_slice() else {
                return Err("condition expects a distribution and predicate".to_owned());
            };
            let dist = eval_distribution_expr(dist_expr, distributions, sieves, harmonic_fields)?;
            if is_sieve_expr(predicate_expr, sieves) {
                let sieve = eval_sieve_expr(predicate_expr, sieves)?;
                return dist
                    .condition(|value| sieve.contains(*value))
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| {
                        "condition by sieve removed all distribution support".to_owned()
                    });
            }
            let Expr::Symbol { name: predicate } = predicate_expr else {
                return Err("condition predicate must be a symbol or sieve".to_owned());
            };
            let selected = match predicate.as_str() {
                "even" => dist.condition(|value| value.rem_euclid(2) == 0),
                "odd" => dist.condition(|value| value.rem_euclid(2) == 1),
                "positive" => dist.condition(|value| *value > 0),
                "nonnegative" => dist.condition(|value| *value >= 0),
                "midi" => dist.condition(|value| (0..=127).contains(value)),
                "in_field" => {
                    let mut fields = harmonic_fields.values();
                    let Some(field) = fields.next() else {
                        return Err(
                            ":in_field requires exactly one harmony declaration; none is active"
                                .to_owned(),
                        );
                    };
                    if fields.next().is_some() {
                        let names = harmonic_fields
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ");
                        return Err(format!(
                            ":in_field is ambiguous with multiple harmony declarations: {names}"
                        ));
                    }
                    dist.condition(|value| {
                        u8::try_from(*value).is_ok_and(|pitch| {
                            pitch <= 127 && field.is_chord_tone(pitch, Ticks::from(0))
                        })
                    })
                }
                _ => return Err(format!("unknown distribution predicate :{predicate}")),
            }
            .map_err(|error| error.to_string())?;
            selected.ok_or_else(|| {
                format!("condition by :{predicate} removed all distribution support")
            })
        }
        Expr::Call { func, args, .. } if func == "temper" => {
            let [dist_expr, beta_expr] = args.as_slice() else {
                return Err("temper expects a distribution and non-negative exponent".to_owned());
            };
            let dist = eval_distribution_expr(dist_expr, distributions, sieves, harmonic_fields)?;
            let beta = eval_numeric_const(beta_expr)
                .filter(|value| value.is_finite() && *value >= 0.0)
                .ok_or_else(|| "temper exponent must be non-negative and finite".to_owned())?;
            const BETA_SCALE: u64 = 1_000_000;
            if beta > u64::MAX as f64 / BETA_SCALE as f64 {
                return Err("temper exponent is too large".to_owned());
            }
            dist.temper(num_rational::Ratio::new(
                (beta * BETA_SCALE as f64).round() as u64,
                BETA_SCALE,
            ))
            .map_err(|error| error.to_string())
        }
        _ => {
            let env = distributions.iter().fold(
                crate::eval::Env::empty(),
                |env, (name, distribution)| {
                    env.bind(name, crate::eval::Value::Dist(distribution.clone()))
                },
            );
            match crate::eval::eval(&env, expr).map_err(|error| error.to_string())? {
                crate::eval::Value::Dist(dist) => Ok(dist),
                crate::eval::Value::DeferredCondition { .. } => Err(
                    "contextual condition must be resolved by the schedule evaluator".to_owned(),
                ),
                _ => Err("expression did not evaluate to a distribution".to_owned()),
            }
        }
    }
}

fn apply_function(
    name: &str,
    args: &[Expr],
    kwargs: &[crate::ast::KwArg],
    span: Option<Span>,
    env: &PatternEnv,
) -> Result<(Pattern<MidiEvent>, Ticks), ScheduleError> {
    use rand::RngExt;
    match name {
        "sieve_rhythm" => {
            let [sieve_expression, unit_expression] = args else {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "a sieve and rhythmic fraction",
                    got: format!("{} args", args.len()),
                });
            };
            let sieve = eval_sieve_expr(sieve_expression, env.sieves).map_err(|detail| {
                ScheduleError::Sieve {
                    op: name.to_owned(),
                    detail,
                    span,
                }
            })?;
            let unit = eval_numeric_const(unit_expression)
                .filter(|value| value.is_finite() && *value > 0.0)
                .map(|value| (value * f64::from(env.ppq) * 4.0).round() as Ticks)
                .filter(|ticks| *ticks > 0)
                .ok_or_else(|| ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "a positive rhythmic fraction",
                    got: render_expr(unit_expression),
                })?;
            let total_span = Ticks::from(env.bars) * env.bar_ticks();
            let events = sieve
                .onsets_in(TickRange::new(0, total_span), unit)
                .into_iter()
                .map(|tick| {
                    MidiEvent::new(
                        tick,
                        unit.min(total_span.saturating_sub(tick)).max(1),
                        36,
                        100,
                        env.channel,
                    )
                    .expect("sieve realization uses bounded MIDI fields")
                });
            Ok((
                Pattern::from_events(events, env.voice_name.clone()),
                total_span,
            ))
        }
        "sieve_field" => {
            let [sieve_expression, Expr::Symbol { name: carrier }] = args else {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "a sieve and :pc12",
                    got: args.iter().map(render_expr).collect::<Vec<_>>().join(", "),
                });
            };
            if carrier != "pc12" {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "the certified :pc12 carrier",
                    got: format!(":{carrier}"),
                });
            }
            let sieve = eval_sieve_expr(sieve_expression, env.sieves).map_err(|detail| {
                ScheduleError::Sieve {
                    op: name.to_owned(),
                    detail,
                    span,
                }
            })?;
            let classes = sieve.pitch_classes::<12>();
            let total_span = Ticks::from(env.bars) * env.bar_ticks();
            if classes.is_empty() {
                return Ok((Pattern::empty(env.voice_name.clone()), total_span));
            }
            let grid = (total_span / Ticks::try_from(classes.len()).unwrap_or(1)).max(1);
            let events = classes.into_iter().enumerate().map(|(index, pitch_class)| {
                MidiEvent::new(
                    Ticks::try_from(index)
                        .unwrap_or(Ticks::MAX)
                        .saturating_mul(grid),
                    grid,
                    60 + pitch_class.value() as u8,
                    100,
                    env.channel,
                )
                .expect("pitch-class sieve realization uses bounded MIDI fields")
            });
            Ok((
                Pattern::from_events(events, env.voice_name.clone()),
                total_span,
            ))
        }
        "markov_unfold" | "markov_stream" => {
            let (chain_expr, init_expr, requested_steps) = match (name, args) {
                ("markov_unfold", [chain, init, steps]) => {
                    let steps = expect_u64(steps)
                        .and_then(|value| usize::try_from(value).ok())
                        .filter(|steps| *steps > 0)
                        .ok_or_else(|| ScheduleError::BadArg {
                            func: name.to_owned(),
                            expected: "a positive step count",
                            got: render_expr(steps),
                        })?;
                    (chain, Some(init), Some(steps))
                }
                ("markov_stream", [chain]) => (chain, None, None),
                ("markov_stream", [chain, init]) => (chain, Some(init), None),
                _ => {
                    return Err(ScheduleError::BadArg {
                        func: name.to_owned(),
                        expected: if name == "markov_unfold" {
                            "chain, initial list, and step count"
                        } else {
                            "chain and optional initial list"
                        },
                        got: format!("{} args", args.len()),
                    });
                }
            };
            let Expr::Identifier {
                name: chain_name, ..
            } = chain_expr
            else {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "a named Markov chain",
                    got: render_expr(chain_expr),
                });
            };
            let chain = env
                .markov_chains
                .get(chain_name)
                .ok_or_else(|| ScheduleError::Markov {
                    name: chain_name.clone(),
                    detail: "unknown chain binding".to_owned(),
                    span,
                })?;
            let init = match init_expr {
                Some(Expr::ListExpr { items }) => items
                    .iter()
                    .map(markov_pitch)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|detail| ScheduleError::Markov {
                        name: chain_name.clone(),
                        detail,
                        span,
                    })?,
                Some(other) => {
                    return Err(ScheduleError::BadArg {
                        func: name.to_owned(),
                        expected: "an initial symbol list",
                        got: render_expr(other),
                    });
                }
                None => chain.initial_state().map(<[u8]>::to_vec).ok_or_else(|| {
                    ScheduleError::Markov {
                        name: chain_name.clone(),
                        detail: "chain has no explicit state to use as an initial window"
                            .to_owned(),
                        span,
                    }
                })?,
            };
            let total_span = Ticks::from(env.bars) * env.bar_ticks();
            let steps = requested_steps.unwrap_or_else(|| {
                usize::try_from(env.bars.max(1))
                    .unwrap_or(1)
                    .saturating_mul(16)
            });
            let symbols = if name == "markov_stream" {
                let grid = (total_span / Ticks::try_from(steps).unwrap_or(1)).max(1);
                let channel = env.channel;
                let stream = chain
                    .stream(init, env.draw_path(name, None, span), move |pitch| {
                        MidiEvent::new(0, grid, *pitch, 100, channel)
                            .expect("Markov realization clamps MIDI fields")
                    })
                    .map_err(|error| ScheduleError::Markov {
                        name: chain_name.clone(),
                        detail: error.to_string(),
                        span,
                    })?;
                let events = stream.take(total_span);
                return Ok((Pattern::from_events(events, chain_name), total_span));
            } else if steps <= init.len() {
                init[..steps].to_vec()
            } else {
                chain
                    .unfold(
                        init.clone(),
                        steps - init.len(),
                        &env.draw_path(name, None, span),
                    )
                    .map_err(|error| ScheduleError::Markov {
                        name: chain_name.clone(),
                        detail: error.to_string(),
                        span,
                    })?
            };
            let grid = (total_span / Ticks::try_from(symbols.len()).unwrap_or(1)).max(1);
            let events = symbols.into_iter().enumerate().map(|(index, pitch)| {
                MidiEvent::new(
                    Ticks::try_from(index)
                        .unwrap_or(Ticks::MAX)
                        .saturating_mul(grid),
                    grid,
                    pitch,
                    100,
                    env.channel,
                )
                .expect("Markov realization clamps MIDI fields")
            });
            Ok((Pattern::from_events(events, chain_name), total_span))
        }
        "draw" => {
            let [dist_expr] = args else {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "draw distribution",
                    got: format!("{} args", args.len()),
                });
            };
            let dist = eval_distribution_expr(
                dist_expr,
                env.distributions,
                env.sieves,
                env.harmonic_fields,
            )
            .map_err(|detail| ScheduleError::Distribution {
                op: "draw".to_owned(),
                detail,
                span,
            })?;
            let pitch = dist.sample(&env.draw_path("draw", None, span));
            let pitch = u8::try_from(pitch)
                .ok()
                .filter(|pitch| *pitch <= 127)
                .ok_or_else(|| ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "distribution supported on MIDI pitches 0..=127",
                    got: pitch.to_string(),
                })?;
            let duration = Ticks::from(env.bars) * env.bar_ticks();
            let event = MidiEvent::new(Ticks::from(0), duration, pitch, 100, env.channel).map_err(
                |error| ScheduleError::Distribution {
                    op: "draw".to_owned(),
                    detail: error.to_string(),
                    span,
                },
            )?;
            Ok((
                Pattern::from_events(std::iter::once(event), "draw"),
                duration,
            ))
        }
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
                bar_ticks: env.bar_ticks(),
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
            // uniform probability, seeded from the enclosing voice's
            // draw-site path. Argument-less form: `random()` returns an empty
            // pattern (a *value* random would need a different
            // return type; the pattern-typed evaluator picks an
            // empty span). Two-arg form: `random(lo, hi)` picks one
            // expression at random from a list literal.
            //
            // The canonical form the grammar emits is
            //   `random [ "60 62 64", "60 64 67" ]`
            // which is `Expr::Call { func: "random", args: [List{..}] }`.
            // Single-list form: pick uniformly from list items.
            let (label, args) = stochastic_label(args, kwargs);
            let mut rng = env.draw_path("random", label, span).rng();
            if args.len() == 1 {
                if let Expr::ListExpr { items } = &args[0] {
                    let count = items.len().max(1);
                    let pick = (rng.random::<f64>() * count as f64) as usize;
                    let pick = pick.min(count - 1);
                    return eval_pattern_expr(&items[pick], env);
                }
            }
            // Multi-arg form: treat positional args as the choice set.
            if !args.is_empty() {
                let pick = (rng.random::<f64>() * args.len() as f64) as usize;
                let pick = pick.min(args.len() - 1);
                return eval_pattern_expr(&args[pick], env);
            }
            Ok((Pattern::empty(""), Ticks::from(env.bars) * env.bar_ticks()))
        }
        "bar" | "beat" | "tick" => {
            // Trigger-source constructors. Used as cue-trigger
            // bodies: `cue 'A' = bar(64)` fires the cue at the
            // start of bar 64. The constructed pattern is a single
            // tick-zero MidiEvent placed at the requested tick;
            // the audio thread's cue watcher dispatches the
            // matching `on cue 'A'` handler when the event fires.
            let n = expect_i32(args.first(), name)? as i64;
            let tick = match name {
                "bar" => Ticks::from(n as i32) * env.bar_ticks(),
                "beat" => Ticks::from(n as i32) * env.beat_ticks(),
                "tick" => Ticks::from(n as i32),
                _ => unreachable!(),
            };
            let ev = MidiEvent::new(tick, Ticks::from(1), 60, 100, env.channel).map_err(|_| {
                ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "non-negative tick / bar / beat",
                    got: n.to_string(),
                }
            })?;
            let span = (tick + Ticks::from(1)).max(env.bar_ticks());
            Ok((
                Pattern::from_events(std::iter::once(ev), name.to_owned()),
                span,
            ))
        }
        "probability" => {
            // `probability(p, body)` evaluates `body` with probability
            // `p` (clamped to `[0, 1]`); otherwise returns an empty
            // pattern of the same span as `body` would have produced.
            // The Bernoulli draw is seeded from the voice's draw-site path.
            let (label, args) = stochastic_label(args, kwargs);
            if args.len() < 2 {
                return Err(ScheduleError::BadArg {
                    func: name.to_owned(),
                    expected: "probability(p, body)",
                    got: format!("{} args", args.len()),
                });
            }
            let p = eval_numeric_const(&args[0]).unwrap_or(0.0).clamp(0.0, 1.0);
            const GRID: u64 = 1_u64 << 32;
            let true_weight = (p * GRID as f64).round() as u64;
            let false_weight = GRID.saturating_sub(true_weight);
            let bernoulli =
                Mass::weighted([(false_weight, false), (true_weight, true)]).map_err(|error| {
                    ScheduleError::Distribution {
                        op: "probability".to_owned(),
                        detail: error.to_string(),
                        span,
                    }
                })?;
            if bernoulli.sample(&env.draw_path("probability", label, span)) {
                eval_pattern_expr(&args[1], env)
            } else {
                let (_, span) = eval_pattern_expr(&args[1], env)?;
                Ok((Pattern::empty(""), span))
            }
        }
        other => Err(ScheduleError::UnknownFunction {
            name: other.to_owned(),
            span,
        }),
    }
}

fn stochastic_label<'a>(
    args: &'a [Expr],
    kwargs: &'a [crate::ast::KwArg],
) -> (Option<&'a str>, &'a [Expr]) {
    if let Some(Expr::Symbol { name }) = args.first() {
        return (Some(name.as_str()), &args[1..]);
    }
    let label = kwargs
        .iter()
        .find(|kw| kw.key == "label")
        .and_then(|kw| match &kw.value {
            Expr::Symbol { name }
            | Expr::Identifier { name, .. }
            | Expr::StringLit { value: name } => Some(name.as_str()),
            _ => None,
        });
    (label, args)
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

fn render_expr_opt(arg: Option<&Expr>) -> String {
    arg.map_or_else(|| "<missing>".to_owned(), render_expr)
}

/// Walk a parsed Program and materialise every mini-string voice
/// into a Pattern<MidiEvent> keyed by voice name; collect every section binding
/// into a `SectionPlan`; pick up `@bpm` / `@ppq` directives along the
/// way. Other top-level statements (theory, bus, device, surface,
/// mapping, lens, let, import, export, module, cue, on_cue,
/// constraint, zoom, hook, album, macro, mod, send, scene, improv)
/// are recorded only insofar as they affect downstream voice/section
/// rendering, so they are visible but skipped.
/// Materialise a `Program` into a `Schedule` via the unified
/// Term/Handler pipeline.
///
/// Internally constructs a single `Term` perform of
/// `EffectFamily::Sched / schedule_program` and drives it through
/// [`crate::handlers::DslSchedHandler`]. The Handler is the
/// canonical execution path; this function is its only entry point
/// from outside `neume-dsl`.
pub fn schedule(prog: &Program) -> Result<Schedule, ScheduleError> {
    let registry = neume_lens::default_registry();
    schedule_with_registry(prog, &registry)
}

/// Materialise a program using a caller-supplied lens registry.
///
/// This is the extension-aware scheduling entry point. Registry lenses are
/// dispatched before source-defined short and long lens fallbacks.
pub fn schedule_with_registry(
    prog: &Program,
    registry: &neume_lens::registry::LensRegistry,
) -> Result<Schedule, ScheduleError> {
    use neume_effect::{Effect, EffectFamily, Term, run};
    use panproto_gat::ModelValue;

    let mut handler = crate::handlers::DslSchedHandler::with_registry(prog, registry);
    let term: Term<()> = Term::perform(
        Effect::new(EffectFamily::Sched, "schedule_program", ModelValue::Null),
        |_| (),
    );
    match run(term, &mut handler) {
        Ok(()) => handler
            .last_schedule
            .take()
            .ok_or_else(|| ScheduleError::Internal {
                detail: "DslSchedHandler returned Ok but produced no schedule".to_owned(),
            }),
        Err(_) => handler.last_error.take().map_or_else(
            || {
                Err(ScheduleError::Internal {
                    detail: "DslSchedHandler returned Err with no captured ScheduleError".into(),
                })
            },
            Err,
        ),
    }
}

/// Materialise a program and retain the ordered semantic render trace.
pub fn schedule_traced(prog: &Program) -> Result<TracedSchedule, ScheduleError> {
    let registry = neume_lens::default_registry();
    schedule_traced_with_registry(prog, &registry)
}

/// Materialise and trace a program using a caller-supplied lens registry.
pub fn schedule_traced_with_registry(
    prog: &Program,
    registry: &neume_lens::registry::LensRegistry,
) -> Result<TracedSchedule, ScheduleError> {
    schedule_impl_traced_with_registry(prog, registry)
}

/// Direct interpreter for `schedule`. Called by
/// [`crate::handlers::DslSchedHandler`]; never invoked directly
/// from outside `neume-dsl` (use [`schedule`] instead).
pub(crate) fn schedule_impl(prog: &Program) -> Result<Schedule, ScheduleError> {
    let registry = neume_lens::default_registry();
    schedule_impl_with_registry(prog, &registry)
}

/// Direct scheduler interpreter with an explicit lens registry.
pub(crate) fn schedule_impl_with_registry(
    prog: &Program,
    registry: &neume_lens::registry::LensRegistry,
) -> Result<Schedule, ScheduleError> {
    schedule_impl_traced_with_registry(prog, registry).map(|traced| traced.schedule)
}

fn schedule_impl_traced_with_registry(
    prog: &Program,
    registry: &neume_lens::registry::LensRegistry,
) -> Result<TracedSchedule, ScheduleError> {
    let genre_pushouts = prog
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Stmt::ModuleDecl { extends, .. } if extends.len() > 1 => Some(PushoutTrace {
                inputs: extends.clone(),
                policy: None,
            }),
            _ => None,
        })
        .collect();
    crate::theory_check::check_theory_decls(prog)?;
    crate::theory_check::check_module_pushouts(prog)?;
    crate::theory_check::check_program_theory(prog, "schedule")?;
    crate::lens_laws::check_lens_laws(prog)?;
    crate::kernel::check_kernels(prog)?;
    crate::constraint_check::check_constraints(prog)?;
    crate::module_merge::check_parametric_modules(prog)?;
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
    let mut voices: BTreeMap<String, Pattern<MidiEvent>> = BTreeMap::new();
    let mut harmonies: BTreeMap<String, HarmonicTimeline> = BTreeMap::new();
    let mut sections: Vec<SectionPlan> = Vec::new();
    let mut key = String::new();
    let mut scale = String::new();
    let mut tuning: Option<String> = None;
    let mut meter: Option<(u32, u32)> = None;
    let mut cycle = standard_cycle(ppq);
    let mut root_seed = 0_u64;
    let mut swing: Option<f64> = None;
    let mut root = String::new();
    let mut title = String::new();
    let mut composer = String::new();
    let mut album = String::new();
    // Pattern<MidiEvent> environment: every `let` that evaluates to a pattern is
    // stored here together with its declared span (ticks). Voice
    // bodies look up these bindings, allowing the user to compose a
    // fugue (or any other multi-voice form) from named subjects and
    // countersubjects via `>>`, `||`, and `|>`.
    let mut bindings: BTreeMap<String, (Pattern<MidiEvent>, Ticks)> = BTreeMap::new();
    // Exact finite-distribution bindings live beside, rather than inside, the
    // pattern map because `Mass<i64>` is a value-level abstraction. `draw`
    // bridges the two at a deterministic SeedPath site.
    let mut distributions: BTreeMap<String, Mass<i64>> = BTreeMap::new();
    // Named Markov chains are value-level stochastic programs. They are
    // estimated or decoded when their declaration is encountered and consumed
    // by later `unfold`/`stream` voice expressions.
    let mut markov_chains: BTreeMap<String, MarkovChain<u8>> = BTreeMap::new();
    // Residue-class expressions remain value-level until a rhythm, field, or
    // distribution condition interprets them.
    let mut sieves: BTreeMap<String, Sieve> = BTreeMap::new();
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
    let mut cues: BTreeMap<String, Pattern<MidiEvent>> = BTreeMap::new();
    // `cue 'name' = trigger` declarations. Same pre-evaluation as
    // `on cue` handlers, but the resulting pattern is the *trigger*
    // (a clock-driven pulse stream) rather than the *response*.
    let mut cue_triggers: BTreeMap<String, Pattern<MidiEvent>> = BTreeMap::new();
    let mut automations: BTreeMap<String, AutomationPlan> = BTreeMap::new();
    let mut modulations: BTreeMap<String, ModulationPlan> = BTreeMap::new();
    let lens_trace = RefCell::new(Vec::new());
    // `bus name @ ch=N : ...` declarations set the zero-based MIDI
    // channel voices on that bus play on. Building this map up front
    // (from every `Stmt::BusDecl`'s `ch` attribute) lets the export
    // scheduler and the live runtime derive the same channel from the
    // one source, so `bus pads @ ch=3` plays on channel 2 either way.
    let bus_channels = bus_channel_map(&prog.statements);

    for stmt in &prog.statements {
        match stmt {
            Stmt::Directive {
                name, value, span, ..
            } => match name.as_str() {
                "@bpm" => {
                    bpm = expect_positive_f64(value).ok_or_else(|| ScheduleError::BadBpm {
                        got: render_expr(value),
                    })?;
                }
                "@ppq" => {
                    let next_ppq =
                        expect_positive_u32(value).ok_or_else(|| ScheduleError::BadPpq {
                            got: render_expr(value),
                        })?;
                    cycle = rescale_cycle(&cycle, ppq, next_ppq).map_err(|_| {
                        ScheduleError::BadPpq {
                            got: render_expr(value),
                        }
                    })?;
                    ppq = next_ppq;
                }
                "@bars" => {
                    bars_per_voice =
                        expect_positive_u32(value).ok_or_else(|| ScheduleError::BadPpq {
                            got: render_expr(value),
                        })?;
                }
                "@seed" => {
                    root_seed = expect_u64(value).ok_or_else(|| ScheduleError::BadSeed {
                        got: render_expr(value),
                    })?;
                }
                "@key" => key = expect_string(value).unwrap_or_default(),
                "@scale" => scale = expect_string(value).unwrap_or_default(),
                "@tuning" => {
                    let tuning_name = expect_string(value).unwrap_or_else(|| render_expr(value));
                    if neume_synth::TuningTable::named(&tuning_name).is_none() {
                        return Err(ScheduleError::UnknownTuning {
                            name: tuning_name,
                            span: Some(*span),
                        });
                    }
                    tuning = Some(tuning_name);
                }
                "@root" => root = expect_string(value).unwrap_or_default(),
                "@meter" => {
                    let (groups, d) =
                        expect_meter(value).ok_or_else(|| ScheduleError::BadMeter {
                            got: render_expr(value),
                        })?;
                    let n = groups
                        .iter()
                        .try_fold(0_u32, |sum, group| sum.checked_add(*group))
                        .ok_or_else(|| ScheduleError::BadMeter {
                            got: render_expr(value),
                        })?;
                    cycle = meter_cycle(groups, d, ppq).map_err(|_| ScheduleError::BadMeter {
                        got: render_expr(value),
                    })?;
                    meter = Some((n, d));
                }
                "@cycle" => {
                    let name = expect_string(value).unwrap_or_else(|| render_expr(value));
                    let (resolved, beat_unit) = neume_recipe::cycle_form_from_rhythm_recipe_at_ppq(
                        &name, ppq,
                    )
                    .map_err(|_| ScheduleError::UnknownRecipe {
                        axis: "rhythm".to_owned(),
                        recipe: name,
                        span: Some(*span),
                    })?;
                    cycle = resolved;
                    meter = Some((cycle.pulse_count(), beat_unit));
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
            Stmt::HarmonyDecl {
                name, body, span, ..
            } => {
                let timeline = match body {
                    crate::ast::HarmonyBody::Explicit { chords } => {
                        let parsed = chords
                            .iter()
                            .map(|symbol| {
                                parse_chord_symbol(symbol).map_err(|error| {
                                    ScheduleError::InvalidHarmony {
                                        name: name.clone(),
                                        detail: error.to_string(),
                                        span: Some(*span),
                                    }
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        HarmonicTimeline::from_chords(name.clone(), parsed, cycle.cycle_ticks())
                            .map_err(|error| ScheduleError::InvalidHarmony {
                                name: name.clone(),
                                detail: error.to_string(),
                                span: Some(*span),
                            })?
                    }
                    crate::ast::HarmonyBody::Progression {
                        recipe,
                        start,
                        seed,
                    } => {
                        let grammar = neume_genres::harmony_recipe(recipe).ok_or_else(|| {
                            ScheduleError::UnknownRecipe {
                                axis: "harmony".to_owned(),
                                recipe: recipe.clone(),
                                span: Some(*span),
                            }
                        })?;
                        let chord = parse_chord_symbol(start).map_err(|error| {
                            ScheduleError::InvalidHarmony {
                                name: name.clone(),
                                detail: error.to_string(),
                                span: Some(*span),
                            }
                        })?;
                        grammar
                            .walk_with_span(
                                chord,
                                bars_per_voice.max(1),
                                *seed,
                                cycle.cycle_ticks(),
                            )
                            .renamed(name.clone())
                    }
                };
                harmonies.insert(name.clone(), timeline);
            }
            Stmt::LetDecl {
                name, value, span, ..
            } => {
                if is_sieve_expr(value, &sieves) {
                    let sieve =
                        eval_sieve_expr(value, &sieves).map_err(|detail| ScheduleError::Sieve {
                            op: name.clone(),
                            detail,
                            span: Some(*span),
                        })?;
                    sieves.insert(name.clone(), sieve);
                    continue;
                }
                if is_markov_expr(value) {
                    let chain = eval_markov_expr(value, &bindings, &voices).map_err(|detail| {
                        ScheduleError::Markov {
                            name: name.clone(),
                            detail,
                            span: Some(*span),
                        }
                    })?;
                    markov_chains.insert(name.clone(), chain);
                    continue;
                }
                if is_distribution_expr(value, &distributions) {
                    let mass = eval_distribution_expr(value, &distributions, &sieves, &harmonies)
                        .map_err(|error| ScheduleError::Distribution {
                        op: name.clone(),
                        detail: error.to_string(),
                        span: Some(*span),
                    })?;
                    distributions.insert(name.clone(), mass);
                    continue;
                }
                let seed_occurrence = Cell::new(0);
                let seed_sites = stochastic_site_spans(value);
                let env = PatternEnv {
                    bindings: &bindings,
                    registry,
                    lens_trace: &lens_trace,
                    distributions: &distributions,
                    markov_chains: &markov_chains,
                    sieves: &sieves,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    harmonic_fields: &harmonies,
                    bars: bars_per_voice.max(1),
                    ppq,
                    cycle: cycle.clone(),
                    channel: 0,
                    voice_name: name.clone(),
                    seed_path: voice_seed_path(root_seed, name),
                    seed_sites: &seed_sites,
                    seed_occurrence: &seed_occurrence,
                };
                let (pattern, span) = eval_pattern_expr(value, &env)?;
                bindings.insert(name.clone(), (pattern, span));
            }
            Stmt::LensDecl {
                name,
                body: crate::ast::LensBody::Short { expr },
                ..
            } => {
                lens_env.insert(name.clone(), expr.clone());
            }
            Stmt::LensDecl {
                name,
                body: crate::ast::LensBody::Long { rules, .. },
                ..
            } => {
                long_lenses.insert(
                    name.clone(),
                    rules
                        .iter()
                        .map(|r| (r.lhs.clone(), r.rhs.clone()))
                        .collect(),
                );
            }
            Stmt::CueDecl { name, trigger, .. } => {
                let seed_occurrence = Cell::new(0);
                let seed_sites = stochastic_site_spans(trigger);
                let voice_name = format!("cue-trigger:{name}");
                let env = PatternEnv {
                    bindings: &bindings,
                    registry,
                    lens_trace: &lens_trace,
                    distributions: &distributions,
                    markov_chains: &markov_chains,
                    sieves: &sieves,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    harmonic_fields: &harmonies,
                    bars: bars_per_voice.max(1),
                    ppq,
                    cycle: cycle.clone(),
                    channel: 0,
                    seed_path: voice_seed_path(root_seed, &voice_name),
                    voice_name,
                    seed_sites: &seed_sites,
                    seed_occurrence: &seed_occurrence,
                };
                // The trigger expression must evaluate to a pattern;
                // forms that don't (numbers, identifiers without
                // patterns, etc.) surface as UnschedulableVoiceBody.
                let (pattern, _span) = eval_pattern_expr(trigger, &env)?;
                cue_triggers.insert(name.clone(), pattern);
            }
            Stmt::OnCueDecl { name, body, .. } => {
                let seed_occurrence = Cell::new(0);
                let seed_sites = stochastic_site_spans(body);
                let voice_name = format!("cue:{name}");
                let env = PatternEnv {
                    bindings: &bindings,
                    registry,
                    lens_trace: &lens_trace,
                    distributions: &distributions,
                    markov_chains: &markov_chains,
                    sieves: &sieves,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    harmonic_fields: &harmonies,
                    bars: bars_per_voice.max(1),
                    ppq,
                    cycle: cycle.clone(),
                    channel: 0,
                    seed_path: voice_seed_path(root_seed, &voice_name),
                    voice_name,
                    seed_sites: &seed_sites,
                    seed_occurrence: &seed_occurrence,
                };
                let (pattern, _span) = eval_pattern_expr(body, &env)?;
                cues.entry(name.clone())
                    .and_modify(|existing| *existing = existing.merge(&pattern))
                    .or_insert(pattern);
            }
            Stmt::VoiceDecl {
                name, bus, body, ..
            } => {
                let channel = bus_channels
                    .get(bus)
                    .copied()
                    .unwrap_or_else(|| channel_for_bus(bus));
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
                    let bar_t = Ticks::from(bars_per_voice.max(1)) * cycle.cycle_ticks();
                    let plan =
                        build_automation_plan(curve, from, to, span, unit, &bindings, ppq, bar_t)?;
                    automations.insert(name.clone(), plan);
                    voices.insert(name.clone(), Pattern::empty(""));
                    continue;
                }
                let seed_occurrence = Cell::new(0);
                let seed_sites = stochastic_site_spans(body);
                let env = PatternEnv {
                    bindings: &bindings,
                    registry,
                    lens_trace: &lens_trace,
                    distributions: &distributions,
                    markov_chains: &markov_chains,
                    sieves: &sieves,
                    lens_env: &lens_env,
                    long_lenses: &long_lenses,
                    harmonic_fields: &harmonies,
                    bars: bars_per_voice.max(1),
                    ppq,
                    cycle: cycle.clone(),
                    channel,
                    voice_name: name.clone(),
                    seed_path: voice_seed_path(root_seed, name),
                    seed_sites: &seed_sites,
                    seed_occurrence: &seed_occurrence,
                };
                let (pattern, _span) = eval_pattern_expr(body, &env)?;
                // Re-stamp the pattern's events with the bus channel so
                // downstream routing matches the bus declaration even
                // when the inner expression was built up under a
                // different channel (e.g. a let binding).
                let pattern = pattern.with_channel(channel);
                voices.insert(name.clone(), pattern);
            }
            Stmt::ModDecl { name, source, .. } => {
                if let Some(plan) = build_modulation_plan(source) {
                    modulations.insert(name.clone(), plan);
                }
            }
            Stmt::TheoryDecl { axis, value, span } if axis == "rhythm" => {
                let name = expect_string(value).unwrap_or_else(|| render_expr(value));
                let (resolved, beat_unit) = neume_recipe::cycle_form_from_rhythm_recipe_at_ppq(
                    &name, ppq,
                )
                .map_err(|_| ScheduleError::UnknownRecipe {
                    axis: axis.clone(),
                    recipe: name,
                    span: Some(*span),
                })?;
                cycle = resolved;
                meter = Some((cycle.pulse_count(), beat_unit));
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
                        Expr::Identifier { name, .. } | Expr::Symbol { name } => name.clone(),
                        Expr::QualifiedIdent { parts, .. } => parts.join("."),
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

    // `@swing r` applies as an implicit groove lens uniformly to every
    // voice: odd sixteenth-grid positions shift later by
    // `round(r * ppq/4)` ticks, where `r` is the fraction of a
    // sixteenth by which those positions move. The meter-derived bar
    // length resets the grid index at each bar so the groove tracks the
    // active meter.
    if let Some(ratio) = swing {
        let grid: Ticks = Ticks::from(ppq / 4);
        let swing_ticks = (ratio * grid as f64).round() as Ticks;
        let bar_ticks = cycle.cycle_ticks();
        for pattern in voices.values_mut() {
            *pattern = neume_lens::swing::swing(pattern, swing_ticks, grid, bar_ticks);
        }
    }

    let tempo = materialize_tempo(prog, bpm, cycle.cycle_ticks());

    let schedule = Schedule {
        bpm,
        ppq,
        voices,
        harmonies,
        sections,
        key,
        scale,
        tuning,
        meter,
        cycle,
        swing,
        tempo,
        root,
        cues,
        cue_triggers,
        automations,
        modulations,
        title,
        composer,
        album,
    };
    Ok(TracedSchedule {
        schedule,
        trace: RenderTrace {
            lens_applications: lens_trace.into_inner(),
            genre_pushouts,
        },
    })
}

/// Materialise every `@tempo` / `tempo at bar ...` statement into a
/// chronological [`TempoPoint`] timeline. Seeds `(0, bpm, None)` so a
/// program that only ramps still has a defined starting BPM, then for
/// each [`Stmt::TempoEvent`] pushes a `Set` point or a ramp start plus
/// a post-ramp tail point. Bar positions convert to ticks through the
/// meter-aware [`meter_bar_ticks`] so a non-4/4 program places its
/// tempo seams on the real bar grid.
fn materialize_tempo(prog: &Program, bpm: f64, bar_ticks: Ticks) -> Vec<TempoPoint> {
    let mut points: Vec<TempoPoint> = vec![TempoPoint {
        at_tick: 0,
        bpm,
        ramp: None,
    }];
    for stmt in &prog.statements {
        if let Stmt::TempoEvent { at_bar, kind, .. } = stmt {
            let tick = (*at_bar * bar_ticks as f64).round() as Ticks;
            match kind {
                TempoKind::Set { bpm } => {
                    push_or_replace_tempo(&mut points, tick, *bpm, None);
                }
                TempoKind::Ramp {
                    from_bpm,
                    target_bpm,
                    over_bars,
                    curve,
                } => {
                    let target_tick = tick + (*over_bars * bar_ticks as f64).round() as Ticks;
                    let ramp = TempoRamp {
                        target_tick,
                        target_bpm: *target_bpm,
                        curve: TempoCurve::as_token(*curve).to_owned(),
                    };
                    // Inherit the start BPM from the most recent point
                    // (or its ramp target when the prior point was
                    // mid-ramp) unless the source pinned it explicitly.
                    let start_bpm = from_bpm.unwrap_or_else(|| {
                        points
                            .last()
                            .map_or(bpm, |p| p.ramp.as_ref().map_or(p.bpm, |r| r.target_bpm))
                    });
                    push_or_replace_tempo(&mut points, tick, start_bpm, Some(ramp));
                    // Emit a tail point at `target_tick` so the timeline
                    // carries the post-ramp steady state as an explicit
                    // anchor.
                    push_or_replace_tempo(&mut points, target_tick, *target_bpm, None);
                }
            }
        }
    }
    points
}

/// Push a [`TempoPoint`] or, when one already anchors `tick`, update its
/// BPM (and ramp, when a new one is supplied). Mirrors the live
/// tempo-map builder so both timelines agree point-for-point.
fn push_or_replace_tempo(
    points: &mut Vec<TempoPoint>,
    tick: Ticks,
    bpm: f64,
    ramp: Option<TempoRamp>,
) {
    if let Some(idx) = points.iter().position(|p| p.at_tick == tick) {
        points[idx].bpm = bpm;
        if ramp.is_some() {
            points[idx].ramp = ramp;
        }
        return;
    }
    points.push(TempoPoint {
        at_tick: tick,
        bpm,
        ramp,
    });
}

/// Rewrite a pattern's pitches using a long-form lens's rules.
///
/// A rule with both sides as integer pitches (e.g. `60 |-> 67`) maps
/// every event whose pitch matches the lhs to a new event with the
/// rhs pitch. Rules whose lhs is an identifier (a "scale degree"
/// name) without a runtime mapping table are no-ops at the value
/// level - they were already validated structurally by the
/// `lens_laws` checker.
fn apply_long_lens_rules(
    pattern: &Pattern<MidiEvent>,
    rules: &[(Expr, Expr)],
) -> Pattern<MidiEvent> {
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
        if let Some(new_p) = map.get(&ev.pitch()) {
            ev.with_pitch(*new_p)
        } else {
            ev
        }
    })
}

#[allow(clippy::too_many_arguments, clippy::unnecessary_wraps)]
fn build_automation_plan(
    curve: &str,
    from: &Expr,
    to: &Expr,
    span: &Expr,
    unit: &str,
    bindings: &BTreeMap<String, (Pattern<MidiEvent>, Ticks)>,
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
                Expr::Identifier { name, .. } | Expr::Symbol { name } => {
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
        Expr::Identifier { name, .. } | Expr::Symbol { name } => Some(name.clone()),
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

fn expect_u64(e: &Expr) -> Option<u64> {
    let Expr::Number {
        value, is_float, ..
    } = e
    else {
        return None;
    };
    let valid = !*is_float
        && value.is_finite()
        && *value >= 0.0
        && value.fract() == 0.0
        && *value < u64::MAX as f64;
    valid.then_some(*value as u64)
}

fn voice_seed_path(root: u64, voice_name: &str) -> SeedPath {
    SeedPath::root(root).child(SeedLabel::Name(voice_name.to_owned()))
}

fn stochastic_site_spans(expr: &Expr) -> Vec<u32> {
    fn visit(expr: &Expr, spans: &mut Vec<u32>) {
        match expr {
            Expr::Call { span, .. } | Expr::WeightedChoice { span, .. } if !span.is_empty() => {
                spans.push(span.start);
            }
            _ => {}
        }
        for child in crate::lens_laws::expr_children(expr) {
            visit(child, spans);
        }
    }

    let mut spans = Vec::new();
    visit(expr, &mut spans);
    spans
}

fn expect_meter(e: &Expr) -> Option<(Vec<u32>, u32)> {
    match e {
        Expr::Fraction {
            numerator,
            denominator,
        } => {
            if *numerator <= 0 || *denominator <= 0 {
                return None;
            }
            Some((
                vec![u32::try_from(*numerator).ok()?],
                u32::try_from(*denominator).ok()?,
            ))
        }
        Expr::BinOp { op, left, right } if op == "/" => {
            let denominator = expect_positive_u32(right)?;
            let mut groups = Vec::new();
            collect_additive_meter_groups(left, &mut groups)?;
            (!groups.is_empty()).then_some((groups, denominator))
        }
        _ => None,
    }
}

fn collect_additive_meter_groups(expr: &Expr, groups: &mut Vec<u32>) -> Option<()> {
    match expr {
        Expr::BinOp { op, left, right } if op == "+" => {
            collect_additive_meter_groups(left, groups)?;
            collect_additive_meter_groups(right, groups)
        }
        other => {
            groups.push(expect_positive_u32(other)?);
            Some(())
        }
    }
}

/// Top-level numeric evaluation for directive / section arguments.
/// Handles literal numbers, signed unary, and the four arithmetic
/// binops. Returns `None` for anything richer than constant folding.
fn eval_numeric_top(
    e: &Expr,
    bindings: &BTreeMap<String, (Pattern<MidiEvent>, Ticks)>,
) -> Option<f64> {
    let _ = bindings; // Numeric bindings are not consulted here.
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

/// Drum-name fallback for a bus that declares no explicit `ch`
/// attribute. Channel-9 (zero-indexed) is the General MIDI percussion
/// channel, so buses named `drums`, `perc`, or `percussion` route
/// there; every other undeclared bus defaults to channel 0. Buses
/// carrying `@ ch=N` bypass this fallback via [`bus_channel_map`].
fn channel_for_bus(bus: &str) -> u8 {
    match bus {
        "drums" | "perc" | "percussion" => 9,
        _ => 0,
    }
}

/// Build the bus-name to zero-based-channel map from a program's
/// `bus name @ ch=N : ...` declarations. Each `ch` attribute in
/// `1..=16` maps to `N - 1`, mirroring the live runtime's routing
/// (`neume_live::from_program`), so a bus's export channel and its
/// live channel derive from the same declaration. Buses without a
/// `ch` attribute are absent from the map and fall back to
/// [`channel_for_bus`].
fn bus_channel_map(statements: &[Stmt]) -> BTreeMap<String, u8> {
    let mut map = BTreeMap::new();
    for stmt in statements {
        let Stmt::BusDecl { name, attrs, .. } = stmt else {
            continue;
        };
        for entry in attrs {
            if entry.key == "ch" {
                if let crate::ast::AttrValue::Integer(n) = &entry.value {
                    if (1..=16).contains(n) {
                        map.insert(name.clone(), (n - 1) as u8);
                    }
                }
            }
        }
    }
    map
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
        Expr::Seed { .. } => "seed",
        Expr::RecordExpr { .. } => "record",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use neume_core::HarmonicContext;
    use neume_lens::registry::{Lens, LensArg, LensCtx, LensError, LensRegistry};
    use std::sync::Arc;

    struct ExtensionIdentity;

    impl Lens for ExtensionIdentity {
        fn name(&self) -> &str {
            "extension_identity"
        }

        fn apply(
            &self,
            pattern: &Pattern<MidiEvent>,
            _args: &[LensArg],
            ctx: &LensCtx,
        ) -> Result<(Pattern<MidiEvent>, Ticks), LensError> {
            Ok((pattern.clone(), ctx.span))
        }
    }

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
    fn caller_registry_lenses_flow_through_the_scheduler() {
        let prog = parse("voice lead on synth = \"60 62\" |> extension_identity\n").expect("parse");
        assert!(matches!(
            schedule(&prog),
            Err(ScheduleError::UnknownLens { .. })
        ));

        let mut registry = neume_lens::default_registry();
        registry.insert(Arc::new(ExtensionIdentity));
        let sched = schedule_with_registry(&prog, &registry).expect("extension lens schedules");
        assert_eq!(sched.voices["lead"].events().len(), 2);

        let mut empty = LensRegistry::new();
        empty.insert(Arc::new(ExtensionIdentity));
        let sched = schedule_with_registry(&prog, &empty).expect("custom-only registry schedules");
        assert_eq!(sched.voices["lead"].events().len(), 2);
    }

    #[test]
    fn traced_schedule_records_canonical_lens_order_and_seed() {
        let prog = parse(concat!(
            "voice lead on synth = \"60 62\"",
            " |> transpose(12)",
            " |> humanize(10, 5, seed=7)\n",
        ))
        .expect("parse");
        let traced = schedule_traced(&prog).expect("schedule");
        assert_eq!(
            traced
                .trace
                .lens_applications
                .iter()
                .map(|application| application.lens.as_str())
                .collect::<Vec<_>>(),
            ["transpose", "humanize"]
        );
        assert_eq!(traced.trace.lens_applications[0].args, ["12"]);
        assert_eq!(
            traced.trace.lens_applications[1].args,
            ["10", "5", "seed=7"]
        );
        assert_eq!(traced.trace.lens_applications[1].seed, Some(7));
    }

    #[test]
    fn ppq_directive_overrides_default() {
        let prog = parse("@ppq 960\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.ppq, 960);
    }

    #[test]
    fn tempo_timeline_seeds_and_materialises_ramp_points() {
        // A single `@tempo ... from X to Y over N bars` lifts to a ramp
        // anchored at bar 0. At 480 PPQ / 4-4 a bar is 1920 ticks, so a
        // 4-bar ramp targets tick 7680.
        let prog = parse(
            "@bpm 88\n@tempo curve 'ease-in-out' from 88 to 96 over 4 bars\nvoice k on drums = \"bd\"\n",
        )
        .unwrap();
        let sched = schedule(&prog).unwrap();
        // Seed at tick 0 carrying the ramp, plus a tail anchor at the
        // ramp target.
        assert_eq!(sched.tempo.len(), 2, "seed + tail: {:?}", sched.tempo);
        let seed = &sched.tempo[0];
        assert_eq!(seed.at_tick, 0);
        assert!((seed.bpm - 88.0).abs() < f64::EPSILON);
        let ramp = seed.ramp.as_ref().expect("seed carries the ramp");
        assert_eq!(ramp.target_tick, 7680);
        assert!((ramp.target_bpm - 96.0).abs() < f64::EPSILON);
        assert_eq!(ramp.curve, "ease-in-out");
        let tail = &sched.tempo[1];
        assert_eq!(tail.at_tick, 7680);
        assert!((tail.bpm - 96.0).abs() < f64::EPSILON);
        assert!(tail.ramp.is_none());
    }

    #[test]
    fn tempo_set_points_land_on_meter_aware_bar_ticks() {
        // Under 6/8 a bar is EIGHTH * 6 = 1440 ticks at 480 PPQ, so a
        // `tempo at bar 2 = 90` set point lands at tick 2880, not the
        // 4/4 value of 3840.
        let prog = parse("@meter 6/8\ntempo at bar 2 = 90\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.tempo.len(), 2, "seed + set: {:?}", sched.tempo);
        assert_eq!(sched.tempo[0].at_tick, 0);
        assert_eq!(sched.tempo[1].at_tick, 2880);
        assert!((sched.tempo[1].bpm - 90.0).abs() < f64::EPSILON);
    }

    #[test]
    fn program_without_tempo_events_carries_only_the_seed() {
        let prog = parse("@bpm 100\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.tempo.len(), 1);
        assert_eq!(sched.tempo[0].at_tick, 0);
        assert!((sched.tempo[0].bpm - 100.0).abs() < f64::EPSILON);
        assert!(sched.tempo[0].ramp.is_none());
    }

    #[test]
    fn meter_bar_ticks_honours_numerator_and_denominator() {
        use neume_core::ticks::{BAR, EIGHTH};
        // Default 4/4 stays at one 4/4 bar.
        assert_eq!(meter_bar_ticks(schedule_meter(None), DEFAULT_PPQ), BAR);
        // 6/8 is six eighth-notes, not four quarters.
        assert_eq!(
            meter_bar_ticks(schedule_meter(Some((6, 8))), DEFAULT_PPQ),
            EIGHTH * 6
        );
        // 3/4 is three quarters.
        assert_eq!(
            meter_bar_ticks(schedule_meter(Some((3, 4))), DEFAULT_PPQ),
            neume_core::ticks::QUARTER * 3
        );
        // A `@ppq` override scales the bar length linearly.
        assert_eq!(
            meter_bar_ticks(schedule_meter(Some((6, 8))), 960),
            2 * EIGHTH * 6
        );
    }

    #[test]
    fn six_eight_note_layout_and_bar_span_agree() {
        use neume_core::ticks::EIGHTH;
        // A single mini token fills the whole bar. Under 6/8 that bar
        // is six eighths, and the note-layout span (the event's
        // duration) must equal the EOT-padding span (meter_bar_ticks),
        // so both derivations agree on one source of truth.
        let prog = parse("@meter 6/8\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.meter, Some((6, 8)));
        let k = sched.voices.get("k").expect("voice k scheduled");
        let ev = k.events().first().expect("one event");
        let bar = meter_bar_ticks(schedule_meter(sched.meter), sched.ppq);
        assert_eq!(bar, EIGHTH * 6);
        assert_eq!(ev.duration_ticks(), bar);
    }

    #[test]
    fn additive_meter_builds_grouped_seven_eight_cycle() {
        use neume_core::ticks::EIGHTH;

        let prog = parse("@meter 2+2+3/8\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.meter, Some((7, 8)));
        assert_eq!(sched.cycle.groups(), &[2, 2, 3]);
        assert_eq!(sched.cycle.cycle_ticks(), 7 * EIGHTH);
        let event = sched.voices["k"].events().first().unwrap();
        assert_eq!(event.duration_ticks(), 7 * EIGHTH);
    }

    #[test]
    fn cycle_directive_realises_adi_recipe() {
        use neume_core::ticks::QUARTER;

        let prog = parse("@cycle carnatic_adi\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.cycle.groups(), &[4, 2, 2]);
        assert_eq!(sched.cycle.cycle_ticks(), 8 * QUARTER);
        assert_eq!(
            sched.voices["k"].events().first().unwrap().duration_ticks(),
            8 * QUARTER
        );
    }

    #[test]
    fn kopanitsa_cycle_uses_eighth_note_pulses() {
        let prog = parse("@cycle kopanitsa\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.meter, Some((11, 8)));
        assert_eq!(sched.cycle.groups(), &[2, 2, 3, 2, 2]);
        assert_eq!(sched.cycle.cycle_ticks(), 2_640);
    }

    #[test]
    fn rhythm_theory_realises_teental_khali_cycle() {
        let prog =
            parse("theory rhythm : hindustani_teental\nvoice k on drums = \"bd\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        assert_eq!(sched.cycle.groups(), &[4, 4, 4, 4]);
        assert_eq!(sched.cycle.group_labels()[2], StrokeClass::Khali);
    }

    #[test]
    fn strip_lens_uses_grouped_cycle_length() {
        use neume_core::ticks::EIGHTH;

        let prog =
            parse("@meter 2+2+3/8\n@bars 3\nvoice v on default = \"60 61 62\" |> strip(1, 2)\n")
                .unwrap();
        let sched = schedule(&prog).unwrap();
        let bar = 7 * EIGHTH;
        let starts: Vec<Ticks> = sched.voices["v"]
            .events()
            .iter()
            .map(MidiEvent::start_tick)
            .collect();
        assert_eq!(starts, vec![0, 2 * bar]);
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
            ScheduleError::UnknownLens { name, .. } => assert_eq!(name, "nonexistent_lens"),
            other => panic!("expected UnknownLens, got {other:?}"),
        }
    }

    #[test]
    fn voice_body_pipe_transpose_applies() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> transpose(7)\n").unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
        assert_eq!(pitches, vec![67, 69, 71, 72]);
    }

    #[test]
    fn explicit_harmony_field_quantizes_each_event_at_its_onset() {
        let program = parse(concat!(
            "@bars 4\n",
            "harmony 'changes' = Cmaj7 Dbmaj7 Dm7 G7\n",
            "voice v on keys = \"61 61 61 61\" |> chord(:changes)\n",
        ))
        .unwrap();
        let rendered = schedule(&program).unwrap();
        assert_eq!(rendered.harmonies["changes"].name(), "changes");
        assert_eq!(
            rendered.voices["v"]
                .events()
                .iter()
                .map(MidiEvent::pitch)
                .collect::<Vec<_>>(),
            vec![60, 61, 60, 62]
        );
    }

    #[test]
    fn progression_harmony_materializes_seeded_recipe_timeline() {
        let source = concat!(
            "@bars 4\n",
            "harmony 'changes' : progression ii_v_i start Dm7 seed 42\n",
            "voice v on keys = \"61 61 61 61\" |> chord(:changes)\n",
        );
        let first = schedule(&parse(source).unwrap()).unwrap();
        let second = schedule(&parse(source).unwrap()).unwrap();
        assert_eq!(first.harmonies, second.harmonies);
        let roots = first.harmonies["changes"]
            .spans()
            .iter()
            .map(|(_, chord)| chord.root.value() as u8)
            .collect::<Vec<_>>();
        assert_eq!(roots.len(), 4);
        assert_eq!(roots[0], 2);
        for event in first.voices["v"].events() {
            assert!(
                first.harmonies["changes"].is_chord_tone(event.pitch(), event.start_tick()),
                "pitch {} is outside the active chord at tick {}",
                event.pitch(),
                event.start_tick()
            );
        }
    }

    #[test]
    fn unknown_harmony_recipe_is_source_located() {
        let program =
            parse("harmony 'changes' : progression missing start Cmaj7 seed 1\n").unwrap();
        assert!(matches!(
            schedule(&program),
            Err(ScheduleError::UnknownRecipe {
                axis,
                recipe,
                span: Some(_),
            }) if axis == "harmony" && recipe == "missing"
        ));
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
        assert_eq!(events[0].start_tick(), 0);
        assert_eq!(events[4].start_tick(), 1920);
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
        assert_eq!(pat.events()[0].start_tick(), 3840);
    }

    #[test]
    fn directives_populate_schedule_fields() {
        let prog = parse(concat!(
            "@bpm 92\n",
            "@ppq 480\n",
            "@bars 4\n",
            "@key 'C minor'\n",
            "@scale 'dorian'\n",
            "@tuning '24edo'\n",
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
        assert_eq!(s.tuning.as_deref(), Some("24edo"));
        assert_eq!(s.meter, Some((7, 8)));
        assert!(s.swing.is_some_and(|x| (x - 0.18).abs() < 1e-9));
        assert_eq!(s.root, "A2");
    }

    #[test]
    fn unknown_tuning_is_a_schedule_error() {
        let prog = parse("@tuning 'not-a-tuning'\n").unwrap();
        assert!(matches!(
            schedule(&prog),
            Err(ScheduleError::UnknownTuning { name, .. }) if name == "not-a-tuning"
        ));
    }

    #[test]
    fn at_swing_applies_swing_lens() {
        // Sixteen sixteenth-notes across one bar. `@swing 0.12` shifts
        // the odd sixteenth-grid positions later by
        // `round(0.12 * ppq/4)` ticks and leaves the even positions in
        // place, in every voice.
        let prog = parse(concat!(
            "@bars 1\n",
            "@swing 0.12\n",
            "voice v on drums = \"60 60 60 60 60 60 60 60 60 60 60 60 60 60 60 60\"\n",
        ))
        .unwrap();
        let s = schedule(&prog).unwrap();
        let grid = i64::from(s.ppq / 4);
        let swing_ticks = (0.12 * grid as f64).round() as i64;
        assert!(swing_ticks > 0, "swing shift must be observable");
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 16);
        for (i, e) in pat.events().iter().enumerate() {
            let base = i as i64 * grid;
            let expected = base + if i % 2 == 1 { swing_ticks } else { 0 };
            assert_eq!(e.start_tick(), expected, "event {i}");
        }
        // A concrete odd position moved; the adjacent even one did not.
        assert_eq!(pat.events()[1].start_tick(), grid + swing_ticks);
        assert_eq!(pat.events()[2].start_tick(), grid * 2);
    }

    #[test]
    fn no_swing_directive_leaves_grid_unshifted() {
        let prog = parse(concat!(
            "@bars 1\n",
            "voice v on drums = \"60 60 60 60 60 60 60 60 60 60 60 60 60 60 60 60\"\n",
        ))
        .unwrap();
        let s = schedule(&prog).unwrap();
        let grid = i64::from(s.ppq / 4);
        let pat = s.voices.get("v").unwrap();
        for (i, e) in pat.events().iter().enumerate() {
            assert_eq!(e.start_tick(), i as i64 * grid, "event {i}");
        }
    }

    #[test]
    fn arithmetic_in_lens_args_constant_folds() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> transpose(5 + 2)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
        assert_eq!(pitches, vec![67, 69, 71, 72]);
    }

    #[test]
    fn weighted_choice_picks_a_pattern_deterministically() {
        // The choice is seeded from the voice name so re-running the
        // same source program produces the same pattern. We can't
        // assert which arm is picked without committing to a seed
        // implementation, but we can assert the result is non-empty
        // and matches one of the alternatives.
        let prog =
            parse("voice v on drums = weighted_choice [(1, \"60 62\"), (1, \"64 65\")]\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
        assert!(pitches == vec![60, 62] || pitches == vec![64, 65]);
    }

    #[test]
    fn random_picks_one_alternative_deterministically() {
        let prog = parse("voice v on drums = random([\"60 62\", \"64 65\", \"67 69\"])\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
        assert!(
            pitches == vec![60, 62] || pitches == vec![64, 65] || pitches == vec![67, 69],
            "got {pitches:?}"
        );
        // Re-parse and re-schedule: same program → same pattern.
        let s2 = schedule(
            &parse("voice v on drums = random([\"60 62\", \"64 65\", \"67 69\"])\n").unwrap(),
        )
        .unwrap();
        let p2: Vec<u8> = s2
            .voices
            .get("v")
            .unwrap()
            .events()
            .iter()
            .map(|e| e.pitch())
            .collect();
        assert_eq!(pitches, p2);
    }

    #[test]
    fn probability_zero_yields_empty_pattern() {
        let prog = parse("voice v on drums = probability(0.0, \"60 62 64 65\")\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert!(pat.events().is_empty(), "p=0 should drop the pattern");
    }

    #[test]
    fn probability_one_yields_full_pattern() {
        let prog = parse("voice v on drums = probability(1.0, \"60 62 64 65\")\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn distribution_binding_draws_reproducibly_through_mass() {
        let source = concat!(
            "@seed 42\n",
            "harmony 'changes' = Cmaj7\n",
            "let raw = dist { 60: 3, 61: 100, 64: 1 }\n",
            "let consonant = condition raw by :in_field\n",
            "voice v on synth = draw consonant >> draw consonant\n",
        );
        let program = parse(source).unwrap();
        let first = schedule(&program).unwrap();
        let second = schedule(&program).unwrap();
        assert_eq!(first.voices["v"], second.voices["v"]);
        assert_eq!(first.voices["v"].events().len(), 2);
        assert!(
            first.voices["v"]
                .events()
                .iter()
                .all(|event| matches!(event.pitch(), 60 | 64))
        );
    }

    #[test]
    fn estimated_markov_unfold_is_reproducible_and_prefix_stable() {
        let source = concat!(
            "@seed 23\n",
            "@bars 2\n",
            "voice bass on synth = \"60 62 64 62 60 67 64 62\"\n",
            "markov mel order 2 over :pitch from voice bass\n",
            "voice lead on synth = unfold mel from [60, 62] for 32 steps\n",
        );
        let first = schedule(&parse(source).unwrap()).unwrap();
        let second = schedule(&parse(source).unwrap()).unwrap();
        assert_eq!(first.voices["lead"], second.voices["lead"]);
        assert_eq!(first.voices["lead"].events().len(), 32);

        let longer =
            schedule(&parse(&source.replace("for 32 steps", "for 64 steps")).unwrap()).unwrap();
        let first_pitches = first.voices["lead"]
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>();
        let longer_prefix = longer.voices["lead"]
            .events()
            .iter()
            .take(32)
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>();
        assert_eq!(first_pitches, longer_prefix);
    }

    #[test]
    fn inline_markov_stream_accepts_drum_symbols() {
        let source = concat!(
            "@seed 4\n",
            "markov drums order 1 { \"k\": { \"k\": 1, \"s\": 3 }, \"s\": { \"k\": 3, \"h\": 1 } }\n",
            "voice generated on drums = stream drums from [\"k\"]\n",
        );
        let rendered = schedule(&parse(source).unwrap()).unwrap();
        let pitches = rendered.voices["generated"]
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>();
        assert_eq!(pitches.len(), 16);
        assert!(pitches.iter().all(|pitch| [36, 38, 42].contains(pitch)));
    }

    #[test]
    fn sieve_rhythm_realizes_union_on_sixteenth_grid() {
        let source = concat!(
            "let s = sieve (3@0 | 4@1)\n",
            "voice drums on kit = rhythm s on 1/16\n",
        );
        let rendered = schedule(&parse(source).unwrap()).unwrap();
        let starts = rendered.voices["drums"]
            .events()
            .iter()
            .map(MidiEvent::start_tick)
            .collect::<Vec<_>>();
        assert_eq!(starts, [0, 120, 360, 600, 720, 1080, 1440, 1560, 1800]);
    }

    #[test]
    fn sieve_conditions_exact_distributions() {
        let source = concat!(
            "let odds = sieve 2@1\n",
            "let raw = dist { 60: 1, 61: 1, 62: 1, 63: 1 }\n",
            "let selected = condition raw by odds\n",
            "voice lead on synth = draw selected\n",
        );
        let rendered = schedule(&parse(source).unwrap()).unwrap();
        assert!([61, 63].contains(&rendered.voices["lead"].events()[0].pitch()));
    }

    #[test]
    fn in_field_requires_a_unique_harmonic_context() {
        let missing = parse(concat!(
            "let raw = dist { 60: 1 }\n",
            "let consonant = condition raw by :in_field\n",
            "voice v on synth = draw consonant\n",
        ))
        .unwrap();
        assert!(matches!(
            schedule(&missing),
            Err(ScheduleError::Distribution { detail, .. })
                if detail.contains("none is active")
        ));

        let ambiguous = parse(concat!(
            "harmony 'a' = Cmaj7\n",
            "harmony 'b' = Dm7\n",
            "let raw = dist { 60: 1, 62: 1 }\n",
            "let consonant = condition raw by :in_field\n",
            "voice v on synth = draw consonant\n",
        ))
        .unwrap();
        assert!(matches!(
            schedule(&ambiguous),
            Err(ScheduleError::Distribution { detail, .. })
                if detail.contains("ambiguous")
        ));
    }

    #[test]
    fn grace_lens_runs_through_neume_lens() {
        let prog =
            parse("voice v on drums = \"60 62 64 65\" |> grace(1.0, 1, 30, 20, :above, 42)\n")
                .unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        // probability 1.0 should add a grace note before each event.
        assert!(pat.events().len() >= 8, "got {} events", pat.events().len());
    }

    #[test]
    fn phrase_lens_runs_through_neume_lens() {
        let prog =
            parse("voice v on drums = \"60 62 64 65\" |> phrase(:breathe, 1, 0.5)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn noise_lens_runs_through_neume_lens() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> noise(:velocity, 8, 7)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn push_pull_lens_runs_through_neume_lens() {
        let prog =
            parse("voice v on drums = \"60 62 64 65\" |> push_pull([(0, 10), (2, -5)])\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn velocity_arc_lens_runs_through_neume_lens() {
        let prog =
            parse("voice v on drums = \"60 62 64 65\" |> velocity_arc(0, 1, 0, 0.3)\n").unwrap();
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
        assert!(pat.events().iter().all(|ev| ev.pitch() == 60));
    }

    #[test]
    fn humanize_lens_runs_through_neume_lens() {
        let prog = parse("voice v on drums = \"60 62 64 65\" |> humanize(10, 5)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
    }

    #[test]
    fn repeated_user_lens_calls_get_distinct_stochastic_paths() {
        fn starts(pipe: &str) -> Vec<Ticks> {
            let source = format!(
                "@seed 17\nlens wobble = __in__ |> humanize(20, 0)\nvoice v on drums = \"60 61 62 63\"{pipe}\n"
            );
            schedule(&parse(&source).unwrap())
                .unwrap()
                .voices
                .remove("v")
                .unwrap()
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect()
        }

        let untouched = starts("");
        let once = starts(" |> wobble");
        let twice = starts(" |> wobble |> wobble");
        assert!(untouched.iter().zip(&once).any(|(base, one)| base != one));
        assert!(
            untouched
                .iter()
                .zip(&once)
                .zip(&twice)
                .skip(1)
                .any(|((base, one), two)| two - base != 2 * (one - base)),
            "the second user-lens invocation reused the first invocation's random stream"
        );
    }

    #[test]
    fn explicit_seed_rebases_user_lens_and_compose_subtrees() {
        fn render(root: u64, pipe: &str) -> Vec<(Ticks, u8)> {
            let source = format!(
                "@seed {root}\nlens wobble = __in__ |> humanize(20, 8)\nvoice v on synth = \"60 61 62 63\"{pipe}\n"
            );
            schedule(&parse(&source).unwrap())
                .unwrap()
                .voices
                .remove("v")
                .unwrap()
                .events()
                .iter()
                .map(|event| (event.start_tick(), event.velocity()))
                .collect()
        }

        assert_eq!(
            render(1, " |> wobble(seed=23)"),
            render(999, " |> wobble(seed=23)")
        );
        assert_eq!(
            render(
                1,
                " |> compose(humanize(20, 8), noise(:velocity, 5), seed=23)"
            ),
            render(
                999,
                " |> compose(humanize(20, 8), noise(:velocity, 5), seed=23)"
            )
        );
    }

    #[test]
    fn weighted_choice_sites_are_not_forced_to_the_same_branch() {
        let mut found_independent_draw = false;
        for seed in 0..128 {
            let source = format!(
                "@seed {seed}\nvoice v on synth = weighted_choice [(1, \"60\"), (1, \"61\")] >> weighted_choice [(1, \"60\"), (1, \"61\")]\n"
            );
            let pattern = schedule(&parse(&source).unwrap())
                .unwrap()
                .voices
                .remove("v")
                .unwrap();
            let pitches: Vec<_> = pattern.events().iter().map(MidiEvent::pitch).collect();
            assert_eq!(pitches.len(), 2);
            if pitches[0] != pitches[1] {
                found_independent_draw = true;
                break;
            }
        }
        assert!(
            found_independent_draw,
            "distinct weighted_choice occurrences stayed perfectly correlated"
        );
    }

    #[test]
    fn root_seed_reproduces_and_changes_stochastic_voice() {
        fn render(seed: u64) -> Pattern<MidiEvent> {
            let source = format!(
                "@seed {seed}\nvoice v on synth = random([\"60\", \"61\", \"62\", \"63\"])\n"
            );
            schedule(&parse(&source).unwrap())
                .unwrap()
                .voices
                .remove("v")
                .unwrap()
        }

        assert_eq!(render(7).events(), render(7).events());
        let baseline = render(7);
        assert!(
            (8..64).any(|seed| render(seed).events() != baseline.events()),
            "changing the piece root never changed the stochastic voice"
        );
    }

    #[test]
    fn explicit_draw_label_is_stable_when_an_earlier_site_is_inserted() {
        let alone = parse(
            "@seed 9\nvoice v on synth = weighted_choice :fills [(1, \"60\"), (1, \"67\")]\n",
        )
        .unwrap();
        let preceded = parse(
            "@seed 9\nvoice v on synth = random([\"48\", \"49\"]) >> weighted_choice :fills [(1, \"60\"), (1, \"67\")]\n",
        )
        .unwrap();
        let alone_pitch = schedule(&alone).unwrap().voices["v"].events()[0].pitch();
        let preceded_pitch = schedule(&preceded).unwrap().voices["v"].events()[1].pitch();
        assert_eq!(alone_pitch, preceded_pitch);
    }

    #[test]
    fn seed_block_rebases_nested_stochastic_draws() {
        let source = concat!(
            "@seed 3\n",
            "voice v on synth = seed :take2 do\n",
            "    yield random([\"60\", \"67\"])\n",
        );
        let first = schedule(&parse(source).unwrap()).unwrap();
        let second = schedule(&parse(source).unwrap()).unwrap();
        assert_eq!(first.voices["v"].events(), second.voices["v"].events());
    }

    #[test]
    fn lens_seed_kwarg_preserves_positional_seed_stream() {
        let positional =
            parse("voice v on synth = \"60 62 64 65\" |> humanize(10, 5, 7)\n").unwrap();
        let keyword =
            parse("voice v on synth = \"60 62 64 65\" |> humanize(10, 5, seed=7)\n").unwrap();
        let positional = schedule(&positional).unwrap();
        let keyword = schedule(&keyword).unwrap();
        assert_eq!(
            positional.voices["v"].events(),
            keyword.voices["v"].events()
        );
    }

    #[test]
    fn unseeded_stochastic_lens_is_path_deterministic() {
        let source = "@seed 11\nvoice v on synth = \"60 62 64 65\" |> noise(:velocity, 8)\n";
        let first = schedule(&parse(source).unwrap()).unwrap();
        let second = schedule(&parse(source).unwrap()).unwrap();
        assert_eq!(first.voices["v"].events(), second.voices["v"].events());
    }

    #[test]
    fn color_lens_substitutes_pitches_through_dsl() {
        // `color([64, 67, 71], 1.0, 7)` replaces every pitch with one
        // of [64, 67, 71]. The seed argument fixes determinism.
        let prog =
            parse("voice v on drums = \"60 62 64 65\" |> color([64, 67, 71], 1.0, 7)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 4);
        for ev in pat.events() {
            assert!(
                matches!(ev.pitch(), 64 | 67 | 71),
                "pitch {} not in substitution set",
                ev.pitch()
            );
        }
    }

    #[test]
    fn density_lens_emits_pattern_through_dsl() {
        // `density([60], 8, 1.0, 100, 0)` emits 8 quarter-bar kicks.
        // The input pattern is ignored (density is a generator).
        let prog = parse("voice v on drums = \"~\" |> density([60], 8, 1.0, 100, 0)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        assert_eq!(pat.events().len(), 8);
        for ev in pat.events() {
            assert_eq!(ev.pitch(), 60);
        }
    }

    #[test]
    fn color_with_zero_chance_preserves_pattern() {
        // Identity law on `color`: chance = 0.0 is the identity.
        let prog = parse("voice v on drums = \"60 62 64 65\" |> color([99], 0.0, 0)\n").unwrap();
        let s = schedule(&prog).unwrap();
        let pat = s.voices.get("v").unwrap();
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
        assert_eq!(pitches, vec![60, 62, 64, 65]);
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
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.pitch()).collect();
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
            assert_eq!(ev.channel(), 9);
        }
    }

    #[test]
    fn other_bus_uses_channel_zero() {
        let prog = parse("voice lead on synth = \"60 62 64\"\n").unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("lead").unwrap();
        for ev in pat.events() {
            assert_eq!(ev.channel(), 0);
        }
    }

    #[test]
    fn ch_attr_channel_resolution() {
        // `bus pads @ ch=3` sets the zero-based channel to 2 for every
        // voice on that bus, and the scheduler honours it in export the
        // same way the live runtime honours it in playback.
        let prog = parse(concat!(
            "bus pads @ ch=3 : midi 'x'\n",
            "voice keys on pads = \"60 62 64\"\n",
        ))
        .unwrap();
        let sched = schedule(&prog).unwrap();
        let pat = sched.voices.get("keys").unwrap();
        assert!(!pat.events().is_empty(), "keys has events");
        for ev in pat.events() {
            assert_eq!(ev.channel(), 2, "ch=3 maps to zero-based channel 2");
        }
    }

    #[test]
    fn drums_without_ch_keeps_percussion_channel() {
        // A bus named `drums` with no explicit `ch` still falls back
        // to the General MIDI percussion channel 9.
        let prog = parse(concat!(
            "bus drums : midi 'x'\n",
            "voice kick on drums = \"bd ~\"\n",
        ))
        .unwrap();
        let sched = schedule(&prog).unwrap();
        let kick = sched.voices.get("kick").unwrap();
        assert!(!kick.events().is_empty(), "kick has events");
        for ev in kick.events() {
            assert_eq!(ev.channel(), 9);
        }
    }

    #[test]
    fn export_channel_matches_live_ch_attr() {
        // The scheduler's exported channel for a `@ ch=N` bus equals the
        // live runtime's `midi_channel` derivation (`N - 1`). This pins
        // the two paths to one channel so export and playback agree.
        for n in 1..=16u8 {
            let src = format!("bus pads @ ch={n} : midi 'x'\nvoice keys on pads = \"60\"\n");
            let prog = parse(&src).unwrap();
            let sched = schedule(&prog).unwrap();
            let pat = sched.voices.get("keys").unwrap();
            let expected = n - 1;
            for ev in pat.events() {
                assert_eq!(ev.channel(), expected, "ch={n} exports channel {expected}");
            }
        }
    }
}
