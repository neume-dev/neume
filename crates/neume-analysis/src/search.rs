//! Event-derived analyzers and finite-domain objective interpretation.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use neume_core::{MidiEvent, Pattern};
use neume_features::{Coincidence, Metric, MetricKind, PeriodRelation, PitchAlignment};
use neume_solve::{
    Assignment, DomStore, ObjectiveEvalError, ObjectiveEvaluator, PatternTemplate, ScoreCsp,
    SlotValue,
};

use crate::{
    AnalysisCtx, Analyzer, AnalyzerRegistry, Axis, DistKind, FeatureSpace, FeatureVec, Objective,
    ObjectiveError, Symmetry, Target, distance, project_genre_target, score,
};

fn l1_metric() -> Metric {
    Metric {
        kind: MetricKind::L1,
        is_pseudometric: false,
    }
}

/// Four-coordinate interaction analyzer.
///
/// Coordinates are onset coincidence rate, onset complementarity, exact
/// imitation lag in beats, and normalized register overlap. A multi-voice
/// input is represented by MIDI channels. [`AnalysisSearchObjective`] creates
/// such channel-separated virtual patterns from `voice_a+voice_b` terms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction;

impl Analyzer for Interaction {
    fn name(&self) -> &'static str {
        "interaction"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Interaction,
            dims: 4,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant, Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, ctx: &AnalysisCtx) -> FeatureVec {
        let mut by_channel = BTreeMap::<u8, Vec<MidiEvent>>::new();
        for event in pattern.events() {
            by_channel.entry(event.channel()).or_default().push(*event);
        }
        let voices = by_channel.into_values().collect::<Vec<_>>();
        if voices.len() < 2 {
            return FeatureVec::new(self.name(), vec![0.0; 4]);
        }
        let left = &voices[0];
        let right = &voices[1];
        let left_onsets = left
            .iter()
            .map(MidiEvent::start_tick)
            .collect::<BTreeSet<_>>();
        let right_onsets = right
            .iter()
            .map(MidiEvent::start_tick)
            .collect::<BTreeSet<_>>();
        let union = left_onsets.union(&right_onsets).count();
        let coincidence = if union == 0 {
            0.0
        } else {
            left_onsets.intersection(&right_onsets).count() as f64 / union as f64
        };
        let complementarity = 1.0 - coincidence;
        let imitation_lag =
            exact_imitation_lag(left, right).map_or(0.0, |ticks| ticks as f64 / f64::from(ctx.ppq));
        let register_overlap = register_overlap(left, right);
        FeatureVec::new(
            self.name(),
            vec![
                coincidence,
                complementarity,
                imitation_lag,
                register_overlap,
            ],
        )
    }
}

/// Signed melodic interval histogram over the range `-12..=12`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntervalHistogram;

impl Analyzer for IntervalHistogram {
    fn name(&self) -> &'static str {
        "interval_histogram"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Pitch,
            dims: 25,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant, Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let mut values = vec![0.0; 25];
        for pair in pattern.events().windows(2) {
            let interval = (i16::from(pair[1].pitch()) - i16::from(pair[0].pitch())).clamp(-12, 12);
            values[(interval + 12) as usize] += 1.0;
        }
        normalize(&mut values);
        FeatureVec::new(self.name(), values)
    }
}

/// Mean run length for rising, repeated, and falling contour segments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContourRuns;

impl Analyzer for ContourRuns {
    fn name(&self) -> &'static str {
        "contour_runs"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Motif,
            dims: 3,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant, Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let directions = pattern
            .events()
            .windows(2)
            .map(|pair| match pair[1].pitch().cmp(&pair[0].pitch()) {
                std::cmp::Ordering::Greater => 0,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 2,
            })
            .collect::<Vec<_>>();
        let mut totals = [0_usize; 3];
        let mut runs = [0_usize; 3];
        let mut index = 0;
        while index < directions.len() {
            let direction = directions[index];
            let mut end = index + 1;
            while end < directions.len() && directions[end] == direction {
                end += 1;
            }
            totals[direction] += end - index;
            runs[direction] += 1;
            index = end;
        }
        FeatureVec::new(
            self.name(),
            (0..3)
                .map(|direction| {
                    if runs[direction] == 0 {
                        0.0
                    } else {
                        totals[direction] as f64 / runs[direction] as f64
                    }
                })
                .collect(),
        )
    }
}

