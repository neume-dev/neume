//! Coalgebraic process unfolding over cycle-sized pattern observations.
//!
//! Every process step emits one pattern inside the fixed cycle window supplied
//! by [`PatternTransformContext::span`]. [`unfold`] places observation `k` at
//! `k * context.span`; an inner transform cannot stretch the process clock. PatternTransform
//! steps dispatch through the supplied [`PatternTransformRegistry`], so built-in and
//! user-authored transforms share exactly the same implementation path.

use std::collections::{BTreeMap, HashMap};

use neume_core::ticks::Ticks;
use neume_core::{MidiEvent, Pattern};
use neume_stoch::SeedLabel;
use thiserror::Error;

use crate::registry::{
    PatternTransformArg, PatternTransformContext, PatternTransformError, PatternTransformRegistry,
};

/// Arguments selected as a function of the zero-based cycle index.
#[derive(Debug, Clone, PartialEq)]
pub enum CycleArgs {
    /// The same argument vector on every cycle.
    Constant(Vec<PatternTransformArg>),
    /// Pointwise arithmetic progression over a vector of numeric arguments.
    ArithmeticRamp {
        /// Argument vector at cycle zero.
        start: Vec<PatternTransformArg>,
        /// Amount added to each argument after every cycle.
        step: Vec<PatternTransformArg>,
    },
    /// One complete argument vector per cycle.
    Explicit(Vec<Vec<PatternTransformArg>>),
}

impl CycleArgs {
    /// Resolve the argument vector for `cycle`.
    ///
    /// # Errors
    ///
    /// Returns [`ProcessError::MissingCycleArgs`] when an explicit sequence is
    /// too short, or [`ProcessError::InvalidRamp`] when an arithmetic ramp is
    /// not pointwise numeric or overflows.
    pub fn at(&self, cycle: u32) -> Result<Vec<PatternTransformArg>, ProcessError> {
        match self {
            Self::Constant(arguments) => Ok(arguments.clone()),
            Self::Explicit(cycles) => cycles
                .get(cycle as usize)
                .cloned()
                .ok_or(ProcessError::MissingCycleArgs { cycle }),
            Self::ArithmeticRamp { start, step } => {
                if start.len() != step.len() {
                    return Err(ProcessError::InvalidRamp {
                        message: format!(
                            "start has {} arguments but step has {}",
                            start.len(),
                            step.len()
                        ),
                    });
                }
                start
                    .iter()
                    .zip(step)
                    .enumerate()
                    .map(|(position, (initial, increment))| {
                        ramp_argument(initial, increment, cycle, position)
                    })
                    .collect()
            }
        }
    }
}

/// Symbol patterns and the initial word for a deterministic rewrite process.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SymbolMap {
    /// Word emitted on cycle zero.
    pub axiom: Vec<String>,
    /// Pattern realization for each terminal or nonterminal symbol.
    pub patterns: BTreeMap<String, Pattern<MidiEvent>>,
}

/// One process transition family.
#[derive(Debug, Clone, PartialEq)]
pub enum StepFn {
    /// Apply a registered transform independently at each cycle.
    PatternTransform {
        /// Registry key, including keys installed by user code.
        name: String,
        /// Arguments indexed by cycle.
        args: CycleArgs,
    },
    /// Grow the prefix of the source pattern by a fixed event count.
    Additive {
        /// Events added after each observation. Cycle zero emits `grow`.
        grow: u32,
    },
    /// Realize a word, then rewrite every symbol in parallel.
    Rewrite {
        /// Ordered rules. Duplicate left-hand sides are rejected.
        rules: Vec<(String, Vec<String>)>,
        /// Initial word and per-symbol pattern realization.
        realize: SymbolMap,
    },
    /// Elementary cellular automaton with a finite, zero-bounded row.
    Automaton {
        /// Wolfram elementary automaton rule number.
        rule: u8,
        /// Number of cells in each row.
        width: u8,
        /// MIDI pitch emitted by each active cell.
        note_map: Vec<u8>,
    },
}

