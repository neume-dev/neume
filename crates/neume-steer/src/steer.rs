//! Reproducible rejection, annealing, and evolutionary steering.

use std::cmp::Ordering;

use neume_analysis::{
    AnalysisCtx, AnalysisError, AnalyzerRegistry, MeterSpec, Objective, ObjectiveError, score,
};
use neume_dsl::{Expr, Program, ScheduleError, Stmt, schedule};
use neume_pattern_transform::{PatternTransformRegistry, default_registry};
use neume_stoch::{SeedLabel, SeedPath};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::genome::{Genome, GenomeError, Knob, KnobValue, all_paths, at_path};

/// Deterministic search algorithm and its checked parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    /// Sample independent candidates and retain improvements no worse than a
    /// threshold.
    Rejection {
        /// Largest accepted objective value.
        threshold: f64,
    },
    /// Seeded simulated annealing.
    Anneal {
        /// Positive initial temperature.
        t0: f64,
        /// Geometric multiplier in `(0, 1]`.
        cooling: f64,
    },
    /// Seeded population search.
    Evolution {
        /// Maximum retained population size.
        pop: usize,
        /// Number of top candidates eligible as parents.
        elitism: usize,
        /// Per-knob mutation probability in `[0, 1]`.
        mutation: f64,
    },
}

/// Complete reproducible search configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchSpec {
    /// Search strategy.
    pub strategy: Strategy,
    /// Maximum number of phenotype evaluations, including the base.
    pub budget: u32,
    /// Root of every evaluation and knob seed path.
    pub seed: u64,
}

/// Deterministic search result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SteerReport {
    /// Best voice expression found.
    pub winner: Expr,
    /// Winner's objective score.
    pub score: f64,
    /// Evaluation index and monotone best-so-far score.
    pub trace: Vec<(u32, f64)>,
    /// Number of phenotype evaluations charged to the budget.
    pub evaluations: u32,
}

impl SteerReport {
    /// Emit the winner as ordinary, reparsable neume expression source.
    #[must_use]
    pub fn winner_source(&self) -> String {
        neume_dsl::unparse::unparse_expr(&self.winner)
    }
}

/// Search a voice using automatically discovered numeric, seed, and reorder
/// knobs.
///
/// Invalid inputs return a deterministic unchanged fallback report. Call
/// [`try_steer`] when diagnostics are required.
#[must_use]
pub fn steer(
    program: &Program,
    voice: &str,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
) -> SteerReport {
    try_steer(program, voice, objective, spec, analyzers).unwrap_or_else(|_| {
        fallback_report(voice_body(program, voice).unwrap_or_else(|| missing_voice_expr(voice)))
    })
}

/// Checked form of [`steer`].
pub fn try_steer(
    program: &Program,
    voice: &str,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
) -> Result<SteerReport, SteerError> {
    let body = voice_body(program, voice)
        .ok_or_else(|| SteerError::MissingVoice { name: voice.into() })?;
    let transforms = default_registry();
    let genome = discover_genome(body, &transforms)?;
    try_steer_genome(program, voice, &genome, objective, spec, analyzers)
}

/// Search an explicit genome.
///
/// Invalid inputs return an unchanged deterministic fallback. Call
/// [`try_steer_genome`] when diagnostics are required.
#[must_use]
pub fn steer_genome(
    program: &Program,
    voice: &str,
    genome: &Genome,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
) -> SteerReport {
    try_steer_genome(program, voice, genome, objective, spec, analyzers)
        .unwrap_or_else(|_| fallback_report(genome.base.clone()))
}