/// Event counts in fixed-width onset windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnsetDensity {
    window_ticks: i64,
    windows: usize,
}

impl OnsetDensity {
    /// Construct an onset-density analyzer.
    ///
    /// # Errors
    ///
    /// Rejects non-positive window sizes and zero output windows.
    pub fn new(window_ticks: i64, windows: usize) -> Result<Self, SearchAnalysisError> {
        if window_ticks <= 0 || windows == 0 {
            Err(SearchAnalysisError::InvalidDensityWindow)
        } else {
            Ok(Self {
                window_ticks,
                windows,
            })
        }
    }

    /// Width of one output window in ticks.
    #[must_use]
    pub const fn window_ticks(self) -> i64 {
        self.window_ticks
    }

    /// Number of output windows.
    #[must_use]
    pub const fn windows(self) -> usize {
        self.windows
    }
}

impl Analyzer for OnsetDensity {
    fn name(&self) -> &'static str {
        "onset_density"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Rhythm,
            dims: self.windows,
            metric: l1_metric(),
            symmetries: Vec::new(),
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let mut values = vec![0.0; self.windows];
        for event in pattern.events() {
            let window = event.start_tick().div_euclid(self.window_ticks);
            if let Ok(window) = usize::try_from(window)
                && window < self.windows
            {
                values[window] += 1.0;
            }
        }
        FeatureVec::new(self.name(), values)
    }
}

/// Mean MIDI pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterCentroid;

impl Analyzer for RegisterCentroid {
    fn name(&self) -> &'static str {
        "register_centroid"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Pitch,
            dims: 1,
            metric: l1_metric(),
            symmetries: Vec::new(),
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let value = mean(
            pattern
                .events()
                .iter()
                .map(|event| f64::from(event.pitch())),
        );
        FeatureVec::new(self.name(), vec![value])
    }
}

/// Velocity mean, population standard deviation, and least-squares slope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VelocityProfile;

impl Analyzer for VelocityProfile {
    fn name(&self) -> &'static str {
        "velocity_profile"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Control,
            dims: 3,
            metric: l1_metric(),
            symmetries: vec![Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let values = pattern
            .events()
            .iter()
            .map(|event| f64::from(event.velocity()))
            .collect::<Vec<_>>();
        let average = mean(values.iter().copied());
        let deviation = if values.is_empty() {
            0.0
        } else {
            (values
                .iter()
                .map(|value| (value - average).powi(2))
                .sum::<f64>()
                / values.len() as f64)
                .sqrt()
        };
        let slope = regression_slope(&values);
        FeatureVec::new(self.name(), vec![average, deviation, slope])
    }
}

/// Build the analysis registry used by objective search.
///
/// The existing six analyzers remain registered. Search-specific analyzers
/// extend that registry rather than replacing its vocabulary.
pub fn search_analyzer_registry(
    ctx: &AnalysisCtx,
    density: OnsetDensity,
) -> Result<AnalyzerRegistry, SearchAnalysisError> {
    let mut registry = AnalyzerRegistry::for_context(ctx)
        .map_err(|error| SearchAnalysisError::Registry(error.to_string()))?;
    registry.insert(Arc::new(Interaction));
    registry.insert(Arc::new(IntervalHistogram));
    registry.insert(Arc::new(ContourRuns));
    registry.insert(Arc::new(density));
    registry.insert(Arc::new(RegisterCentroid));
    registry.insert(Arc::new(VelocityProfile));
    Ok(registry)
}

/// Objective interpreter backed by the shared analysis vocabulary.
pub struct AnalysisSearchObjective<'a> {
    objective: &'a Objective,
    registry: &'a AnalyzerRegistry,
    context: &'a AnalysisCtx,
}

impl<'a> AnalysisSearchObjective<'a> {
    /// Bind declarative objective data to its analyzer registry and context.
    #[must_use]
    pub const fn new(
        objective: &'a Objective,
        registry: &'a AnalyzerRegistry,
        context: &'a AnalysisCtx,
    ) -> Self {
        Self {
            objective,
            registry,
            context,
        }
    }