/// A finite truncation of a process unfold.
#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    /// Transition family used for every observation.
    pub step: StepFn,
    /// Number of cycle observations to emit.
    pub cycles: u32,
}

/// One emitted cycle with its absolute placement in the unfolded process.
#[derive(Debug, Clone, PartialEq)]
pub struct CycleObservation {
    /// Zero-based observation index.
    pub cycle: u32,
    /// Absolute start of this cycle in the unfolded process.
    pub offset: Ticks,
    /// Observed pattern, already shifted by [`Self::offset`].
    pub pattern: Pattern<MidiEvent>,
    /// Declared duration of this observation.
    pub span: Ticks,
}

/// Lossless process trace used by hierarchy and flat-pattern projections.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessTrace {
    /// Ordered cycle observations.
    pub observations: Vec<CycleObservation>,
    /// `observations.len() * PatternTransformContext::span`.
    pub total_span: Ticks,
}

/// Process validation or evaluation failure.
#[derive(Debug, Error)]
pub enum ProcessError {
    /// An inner registered transform failed.
    #[error(transparent)]
    PatternTransform(#[from] PatternTransformError),
    /// An explicit argument sequence omitted a requested cycle.
    #[error("explicit process arguments do not contain cycle {cycle}")]
    MissingCycleArgs {
        /// Missing zero-based cycle.
        cycle: u32,
    },
    /// Arithmetic argument progression is ill formed.
    #[error("invalid cycle-argument ramp: {message}")]
    InvalidRamp {
        /// Precise shape or arithmetic failure.
        message: String,
    },
    /// A process produced a negative cycle span.
    #[error("process cycle {cycle} returned negative span {span}")]
    NegativeSpan {
        /// Zero-based cycle.
        cycle: u32,
        /// Invalid span.
        span: Ticks,
    },
    /// Adding cycle spans overflowed the tick carrier.
    #[error("process span overflow after cycle {cycle}")]
    SpanOverflow {
        /// Zero-based cycle.
        cycle: u32,
    },
    /// Additive growth must make progress.
    #[error("additive process growth must be greater than zero")]
    ZeroGrowth,
    /// Rewrite configuration is not deterministic or realizable.
    #[error("invalid rewrite process: {message}")]
    InvalidRewrite {
        /// Precise configuration failure.
        message: String,
    },
    /// Automaton configuration cannot be mapped to a cycle.
    #[error("invalid automaton process: {message}")]
    InvalidAutomaton {
        /// Precise configuration failure.
        message: String,
    },
}

/// Unfold a process into a single time-concatenated pattern.
///
/// The returned span is exactly `process.cycles * context.span`. Inner transform
/// spans are deliberately ignored so process observations remain aligned to
/// their author-declared cycle clock.
///
/// # Errors
///
/// Returns [`ProcessError`] when cycle arguments, an inner transform, rewrite data,
/// automaton data, or tick arithmetic is invalid.
pub fn unfold(
    subject: &Pattern<MidiEvent>,
    process: &Process,
    registry: &PatternTransformRegistry,
    context: &PatternTransformContext,
) -> Result<(Pattern<MidiEvent>, Ticks), ProcessError> {
    let trace = observe(subject, process, registry, context)?;
    let output = trace.observations.iter().fold(
        Pattern::empty(subject.name.clone()),
        |output, observation| output.merge(&observation.pattern),
    );
    Ok((output, trace.total_span))
}

/// Observe a process without discarding its cycle boundaries.
///
/// Every pattern in the returned trace carries absolute event positions. A
/// hierarchy adapter can wrap each observation in a labelled node and recover
/// the flat output through the ordinary event-order fold.
///
/// # Errors
///
/// Returns the same validation and evaluation errors as [`unfold`].
pub fn observe(
    subject: &Pattern<MidiEvent>,
    process: &Process,
    registry: &PatternTransformRegistry,
    context: &PatternTransformContext,
) -> Result<ProcessTrace, ProcessError> {
    let mut observations = Vec::with_capacity(process.cycles as usize);
    let mut offset = 0;

    match &process.step {
        StepFn::PatternTransform { name, args } => {
            for cycle in 0..process.cycles {
                let arguments = args.at(cycle)?;
                let mut cycle_context = context.clone();
                cycle_context.seed_path = context
                    .seed_path
                    .child(SeedLabel::Name(name.clone()))
                    .child(SeedLabel::Index(u64::from(cycle)));
                cycle_context.seed_occurrence = 0;
                let (observed, _inner_span) =
                    registry.apply(name, subject, &arguments, &cycle_context)?;
                append_cycle(
                    &mut observations,
                    &mut offset,
                    &observed,
                    context.span,
                    cycle,
                )?;
            }
        }
        StepFn::Additive { grow } => {
            if *grow == 0 {
                return Err(ProcessError::ZeroGrowth);
            }
            for cycle in 0..process.cycles {
                let prefix_length = (u64::from(cycle) + 1)
                    .saturating_mul(u64::from(*grow))
                    .min(subject.len() as u64) as usize;
                let observed = Pattern::from_events(
                    subject.events().iter().take(prefix_length).copied(),
                    subject.name.clone(),
                );
                append_cycle(
                    &mut observations,
                    &mut offset,
                    &observed,
                    context.span,
                    cycle,
                )?;
            }
        }
        StepFn::Rewrite { rules, realize } => {
            let rule_table = rewrite_table(rules)?;
            let mut word = realize.axiom.clone();
            for cycle in 0..process.cycles {
                let (observed, _realized_span) = realize_word(&word, realize)?;
                append_cycle(
                    &mut observations,
                    &mut offset,
                    &observed,
                    context.span,
                    cycle,
                )?;
                word = rewrite_word(&word, &rule_table);
            }
        }
        StepFn::Automaton {
            rule,
            width,
            note_map,
        } => {
            validate_automaton(*width, note_map, context.span)?;
            let mut row = seed_row(subject, usize::from(*width), context.span);
            for cycle in 0..process.cycles {
                let observed = realize_row(
                    &row,
                    note_map,
                    context.span,
                    context.channel,
                    subject.events().first().map_or(100, MidiEvent::velocity),
                    &subject.name,
                );
                append_cycle(
                    &mut observations,
                    &mut offset,
                    &observed,
                    context.span,
                    cycle,
                )?;
                row = elementary_step(&row, *rule);
            }
        }
    }

    Ok(ProcessTrace {
        observations,
        total_span: offset,
    })
}

fn append_cycle(
    observations: &mut Vec<CycleObservation>,
    offset: &mut Ticks,
    observed: &Pattern<MidiEvent>,
    span: Ticks,
    cycle: u32,
) -> Result<(), ProcessError> {
    if span < 0 {
        return Err(ProcessError::NegativeSpan { cycle, span });
    }
    observations.push(CycleObservation {
        cycle,
        offset: *offset,
        pattern: observed.shift(*offset),
        span,
    });
    *offset = offset
        .checked_add(span)
        .ok_or(ProcessError::SpanOverflow { cycle })?;
    Ok(())
}

fn ramp_argument(
    start: &PatternTransformArg,
    step: &PatternTransformArg,
    cycle: u32,
    position: usize,
) -> Result<PatternTransformArg, ProcessError> {
    let invalid = |message: String| ProcessError::InvalidRamp {
        message: format!("argument {position}: {message}"),
    };

    match (start, step) {
        (PatternTransformArg::Int(initial), PatternTransformArg::Int(increment)) => {
            let scaled = i64::from(*increment)
                .checked_mul(i64::from(cycle))
                .ok_or_else(|| invalid("signed multiplication overflowed".into()))?;
            let value = i64::from(*initial)
                .checked_add(scaled)
                .and_then(|sum| i32::try_from(sum).ok())
                .ok_or_else(|| invalid("signed addition overflowed i32".into()))?;
            Ok(PatternTransformArg::Int(value))
        }
        (PatternTransformArg::UInt(initial), PatternTransformArg::UInt(increment)) => {
            let value = increment
                .checked_mul(cycle)
                .and_then(|scaled| initial.checked_add(scaled))
                .ok_or_else(|| invalid("unsigned arithmetic overflowed u32".into()))?;
            Ok(PatternTransformArg::UInt(value))
        }
        (PatternTransformArg::Float(initial), PatternTransformArg::Float(increment)) => {
            let value = initial + increment * f64::from(cycle);
            if value.is_finite() {
                Ok(PatternTransformArg::Float(value))
            } else {
                Err(invalid("floating-point result is not finite".into()))
            }
        }
        _ => Err(invalid(format!(
            "expected matching numeric types, got {start:?} and {step:?}"
        ))),
    }
}

fn rewrite_table(
    rules: &[(String, Vec<String>)],
) -> Result<HashMap<&str, &[String]>, ProcessError> {
    let mut table = HashMap::with_capacity(rules.len());
    for (symbol, replacement) in rules {
        if symbol.is_empty() {
            return Err(ProcessError::InvalidRewrite {
                message: "rule symbols cannot be empty".into(),
            });
        }
        if table
            .insert(symbol.as_str(), replacement.as_slice())
            .is_some()
        {
            return Err(ProcessError::InvalidRewrite {
                message: format!("duplicate rule for symbol `{symbol}`"),
            });
        }
    }
    Ok(table)
}

fn rewrite_word(word: &[String], rules: &HashMap<&str, &[String]>) -> Vec<String> {
    word.iter()
        .flat_map(|symbol| {
            rules
                .get(symbol.as_str())
                .map_or_else(|| vec![symbol.clone()], |replacement| replacement.to_vec())
        })
        .collect()
}

fn realize_word(
    word: &[String],
    symbol_map: &SymbolMap,
) -> Result<(Pattern<MidiEvent>, Ticks), ProcessError> {
    let mut output = Pattern::empty("rewrite");
    let mut offset: Ticks = 0;
    for symbol in word {
        let pattern =
            symbol_map
                .patterns
                .get(symbol)
                .ok_or_else(|| ProcessError::InvalidRewrite {
                    message: format!("symbol `{symbol}` has no pattern realization"),
                })?;
        output = output.merge(&pattern.shift(offset));
        offset =
            offset
                .checked_add(pattern.duration_ticks())
                .ok_or(ProcessError::InvalidRewrite {
                    message: "realized word span overflowed the tick carrier".into(),
                })?;
    }
    if !word.is_empty() && offset == 0 {
        return Err(ProcessError::InvalidRewrite {
            message: "a non-empty word must realize to a positive span".into(),
        });
    }
    Ok((output, offset))
}

fn validate_automaton(width: u8, note_map: &[u8], span: Ticks) -> Result<(), ProcessError> {
    if width == 0 {
        return Err(ProcessError::InvalidAutomaton {
            message: "width must be greater than zero".into(),
        });
    }
    if note_map.len() != usize::from(width) {
        return Err(ProcessError::InvalidAutomaton {
            message: format!(
                "note map has {} pitches but width is {width}",
                note_map.len()
            ),
        });
    }
    if span <= 0 {
        return Err(ProcessError::InvalidAutomaton {
            message: format!("cycle span must be positive, got {span}"),
        });
    }
    if let Some(pitch) = note_map.iter().find(|pitch| **pitch > 127) {
        return Err(ProcessError::InvalidAutomaton {
            message: format!("MIDI pitch {pitch} is outside 0..=127"),
        });
    }
    Ok(())
}

fn seed_row(subject: &Pattern<MidiEvent>, width: usize, span: Ticks) -> Vec<bool> {
    let mut row = vec![false; width];
    let width_ticks = width as Ticks;
    for event in subject.events() {
        if event.start_tick() < span {
            let cell = (event.start_tick().saturating_mul(width_ticks) / span)
                .clamp(0, width_ticks - 1) as usize;
            row[cell] = true;
        }
    }
    row
}

fn realize_row(
    row: &[bool],
    note_map: &[u8],
    span: Ticks,
    channel: u8,
    velocity: u8,
    name: &str,
) -> Pattern<MidiEvent> {
    let width = row.len() as Ticks;
    let events = row.iter().enumerate().filter_map(|(cell, active)| {
        if !active {
            return None;
        }
        let cell = cell as Ticks;
        let start = cell * span / width;
        let end = (cell + 1) * span / width;
        MidiEvent::new(
            start,
            (end - start).max(1),
            note_map[cell as usize],
            velocity,
            channel,
        )
        .ok()
    });
    Pattern::from_events(events, name)
}

fn elementary_step(row: &[bool], rule: u8) -> Vec<bool> {
    (0..row.len())
        .map(|cell| {
            let left = cell.checked_sub(1).is_some_and(|index| row[index]);
            let center = row[cell];
            let right = row.get(cell + 1).copied().unwrap_or(false);
            let neighborhood = (u8::from(left) << 2) | (u8::from(center) << 1) | u8::from(right);
            ((rule >> neighborhood) & 1) != 0
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_core::ticks::{BAR, Meter, PPQ};
    use neume_stoch::SeedPath;

    use super::*;
    use crate::registry::PatternTransform;

    fn context(span: Ticks) -> PatternTransformContext {
        PatternTransformContext {
            span,
            cycle: Meter::standard().to_cycle(),
            ppq: PPQ as u32,
            channel: 2,
            voice_name: "process".into(),
            seed_path: SeedPath::root(42),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: None,
        }
    }

    fn note(start: Ticks, duration: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(start, duration, pitch, 90, 2).unwrap()
    }

    struct TickDelay;

    impl PatternTransform for TickDelay {
        fn name(&self) -> &str {
            "tick_delay"
        }

        fn apply(
            &self,
            pattern: &Pattern<MidiEvent>,
            args: &[PatternTransformArg],
            context: &PatternTransformContext,
        ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
            let ticks = match args.first() {
                Some(PatternTransformArg::Int(ticks)) => i64::from(*ticks),
                other => {
                    return Err(PatternTransformError::BadArg {
                        transform: self.name().into(),
                        position: 0,
                        message: format!("expected tick integer, got {other:?}"),
                    });
                }
            };
            Ok((pattern.shift(ticks), context.span))
        }
    }

    #[test]
    fn transform_process_dispatches_registry_transform_with_cycle_ramp() {
        let mut registry = PatternTransformRegistry::new();
        registry
            .insert(Arc::new(TickDelay))
            .expect("tick_delay is a valid transform name");
        let subject = Pattern::from_events([note(0, 30, 60)], "phase");
        let process = Process {
            step: StepFn::PatternTransform {
                name: "tick_delay".into(),
                args: CycleArgs::ArithmeticRamp {
                    start: vec![PatternTransformArg::Int(0)],
                    step: vec![PatternTransformArg::Int(30)],
                },
            },
            cycles: 12,
        };

        let (output, total_span) = unfold(&subject, &process, &registry, &context(480)).unwrap();
        let starts = output
            .events()
            .iter()
            .map(MidiEvent::start_tick)
            .collect::<Vec<_>>();

        assert_eq!(starts[0], 0);
        assert_eq!(starts[5], 5 * 480 + 5 * 30);
        assert_eq!(starts[11], 11 * 480 + 11 * 30);
        assert_eq!(total_span, 12 * 480);
    }

    #[test]
    fn additive_process_grows_prefix_one_event_per_cycle() {
        let subject = Pattern::from_events(
            (0..4).map(|index| note(i64::from(index) * 120, 90, 60 + index as u8)),
            "additive",
        );
        let process = Process {
            step: StepFn::Additive { grow: 1 },
            cycles: 4,
        };

        let (output, total_span) = unfold(
            &subject,
            &process,
            &PatternTransformRegistry::new(),
            &context(480),
        )
        .unwrap();
        let per_cycle = (0..4)
            .map(|cycle| {
                output
                    .events()
                    .iter()
                    .filter(|event| {
                        let start = i64::from(cycle) * 480;
                        start <= event.start_tick() && event.start_tick() < start + 480
                    })
                    .count()
            })
            .collect::<Vec<_>>();

        assert_eq!(per_cycle, vec![1, 2, 3, 4]);
        assert_eq!(total_span, 4 * 480);
    }

    #[test]
    fn rewrite_process_rewrites_in_parallel_on_the_fixed_cycle_clock() {
        let realize = SymbolMap {
            axiom: vec!["A".into()],
            patterns: BTreeMap::from([
                ("A".into(), Pattern::from_events([note(0, 100, 60)], "A")),
                ("B".into(), Pattern::from_events([note(0, 200, 67)], "B")),
            ]),
        };
        let process = Process {
            step: StepFn::Rewrite {
                rules: vec![
                    ("A".into(), vec!["A".into(), "B".into()]),
                    ("B".into(), vec!["A".into()]),
                ],
                realize,
            },
            cycles: 3,
        };

        let (output, total_span) = unfold(
            &Pattern::empty("seed"),
            &process,
            &PatternTransformRegistry::new(),
            &context(BAR),
        )
        .unwrap();

        assert_eq!(output.len(), 1 + 2 + 3);
        assert_eq!(total_span, 3 * BAR);
        assert_eq!(
            output
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![0, BAR, BAR + 100, 2 * BAR, 2 * BAR + 100, 2 * BAR + 300]
        );
    }

    #[test]
    fn rule_90_automaton_emits_known_rows() {
        let span = 700;
        let subject = Pattern::from_events([note(350, 50, 60)], "rule90");
        let process = Process {
            step: StepFn::Automaton {
                rule: 90,
                width: 7,
                note_map: vec![60, 61, 62, 63, 64, 65, 66],
            },
            cycles: 4,
        };

        let (output, total_span) = unfold(
            &subject,
            &process,
            &PatternTransformRegistry::new(),
            &context(span),
        )
        .unwrap();
        let rows = (0..4)
            .map(|cycle| {
                let start = i64::from(cycle) * span;
                output
                    .events()
                    .iter()
                    .filter(|event| {
                        start <= event.start_tick() && event.start_tick() < start + span
                    })
                    .map(MidiEvent::pitch)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        assert_eq!(
            rows,
            vec![vec![63], vec![62, 64], vec![61, 65], vec![60, 62, 64, 66],]
        );
        assert_eq!(total_span, 4 * span);
    }

    #[test]
    fn transform_process_keeps_fixed_cycle_span_when_inner_transform_reports_growth() {
        struct GrowingSpan;
        impl PatternTransform for GrowingSpan {
            fn name(&self) -> &str {
                "growing_span"
            }

            fn apply(
                &self,
                pattern: &Pattern<MidiEvent>,
                args: &[PatternTransformArg],
                context: &PatternTransformContext,
            ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
                let extra = match args.first() {
                    Some(PatternTransformArg::Int(extra)) => i64::from(*extra),
                    _ => 0,
                };
                Ok((pattern.clone(), context.span + extra))
            }
        }

        let mut registry = PatternTransformRegistry::new();
        registry
            .insert(Arc::new(GrowingSpan))
            .expect("growing_span is a valid transform name");
        let process = Process {
            step: StepFn::PatternTransform {
                name: "growing_span".into(),
                args: CycleArgs::Explicit(vec![
                    vec![PatternTransformArg::Int(0)],
                    vec![PatternTransformArg::Int(100)],
                    vec![PatternTransformArg::Int(200)],
                ]),
            },
            cycles: 3,
        };

        let subject = Pattern::from_events([note(0, 10, 60)], "span");
        let process_context = context(400);
        let trace = observe(&subject, &process, &registry, &process_context).unwrap();
        assert_eq!(
            trace
                .observations
                .iter()
                .map(|observation| (observation.offset, observation.span))
                .collect::<Vec<_>>(),
            vec![(0, 400), (400, 400), (800, 400)]
        );

        let (output, total_span) = unfold(&subject, &process, &registry, &process_context).unwrap();

        assert_eq!(total_span, 3 * 400);
        assert_eq!(
            output
                .events()
                .iter()
                .map(MidiEvent::start_tick)
                .collect::<Vec<_>>(),
            vec![0, 400, 800]
        );
    }
}