/// Checked explicit-genome search.
pub fn try_steer_genome(
    program: &Program,
    voice: &str,
    genome: &Genome,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
) -> Result<SteerReport, SteerError> {
    validate_spec(spec)?;
    genome.validate()?;
    if voice_body(program, voice).is_none() {
        return Err(SteerError::MissingVoice { name: voice.into() });
    }

    if spec.budget == 0 {
        return Ok(SteerReport {
            winner: genome.base.clone(),
            score: f64::INFINITY,
            trace: Vec::new(),
            evaluations: 0,
        });
    }
    let base_score = evaluate(program, voice, &genome.base, objective, analyzers)?;

    let mut report = SteerReport {
        winner: genome.base.clone(),
        score: base_score,
        trace: vec![(1, base_score)],
        evaluations: 1,
    };
    if genome.knobs.is_empty() || spec.budget == 1 {
        return Ok(report);
    }

    match spec.strategy {
        Strategy::Rejection { threshold } => rejection(
            program,
            voice,
            genome,
            objective,
            spec,
            analyzers,
            threshold,
            &mut report,
        ),
        Strategy::Anneal { t0, cooling } => anneal(
            program,
            voice,
            genome,
            objective,
            spec,
            analyzers,
            t0,
            cooling,
            &mut report,
        ),
        Strategy::Evolution {
            pop,
            elitism,
            mutation,
        } => evolution(
            program,
            voice,
            genome,
            objective,
            spec,
            analyzers,
            pop,
            elitism,
            mutation,
            &mut report,
        ),
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn rejection(
    program: &Program,
    voice: &str,
    genome: &Genome,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
    threshold: f64,
    report: &mut SteerReport,
) {
    while report.evaluations < spec.budget {
        let sample = report.evaluations - 1;
        let candidate = mutate(genome, &genome.base, spec.seed, sample, 1.0);
        observe(
            program,
            voice,
            objective,
            analyzers,
            candidate,
            Some(threshold),
            report,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn anneal(
    program: &Program,
    voice: &str,
    genome: &Genome,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
    t0: f64,
    cooling: f64,
    report: &mut SteerReport,
) {
    let mut current = genome.base.clone();
    let mut current_score = report.score;
    while report.evaluations < spec.budget {
        let sample = report.evaluations - 1;
        let candidate = mutate(genome, &current, spec.seed, sample, 1.0);
        let candidate_score =
            evaluate(program, voice, &candidate, objective, analyzers).unwrap_or(f64::INFINITY);
        report.evaluations += 1;
        let temperature = t0 * cooling.powf(f64::from(sample));
        let delta = candidate_score - current_score;
        let accept = delta <= 0.0
            || unit(
                &SeedPath::root(spec.seed)
                    .child(SeedLabel::Name("anneal_accept".into()))
                    .child(SeedLabel::Index(u64::from(sample))),
            ) < (-delta / temperature.max(f64::MIN_POSITIVE)).exp();
        if accept {
            current = candidate.clone();
            current_score = candidate_score;
        }
        retain_best(candidate, candidate_score, report);
        report.trace.push((report.evaluations, report.score));
    }
}

#[allow(clippy::too_many_arguments)]
fn evolution(
    program: &Program,
    voice: &str,
    genome: &Genome,
    objective: &Objective,
    spec: &SearchSpec,
    analyzers: &AnalyzerRegistry,
    pop: usize,
    elitism: usize,
    mutation: f64,
    report: &mut SteerReport,
) {
    let mut population = vec![(genome.base.clone(), report.score)];
    while report.evaluations < spec.budget {
        population.sort_by(score_order);
        let parents = elitism.min(population.len());
        let sample = report.evaluations - 1;
        let parent_index = (SeedPath::root(spec.seed)
            .child(SeedLabel::Name("evolution_parent".into()))
            .child(SeedLabel::Index(u64::from(sample)))
            .draw_u64() as usize)
            % parents;
        let candidate = mutate(
            genome,
            &population[parent_index].0,
            spec.seed,
            sample,
            mutation,
        );
        let candidate_score =
            evaluate(program, voice, &candidate, objective, analyzers).unwrap_or(f64::INFINITY);
        report.evaluations += 1;
        population.push((candidate.clone(), candidate_score));
        population.sort_by(score_order);
        population.truncate(pop);
        retain_best(candidate, candidate_score, report);
        report.trace.push((report.evaluations, report.score));
    }
}

fn score_order(left: &(Expr, f64), right: &(Expr, f64)) -> Ordering {
    left.1.total_cmp(&right.1).then_with(|| {
        neume_dsl::unparse::unparse_expr(&left.0).cmp(&neume_dsl::unparse::unparse_expr(&right.0))
    })
}

#[allow(clippy::too_many_arguments)]
fn observe(
    program: &Program,
    voice: &str,
    objective: &Objective,
    analyzers: &AnalyzerRegistry,
    candidate: Expr,
    threshold: Option<f64>,
    report: &mut SteerReport,
) {
    let candidate_score =
        evaluate(program, voice, &candidate, objective, analyzers).unwrap_or(f64::INFINITY);
    report.evaluations += 1;
    if threshold.is_none_or(|limit| candidate_score <= limit) {
        retain_best(candidate, candidate_score, report);
    }
    report.trace.push((report.evaluations, report.score));
}

fn retain_best(candidate: Expr, candidate_score: f64, report: &mut SteerReport) {
    if candidate_score < report.score
        || (candidate_score.total_cmp(&report.score) == Ordering::Equal
            && neume_dsl::unparse::unparse_expr(&candidate)
                < neume_dsl::unparse::unparse_expr(&report.winner))
    {
        report.winner = candidate;
        report.score = candidate_score;
    }
}

fn mutate(genome: &Genome, origin: &Expr, seed: u64, sample: u32, probability: f64) -> Expr {
    let Ok(origin_genome) = Genome::new(origin.clone(), genome.knobs.clone()) else {
        return origin.clone();
    };
    let values = origin_genome
        .knobs
        .iter()
        .enumerate()
        .map(|(index, knob)| {
            let path = SeedPath::root(seed)
                .child(SeedLabel::Name("evaluation".into()))
                .child(SeedLabel::Index(u64::from(sample)))
                .child(SeedLabel::Name("knob".into()))
                .child(SeedLabel::Index(index as u64));
            let mutate = probability >= 1.0
                || unit(&path.child(SeedLabel::Name("mutation".into()))) < probability;
            sample_value(origin, knob, &path, sample, mutate)
        })
        .collect::<Vec<_>>();
    origin_genome
        .realize(&values)
        .unwrap_or_else(|_| origin.clone())
}

fn sample_value(
    origin: &Expr,
    knob: &Knob,
    path: &SeedPath,
    sample: u32,
    mutate: bool,
) -> KnobValue {
    let node = at_path(origin, knob.path()).expect("genome paths are validated");
    match knob {
        Knob::NumArg { lo, hi, .. } => {
            let Expr::Number {
                value: current,
                is_float,
                ..
            } = node
            else {
                unreachable!("numeric knob validated")
            };
            if !mutate {
                return KnobValue::Number(*current);
            }
            let value = match sample {
                0 => *lo,
                1 => *hi,
                2 => f64::midpoint(*lo, *hi),
                _ => lo + unit(path) * (hi - lo),
            };
            KnobValue::Number(if *is_float { value } else { value.round() })
        }
        Knob::Seed { .. } => {
            let Expr::Number { value, .. } = node else {
                unreachable!("seed knob validated")
            };
            KnobValue::Seed(if mutate {
                path.draw_u64() >> 11
            } else {
                *value as u64
            })
        }
        Knob::TransformSwap { pool, .. } => {
            let current = match node {
                Expr::Call { func, .. } => func,
                Expr::Identifier { name, .. } => name,
                _ => unreachable!("transform knob validated"),
            };
            if mutate {
                KnobValue::PatternTransform(pool[(path.draw_u64() as usize) % pool.len()].clone())
            } else {
                KnobValue::PatternTransform(current.clone())
            }
        }
        Knob::Reorder { .. } => {
            let size = reorder_size(node);
            let mut order = (0..size).collect::<Vec<_>>();
            if mutate {
                for end in (1..size).rev() {
                    let choice =
                        (path.child(SeedLabel::Index(end as u64)).draw_u64() as usize) % (end + 1);
                    order.swap(end, choice);
                }
                if order.iter().copied().eq(0..size) && size > 1 {
                    order.reverse();
                }
            }
            KnobValue::Order(order)
        }
    }
}

fn reorder_size(expression: &Expr) -> usize {
    match expression {
        Expr::Compose { .. } => 2,
        Expr::Pipe { left, .. } => 1 + pipe_prefix_len(left),
        Expr::Call { args, .. } => args.len(),
        _ => 0,
    }
}

fn pipe_prefix_len(expression: &Expr) -> usize {
    match expression {
        Expr::Pipe { left, .. } => 1 + pipe_prefix_len(left),
        _ => 0,
    }
}

fn unit(path: &SeedPath) -> f64 {
    const DENOMINATOR: f64 = (1_u64 << 53) as f64;
    (path.draw_u64() >> 11) as f64 / DENOMINATOR
}

fn discover_genome(
    base: Expr,
    transforms: &PatternTransformRegistry,
) -> Result<Genome, GenomeError> {
    let mut knobs = Vec::new();
    for path in all_paths(&base) {
        let Some(node) = at_path(&base, &path) else {
            continue;
        };
        match node {
            Expr::Call {
                func, args, kwargs, ..
            } => {
                if func == "compose" && args.len() > 1 {
                    knobs.push(Knob::Reorder { path: path.clone() });
                }
                if transforms.get(func).is_some() {
                    for (index, argument) in args.iter().enumerate() {
                        if let Expr::Number { value, .. } = argument {
                            let radius = value.abs().max(12.0);
                            let mut argument_path = path.clone();
                            argument_path.push(index);
                            knobs.push(Knob::NumArg {
                                path: argument_path,
                                lo: -radius,
                                hi: radius,
                            });
                        }
                    }
                    for (index, keyword) in kwargs.iter().enumerate() {
                        if keyword.key == "seed" && matches!(keyword.value, Expr::Number { .. }) {
                            let mut seed_path = path.clone();
                            seed_path.push(args.len() + index);
                            knobs.push(Knob::Seed { path: seed_path });
                        }
                    }
                }
            }
            Expr::Compose { .. } => knobs.push(Knob::Reorder { path }),
            _ => {}
        }
    }
    Genome::new(base, knobs)
}

fn evaluate(
    program: &Program,
    voice: &str,
    expression: &Expr,
    objective: &Objective,
    analyzers: &AnalyzerRegistry,
) -> Result<f64, SteerError> {
    let mut candidate = program.clone();
    replace_voice_body(&mut candidate, voice, expression.clone())?;
    let scheduled = schedule(&candidate)?;
    let edo = scheduled
        .tuning
        .as_deref()
        .and_then(parse_edo)
        .unwrap_or(12);
    let meter = MeterSpec::cycle(scheduled.cycle.clone(), 2)?;
    let context = AnalysisCtx::new(scheduled.ppq, edo, meter)?;
    Ok(score(objective, analyzers, &scheduled.voices, &context)?)
}

fn parse_edo(value: &str) -> Option<u32> {
    value
        .to_ascii_lowercase()
        .replace(['-', '_'], "")
        .strip_suffix("edo")
        .and_then(|digits| digits.parse().ok())
        .filter(|edo| *edo > 0)
}

fn voice_body(program: &Program, voice: &str) -> Option<Expr> {
    program
        .statements
        .iter()
        .find_map(|statement| match statement {
            Stmt::VoiceDecl { name, body, .. } if name == voice => Some(body.clone()),
            _ => None,
        })
}

fn replace_voice_body(
    program: &mut Program,
    voice: &str,
    expression: Expr,
) -> Result<(), SteerError> {
    let body = program
        .statements
        .iter_mut()
        .find_map(|statement| match statement {
            Stmt::VoiceDecl { name, body, .. } if name == voice => Some(body),
            _ => None,
        })
        .ok_or_else(|| SteerError::MissingVoice { name: voice.into() })?;
    *body = expression;
    Ok(())
}

fn validate_spec(spec: &SearchSpec) -> Result<(), SteerError> {
    match spec.strategy {
        Strategy::Rejection { threshold } if !threshold.is_finite() => Err(
            SteerError::InvalidStrategy("rejection threshold must be finite".into()),
        ),
        Strategy::Anneal { t0, cooling }
            if !(t0.is_finite()
                && t0 > 0.0
                && cooling.is_finite()
                && 0.0 < cooling
                && cooling <= 1.0) =>
        {
            Err(SteerError::InvalidStrategy(
                "annealing requires t0 > 0 and 0 < cooling <= 1".into(),
            ))
        }
        Strategy::Evolution {
            pop,
            elitism,
            mutation,
        } if pop == 0
            || elitism == 0
            || elitism > pop
            || !mutation.is_finite()
            || !(0.0..=1.0).contains(&mutation) =>
        {
            Err(SteerError::InvalidStrategy(
                "evolution requires pop > 0, 0 < elitism <= pop, and mutation in [0, 1]".into(),
            ))
        }
        _ => Ok(()),
    }
}

fn fallback_report(winner: Expr) -> SteerReport {
    SteerReport {
        winner,
        score: f64::INFINITY,
        trace: Vec::new(),
        evaluations: 0,
    }
}

fn missing_voice_expr(voice: &str) -> Expr {
    Expr::Identifier {
        span: neume_dsl::Span::default(),
        name: voice.into(),
    }
}

/// Checked steering failure.
#[derive(Debug, Error)]
pub enum SteerError {
    /// Requested voice is absent.
    #[error("program has no voice `{name}`")]
    MissingVoice {
        /// Missing name.
        name: String,
    },
    /// Genome is structurally invalid.
    #[error(transparent)]
    Genome(#[from] GenomeError),
    /// Search parameters are invalid.
    #[error("invalid search strategy: {0}")]
    InvalidStrategy(String),
    /// Candidate scheduling failed.
    #[error(transparent)]
    Schedule(#[from] ScheduleError),
    /// Analysis context could not be constructed.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// Objective evaluation failed.
    #[error(transparent)]
    Objective(#[from] ObjectiveError),
}

#[cfg(test)]
mod tests {
    use neume_analysis::{DistKind, Target, Term};
    use neume_dsl::Span;

    use super::*;

    fn fixture() -> (Program, Genome, Objective, AnalyzerRegistry) {
        let program = neume_dsl::parse(
            "voice lead on main = \"60 64 67 72\" |> approach(4, 120, 80, 120, 1, 0)\n",
        )
        .unwrap();
        let body = voice_body(&program, "lead").unwrap();
        let genome = Genome::new(
            body,
            vec![Knob::NumArg {
                path: vec![1, 5],
                lo: -7.0,
                hi: 7.0,
            }],
        )
        .unwrap();
        let target_expression = genome.substitute(0, KnobValue::Number(7.0)).unwrap();
        let mut target_program = program.clone();
        replace_voice_body(&mut target_program, "lead", target_expression).unwrap();
        let target_schedule = schedule(&target_program).unwrap();
        let registry = AnalyzerRegistry::default_registry();
        let target = registry
            .get("ic_vector")
            .unwrap()
            .analyze(
                target_schedule.voices.get("lead").unwrap(),
                &AnalysisCtx::standard(),
            )
            .values;
        let objective = Objective::new(
            "steer interval profile",
            vec![
                Term::new(
                    "lead",
                    "ic_vector",
                    Target::Vector(target),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        (program, genome, objective, registry)
    }

    fn strategies() -> [Strategy; 3] {
        [
            Strategy::Rejection { threshold: 0.0 },
            Strategy::Anneal {
                t0: 1.0,
                cooling: 0.8,
            },
            Strategy::Evolution {
                pop: 4,
                elitism: 2,
                mutation: 1.0,
            },
        ]
    }

    #[test]
    fn identical_search_specs_produce_byte_identical_reports() {
        let (program, genome, objective, registry) = fixture();
        let spec = SearchSpec {
            strategy: Strategy::Anneal {
                t0: 2.0,
                cooling: 0.9,
            },
            budget: 12,
            seed: 17,
        };
        let first =
            try_steer_genome(&program, "lead", &genome, &objective, &spec, &registry).unwrap();
        let second =
            try_steer_genome(&program, "lead", &genome, &objective, &spec, &registry).unwrap();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_vec(&first).unwrap(),
            serde_json::to_vec(&second).unwrap()
        );
    }

    #[test]
    fn public_steer_entry_point_is_reproducible() {
        let (program, _, objective, registry) = fixture();
        let spec = SearchSpec {
            strategy: Strategy::Rejection { threshold: 0.0 },
            budget: 8,
            seed: 31,
        };
        let first = steer(&program, "lead", &objective, &spec, &registry);
        let second = steer(&program, "lead", &objective, &spec, &registry);
        assert_eq!(first, second);
    }

    #[test]
    fn every_strategy_improves_or_matches_and_respects_budget() {
        let (program, genome, objective, registry) = fixture();
        for strategy in strategies() {
            let spec = SearchSpec {
                strategy,
                budget: 9,
                seed: 23,
            };
            let report =
                try_steer_genome(&program, "lead", &genome, &objective, &spec, &registry).unwrap();
            let base = evaluate(&program, "lead", &genome.base, &objective, &registry).unwrap();
            assert!(report.score <= base);
            assert!(report.evaluations <= spec.budget);
            assert!(report.trace.windows(2).all(|pair| pair[1].1 <= pair[0].1));
        }
    }

    #[test]
    fn fixed_search_strictly_improves_interval_profile_target() {
        let (program, genome, objective, registry) = fixture();
        let report = try_steer_genome(
            &program,
            "lead",
            &genome,
            &objective,
            &SearchSpec {
                strategy: Strategy::Anneal {
                    t0: 1.0,
                    cooling: 0.5,
                },
                budget: 3,
                seed: 5,
            },
            &registry,
        )
        .unwrap();
        let base = evaluate(&program, "lead", &genome.base, &objective, &registry).unwrap();
        assert!(report.score < base, "{}", report.winner_source());
        assert!(report.score.abs() < f64::EPSILON);
    }

    #[test]
    fn winner_source_reparses_to_the_same_expression() {
        let (program, genome, objective, registry) = fixture();
        let report = try_steer_genome(
            &program,
            "lead",
            &genome,
            &objective,
            &SearchSpec {
                strategy: Strategy::Rejection { threshold: 0.0 },
                budget: 3,
                seed: 1,
            },
            &registry,
        )
        .unwrap();
        let reparsed = neume_dsl::parse(&format!(
            "voice lead on main = {}\n",
            report.winner_source()
        ))
        .unwrap();
        assert_eq!(voice_body(&reparsed, "lead"), Some(report.winner));
    }

    #[test]
    fn knobless_genome_returns_base_unchanged() {
        let (program, _, objective, registry) = fixture();
        let base = voice_body(&program, "lead").unwrap();
        let genome = Genome::new(base.clone(), Vec::new()).unwrap();
        let report = try_steer_genome(
            &program,
            "lead",
            &genome,
            &objective,
            &SearchSpec {
                strategy: Strategy::Evolution {
                    pop: 4,
                    elitism: 1,
                    mutation: 0.5,
                },
                budget: 100,
                seed: 9,
            },
            &registry,
        )
        .unwrap();
        assert_eq!(report.winner, base);
        assert_eq!(report.evaluations, 1);
    }

    #[test]
    fn automatic_discovery_wires_registered_transform_arguments() {
        let program = neume_dsl::parse("voice lead on main = \"60\" |> transpose(0)\n").unwrap();
        let body = voice_body(&program, "lead").unwrap();
        let genome = discover_genome(body, &default_registry()).unwrap();
        assert_eq!(genome.knobs.len(), 1);
        assert!(matches!(
            genome.knobs[0],
            Knob::NumArg {
                ref path,
                lo: -12.0,
                hi: 12.0
            } if path == &[1, 0]
        ));
    }

    #[test]
    fn zero_budget_is_reported_without_a_charged_evaluation() {
        let (program, genome, objective, registry) = fixture();
        let report = try_steer_genome(
            &program,
            "lead",
            &genome,
            &objective,
            &SearchSpec {
                strategy: Strategy::Rejection { threshold: 0.0 },
                budget: 0,
                seed: 0,
            },
            &registry,
        )
        .unwrap();
        assert_eq!(report.evaluations, 0);
        assert!(report.trace.is_empty());
    }

    #[test]
    fn explicit_expression_constructor_remains_span_insensitive() {
        let left = Expr::Identifier {
            span: Span::new(1, 2),
            name: "transpose".into(),
        };
        let right = Expr::Identifier {
            span: Span::default(),
            name: "transpose".into(),
        };
        assert_eq!(left, right);
    }
}