    fn prepared_objective(&self) -> Result<Objective, ObjectiveError> {
        let mut objective = self.objective.clone();
        for term in &mut objective.terms {
            if term.analyzer == "interaction"
                && let Target::Genre { name, axis } = &term.target
                && *axis == Axis::Interaction
            {
                term.target = Target::Vector(interaction_recipe_target(name).ok_or_else(|| {
                    ObjectiveError::GenreResolution {
                        name: name.clone(),
                        detail: "unknown interaction recipe".into(),
                    }
                })?);
            }
        }
        Ok(objective)
    }

    fn prepared_voices(
        &self,
        csp: &ScoreCsp,
        assignment: &Assignment,
    ) -> BTreeMap<String, Pattern<MidiEvent>> {
        let mut voices = csp.realize_voices(assignment);
        for term in &self.objective.terms {
            if voices.contains_key(&term.voice) {
                continue;
            }
            let names = split_voice_expression(&term.voice);
            if names.len() < 2 {
                continue;
            }
            let mut events = Vec::new();
            let mut complete = true;
            for (channel, name) in names.iter().enumerate() {
                let Some(pattern) = voices.get(*name) else {
                    complete = false;
                    break;
                };
                events.extend(
                    pattern
                        .events()
                        .iter()
                        .map(|event| event.with_channel(channel as u8)),
                );
            }
            if complete {
                voices.insert(
                    term.voice.clone(),
                    Pattern::from_events(events, term.voice.clone()),
                );
            }
        }
        voices
    }
}

impl ObjectiveEvaluator for AnalysisSearchObjective<'_> {
    fn name(&self) -> &str {
        &self.objective.name
    }

    fn score(&self, csp: &ScoreCsp, assignment: &Assignment) -> Result<f64, ObjectiveEvalError> {
        let objective = self
            .prepared_objective()
            .map_err(|error| ObjectiveEvalError::Evaluation(error.to_string()))?;
        score(
            &objective,
            self.registry,
            &self.prepared_voices(csp, assignment),
            self.context,
        )
        .map_err(|error| ObjectiveEvalError::Evaluation(error.to_string()))
    }

    fn lower_bound(&self, csp: &ScoreCsp, store: &DomStore) -> Result<f64, ObjectiveEvalError> {
        let objective = self
            .prepared_objective()
            .map_err(|error| ObjectiveEvalError::Evaluation(error.to_string()))?;
        let mut total = 0.0;
        for term in &objective.terms {
            let Some(analyzer) = self.registry.get(&term.analyzer) else {
                return Err(ObjectiveEvalError::Evaluation(format!(
                    "unknown analyzer `{}`",
                    term.analyzer
                )));
            };
            let space = analyzer.space();
            let target = target_vector(term, &space)?;
            let effective_metric = match &term.target {
                Target::Distribution { cov: None, .. } => DistKind::L2,
                _ => term.metric,
            };
            let bound = if target.is_empty()
                || matches!(&term.target, Target::Distribution { cov: Some(_), .. })
            {
                0.0
            } else {
                match term.analyzer.as_str() {
                    "register_centroid" => centroid_bound(
                        csp.template(),
                        store,
                        &term.voice,
                        target.first().copied(),
                        effective_metric,
                    ),
                    "velocity_profile" => velocity_bound(
                        csp.template(),
                        store,
                        &term.voice,
                        target.first().copied(),
                        effective_metric,
                    ),
                    "onset_density" => onset_density_bound(
                        csp.template(),
                        &term.voice,
                        analyzer.as_ref(),
                        &target,
                        effective_metric,
                        self.context,
                    )?,
                    _ => 0.0,
                }
            };
            total += term.weight * bound;
        }
        Ok(total)
    }
}

/// Search-analysis construction failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SearchAnalysisError {
    /// Onset-density shape is invalid.
    #[error("onset-density window size and count must be positive")]
    InvalidDensityWindow,
    /// Base registry construction failed.
    #[error("could not construct analyzer registry: {0}")]
    Registry(String),
}

/// Project a named interaction recipe into the interaction analyzer space.
#[must_use]
pub fn interaction_recipe_target(name: &str) -> Option<Vec<f64>> {
    let recipe = neume_genres::interaction_recipe(name)?;
    let coincidence = match recipe.coincidence {
        Coincidence::Full => 1.0,
        Coincidence::Partial | Coincidence::Free => 0.5,
        Coincidence::Loose => 0.35,
        Coincidence::Minimal => 0.1,
        Coincidence::None => 0.0,
    };
    let complementarity = if recipe.is_interlocked
        || matches!(
            recipe.pitch_alignment,
            PitchAlignment::Complementary
                | PitchAlignment::Interlocking
                | PitchAlignment::ComplementaryAccents
        ) {
        1.0
    } else {
        1.0 - coincidence
    };
    let imitation_lag = if recipe.is_imitative
        || matches!(recipe.pitch_alignment, PitchAlignment::ExactImitation)
        || matches!(recipe.period_relation, PeriodRelation::Delayed)
    {
        recipe.delay_beats.unwrap_or(0.0)
    } else {
        0.0
    };
    let register_overlap = if recipe.has_register_separation {
        0.0
    } else if matches!(recipe.pitch_alignment, PitchAlignment::RegisterOverlap) {
        1.0
    } else {
        0.0
    };
    Some(vec![
        coincidence,
        complementarity,
        imitation_lag,
        register_overlap,
    ])
}

fn split_voice_expression(expression: &str) -> Vec<&str> {
    expression
        .split(['+', ','])
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect()
}

fn normalize(values: &mut [f64]) {
    let total = values.iter().sum::<f64>();
    if total > 0.0 {
        for value in values {
            *value /= total;
        }
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let values = values.collect::<Vec<_>>();
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn regression_slope(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let center_x = (values.len() - 1) as f64 / 2.0;
    let center_y = values.iter().sum::<f64>() / values.len() as f64;
    let numerator = values
        .iter()
        .enumerate()
        .map(|(index, value)| (index as f64 - center_x) * (value - center_y))
        .sum::<f64>();
    let denominator = (0..values.len())
        .map(|index| (index as f64 - center_x).powi(2))
        .sum::<f64>();
    numerator / denominator
}

fn exact_imitation_lag(left: &[MidiEvent], right: &[MidiEvent]) -> Option<i64> {
    if left.is_empty()
        || left.len() != right.len()
        || !left
            .iter()
            .zip(right)
            .all(|(left, right)| left.pitch() == right.pitch())
    {
        return None;
    }
    let lag = right[0].start_tick() - left[0].start_tick();
    left.iter()
        .zip(right)
        .all(|(left, right)| right.start_tick() - left.start_tick() == lag)
        .then_some(lag.abs())
}

fn register_overlap(left: &[MidiEvent], right: &[MidiEvent]) -> f64 {
    let Some((left_min, left_max)) = pitch_range(left) else {
        return 0.0;
    };
    let Some((right_min, right_max)) = pitch_range(right) else {
        return 0.0;
    };
    let overlap = i16::from(left_max.min(right_max)) - i16::from(left_min.max(right_min)) + 1;
    if overlap <= 0 {
        return 0.0;
    }
    let union = i16::from(left_max.max(right_max)) - i16::from(left_min.min(right_min)) + 1;
    f64::from(overlap) / f64::from(union)
}

fn pitch_range(events: &[MidiEvent]) -> Option<(u8, u8)> {
    Some((
        events.iter().map(MidiEvent::pitch).min()?,
        events.iter().map(MidiEvent::pitch).max()?,
    ))
}

fn target_vector(term: &crate::Term, space: &FeatureSpace) -> Result<Vec<f64>, ObjectiveEvalError> {
    match &term.target {
        Target::Vector(values) => Ok(values.clone()),
        Target::Distribution { mean, .. } => Ok(mean.clone()),
        Target::Genre { name, axis } if term.analyzer == "interaction" => {
            interaction_recipe_target(name).ok_or_else(|| {
                ObjectiveEvalError::Evaluation(format!("unknown interaction recipe `{name}`"))
            })
        }
        Target::Genre { name, axis } => project_genre_target(name, *axis, space)
            .map_err(|error| ObjectiveEvalError::Evaluation(error.to_string())),
        Target::Voice(_) => Ok(Vec::new()),
    }
}

fn centroid_bound(
    template: &PatternTemplate,
    store: &DomStore,
    voice_name: &str,
    target: Option<f64>,
    metric: DistKind,
) -> f64 {
    scalar_mean_bound(template, store, voice_name, 0, target, metric)
}

fn velocity_bound(
    template: &PatternTemplate,
    store: &DomStore,
    voice_name: &str,
    target: Option<f64>,
    metric: DistKind,
) -> f64 {
    scalar_mean_bound(template, store, voice_name, 2, target, metric)
}

fn scalar_mean_bound(
    template: &PatternTemplate,
    store: &DomStore,
    voice_name: &str,
    field: usize,
    target: Option<f64>,
    metric: DistKind,
) -> f64 {
    if matches!(
        metric,
        DistKind::Cosine | DistKind::Edit | DistKind::Mahalanobis
    ) {
        return 0.0;
    }
    let Some(target) = target else {
        return 0.0;
    };
    let Some(voice) = template
        .voices
        .iter()
        .find(|voice| voice.name == voice_name)
    else {
        return 0.0;
    };
    if voice.slots.is_empty() {
        return target.abs();
    }
    let mut low = 0.0;
    let mut high = 0.0;
    for slot in &voice.slots {
        let (slot_low, slot_high) = slot_interval(slot.fields[field], store);
        low += f64::from(slot_low);
        high += f64::from(slot_high);
    }
    low /= voice.slots.len() as f64;
    high /= voice.slots.len() as f64;
    interval_distance(low, high, target)
}

fn onset_density_bound(
    template: &PatternTemplate,
    voice_name: &str,
    analyzer: &dyn Analyzer,
    target: &[f64],
    metric: DistKind,
    context: &AnalysisCtx,
) -> Result<f64, ObjectiveEvalError> {
    let Some(voice) = template
        .voices
        .iter()
        .find(|voice| voice.name == voice_name)
    else {
        return Ok(0.0);
    };
    let pattern = Pattern::from_events(
        voice.slots.iter().map(|slot| {
            MidiEvent::new(slot.tick, 1, 60, 64, voice.channel)
                .expect("fixed analysis witness is valid MIDI")
        }),
        voice_name,
    );
    let values = analyzer.analyze(&pattern, context).values;
    let metric = concrete_metric(metric, analyzer.space().metric.kind)?;
    distance(metric, &values, target)
        .map_err(|error| ObjectiveEvalError::Evaluation(error.to_string()))
}

fn concrete_metric(metric: DistKind, declared: MetricKind) -> Result<DistKind, ObjectiveEvalError> {
    if metric != DistKind::FromSpace {
        return Ok(metric);
    }
    match declared {
        MetricKind::L1 => Ok(DistKind::L1),
        MetricKind::L2 => Ok(DistKind::L2),
        MetricKind::LInfty => Ok(DistKind::LInfty),
        MetricKind::Edit => Ok(DistKind::Edit),
        kind => Err(ObjectiveEvalError::Evaluation(format!(
            "feature-space metric {kind:?} cannot be interpreted"
        ))),
    }
}

fn slot_interval(value: SlotValue, store: &DomStore) -> (u16, u16) {
    match value {
        SlotValue::Fixed(value) => (value, value),
        SlotValue::Var(var) => (
            store.domain(var).min().unwrap_or_default(),
            store.domain(var).max().unwrap_or_default(),
        ),
    }
}

fn interval_distance(low: f64, high: f64, target: f64) -> f64 {
    if target < low {
        low - target
    } else if target > high {
        target - high
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use neume_core::{HarmonicContext, PPQ, RhythmicContext, Ticks};
    use neume_solve::{
        FieldKind, Optimality, Optimizer, Slot, VarId, VarSpec, VoiceTemplate, optimize,
    };
    use proptest::prelude::*;

    use super::*;
    use crate::{Term, distance};

    fn note(tick: i64, pitch: u8, velocity: u8, channel: u8) -> MidiEvent {
        MidiEvent::new(tick, 120, pitch, velocity, channel).unwrap()
    }

    fn assert_close(left: f64, right: f64) {
        assert!((left - right).abs() < 1.0e-12, "{left} != {right}");
    }

    #[test]
    fn objective_extractors_have_pinned_event_derived_values() {
        let ctx = AnalysisCtx::standard();
        let melody = Pattern::from_events(
            [
                note(0, 60, 60, 0),
                note(480, 64, 80, 0),
                note(960, 62, 100, 0),
                note(1_440, 62, 80, 0),
            ],
            "melody",
        );
        let histogram = IntervalHistogram.analyze(&melody, &ctx);
        assert_close(histogram.values[16], 1.0 / 3.0);
        assert_close(histogram.values[10], 1.0 / 3.0);
        assert_close(histogram.values[12], 1.0 / 3.0);
        assert_eq!(
            ContourRuns.analyze(&melody, &ctx).values,
            vec![1.0, 1.0, 1.0]
        );
        assert_eq!(
            OnsetDensity::new(960, 2)
                .unwrap()
                .analyze(&melody, &ctx)
                .values,
            vec![2.0, 2.0]
        );
        assert_eq!(RegisterCentroid.analyze(&melody, &ctx).values, vec![62.0]);
        let velocity = VelocityProfile.analyze(&melody, &ctx);
        assert_close(velocity.values[0], 80.0);
        assert!((velocity.values[1] - 14.142_135_623_730_951).abs() < 1.0e-12);
        assert_close(velocity.values[2], 8.0);
    }

    #[test]
    fn objective_hocket_recipe_is_zero_only_for_hocket_pair() {
        let ctx = AnalysisCtx::standard();
        let hocket = Pattern::from_events(
            [
                note(0, 48, 80, 0),
                note(960, 50, 80, 0),
                note(480, 72, 80, 1),
                note(1_440, 74, 80, 1),
            ],
            "hocket",
        );
        let unison = Pattern::from_events(
            [
                note(0, 60, 80, 0),
                note(480, 62, 80, 0),
                note(0, 60, 80, 1),
                note(480, 62, 80, 1),
            ],
            "unison",
        );
        let target = interaction_recipe_target("hocket").unwrap();
        let hocket_features = Interaction.analyze(&hocket, &ctx).values;
        let unison_features = Interaction.analyze(&unison, &ctx).values;
        assert_close(
            distance(DistKind::L1, &hocket_features, &target).unwrap(),
            0.0,
        );
        assert!(distance(DistKind::L1, &unison_features, &target).unwrap() > 0.0);
    }

    struct Chromatic;

    impl HarmonicContext for Chromatic {
        fn name(&self) -> &'static str {
            "chromatic"
        }

        fn pitch_classes_at(&self, _tick: Ticks) -> Vec<u8> {
            (0..12).collect()
        }

        fn root_at(&self, _tick: Ticks) -> u8 {
            0
        }
    }

    struct Flat;

    impl RhythmicContext for Flat {
        fn name(&self) -> &'static str {
            "flat"
        }

        fn strong_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn weak_positions(&self, _start_tick: Ticks, _end_tick: Ticks) -> Vec<Ticks> {
            Vec::new()
        }

        fn metric_weight(&self, _tick: Ticks) -> f64 {
            1.0
        }
    }

    fn bounded_problem() -> ScoreCsp {
        ScoreCsp::from_template(
            &PatternTemplate::new(
                "bounded",
                vec![VoiceTemplate::new(
                    "alto",
                    vec![
                        Slot::new(
                            0,
                            SlotValue::Var(VarId(0)),
                            SlotValue::Fixed(0),
                            SlotValue::Var(VarId(2)),
                        ),
                        Slot::new(
                            PPQ,
                            SlotValue::Var(VarId(1)),
                            SlotValue::Fixed(0),
                            SlotValue::Var(VarId(3)),
                        ),
                    ],
                )],
                vec![
                    VarSpec::new(VarId(0), FieldKind::Pitch, [60, 64]),
                    VarSpec::new(VarId(1), FieldKind::Pitch, [64, 68]),
                    VarSpec::new(VarId(2), FieldKind::Velocity, [60, 80]),
                    VarSpec::new(VarId(3), FieldKind::Velocity, [80, 100]),
                ],
                vec![120],
            ),
            &Chromatic,
            &Flat,
        )
        .unwrap()
    }

    #[test]
    fn objective_shared_genre_target_optimizes_a_fixed_hocket_pair() {
        let csp = ScoreCsp::from_template(
            &PatternTemplate::new(
                "hocket",
                vec![
                    VoiceTemplate::new(
                        "alto",
                        vec![
                            Slot::new(
                                0,
                                SlotValue::Fixed(48),
                                SlotValue::Fixed(0),
                                SlotValue::Fixed(80),
                            ),
                            Slot::new(
                                960,
                                SlotValue::Fixed(50),
                                SlotValue::Fixed(0),
                                SlotValue::Fixed(80),
                            ),
                        ],
                    ),
                    VoiceTemplate::new(
                        "tenor",
                        vec![
                            Slot::new(
                                480,
                                SlotValue::Fixed(72),
                                SlotValue::Fixed(0),
                                SlotValue::Fixed(80),
                            ),
                            Slot::new(
                                1_440,
                                SlotValue::Fixed(74),
                                SlotValue::Fixed(0),
                                SlotValue::Fixed(80),
                            ),
                        ],
                    ),
                ],
                Vec::new(),
                vec![120],
            ),
            &Chromatic,
            &Flat,
        )
        .unwrap();
        let ctx = AnalysisCtx::standard();
        let registry = search_analyzer_registry(&ctx, OnsetDensity::new(PPQ, 2).unwrap()).unwrap();
        let objective = Objective::new(
            "hocket",
            vec![
                Term::new(
                    "alto+tenor",
                    "interaction",
                    Target::Genre {
                        name: "hocket".into(),
                        axis: Axis::Interaction,
                    },
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let evaluator = AnalysisSearchObjective::new(&objective, &registry, &ctx);
        let result = optimize(&csp, &evaluator, &Optimizer::BranchAndBound).unwrap();
        assert_close(result.value, 0.0);
        assert_eq!(result.optimality, Optimality::Proved);
    }

    #[test]
    fn objective_interval_bounds_are_admissible_and_branching_is_exact() {
        let csp = bounded_problem();
        let ctx = AnalysisCtx::standard();
        let density = OnsetDensity::new(PPQ, 2).unwrap();
        let registry = search_analyzer_registry(&ctx, density).unwrap();
        let objective = Objective::new(
            "register and dynamics",
            vec![
                Term::new(
                    "alto",
                    "register_centroid",
                    Target::Vector(vec![70.0]),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
                Term::new(
                    "alto",
                    "velocity_profile",
                    Target::Vector(vec![110.0, 0.0, 0.0]),
                    DistKind::L1,
                    0.5,
                )
                .unwrap(),
                Term::new(
                    "alto",
                    "onset_density",
                    Target::Vector(vec![2.0, 0.0]),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let evaluator = AnalysisSearchObjective::new(&objective, &registry, &ctx);
        let bound = evaluator.lower_bound(&csp, csp.domains()).unwrap();
        assert!(bound > 0.0);
        for assignment in csp.enumerate_solutions(usize::MAX) {
            assert!(bound <= evaluator.score(&csp, &assignment).unwrap());
        }
        let expected = csp
            .enumerate_solutions(usize::MAX)
            .into_iter()
            .map(|assignment| {
                let value = evaluator.score(&csp, &assignment).unwrap();
                (assignment, value)
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .unwrap();
        let result = optimize(&csp, &evaluator, &Optimizer::BranchAndBound).unwrap();
        assert_eq!(result.optimality, Optimality::Proved);
        assert_close(result.value, expected.1);
    }

    proptest! {
        #[test]
        fn objective_interval_bounds_remain_admissible_for_all_small_completions(
            register_target in 48.0_f64..84.0,
            velocity_target in 40.0_f64..127.0,
            first_window_target in 0.0_f64..3.0,
            second_window_target in 0.0_f64..3.0,
        ) {
            let csp = bounded_problem();
            let ctx = AnalysisCtx::standard();
            let registry =
                search_analyzer_registry(&ctx, OnsetDensity::new(PPQ, 2).unwrap()).unwrap();
            let objective = Objective::new(
                "bound law",
                vec![
                    Term::new(
                        "alto",
                        "register_centroid",
                        Target::Vector(vec![register_target]),
                        DistKind::L2,
                        1.0,
                    )
                    .unwrap(),
                    Term::new(
                        "alto",
                        "velocity_profile",
                        Target::Vector(vec![velocity_target, 0.0, 0.0]),
                        DistKind::LInfty,
                        0.75,
                    )
                    .unwrap(),
                    Term::new(
                        "alto",
                        "onset_density",
                        Target::Vector(vec![first_window_target, second_window_target]),
                        DistKind::L1,
                        0.5,
                    )
                    .unwrap(),
                ],
            )
            .unwrap();
            let evaluator = AnalysisSearchObjective::new(&objective, &registry, &ctx);
            let bound = evaluator.lower_bound(&csp, csp.domains()).unwrap();
            for assignment in csp.enumerate_solutions(usize::MAX) {
                let score = evaluator.score(&csp, &assignment).unwrap();
                prop_assert!(
                    bound <= score + 1.0e-12,
                    "lower bound {bound} exceeded completion score {score}"
                );
            }
        }
    }
}
