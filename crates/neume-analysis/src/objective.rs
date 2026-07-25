//! Declarative, serializable fitness objectives.
//!
//! Each [`Term`] names its candidate `voice` explicitly. This avoids the
//! otherwise ambiguous "analyze a voice" step and makes objectives over
//! multi-voice schedules stable under map insertion or lexical ordering.

use std::collections::BTreeMap;

use neume_core::{MidiEvent, Pattern};
use neume_features::{AccentDiscipline, MetricKind, Parameters};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{AnalysisCtx, AnalyzerRegistry, Axis, FeatureSpace};

/// Current on-disk objective schema version.
pub const CURRENT_OBJECTIVE_VERSION: u32 = 1;

const NUMERIC_TOLERANCE: f64 = 1.0e-10;

const fn default_objective_version() -> u32 {
    CURRENT_OBJECTIVE_VERSION
}

/// A named, versioned weighted sum of feature-space distances.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Objective {
    /// Data schema version.
    #[serde(default = "default_objective_version")]
    pub version: u32,
    /// Human-readable objective name.
    pub name: String,
    /// Weighted feature targets.
    pub terms: Vec<Term>,
}

impl Objective {
    /// Construct and validate an objective at the current schema version.
    pub fn new(name: impl Into<String>, terms: Vec<Term>) -> Result<Self, ObjectiveError> {
        let objective = Self {
            version: CURRENT_OBJECTIVE_VERSION,
            name: name.into(),
            terms,
        };
        objective.validate()?;
        Ok(objective)
    }

    /// Validate all context-independent objective invariants.
    pub fn validate(&self) -> Result<(), ObjectiveError> {
        if self.version != CURRENT_OBJECTIVE_VERSION {
            return Err(ObjectiveError::UnsupportedVersion {
                found: self.version,
                supported: CURRENT_OBJECTIVE_VERSION,
            });
        }
        if self.name.trim().is_empty() {
            return Err(ObjectiveError::EmptyObjectiveName);
        }
        if self.terms.is_empty() {
            return Err(ObjectiveError::EmptyObjective);
        }
        for (index, term) in self.terms.iter().enumerate() {
            term.validate(index)?;
        }
        Ok(())
    }
}

/// One weighted analyzer target applied to one explicit candidate voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Term {
    /// Candidate voice analyzed on the left side of the distance.
    pub voice: String,
    /// Analyzer name in [`AnalyzerRegistry`].
    pub analyzer: String,
    /// Desired point, distribution, reference voice, or genre descriptor.
    pub target: Target,
    /// Distance interpretation.
    pub metric: DistKind,
    /// Finite non-negative multiplier.
    pub weight: f64,
}

impl Term {
    /// Construct a checked objective term.
    pub fn new(
        voice: impl Into<String>,
        analyzer: impl Into<String>,
        target: Target,
        metric: DistKind,
        weight: f64,
    ) -> Result<Self, ObjectiveError> {
        let term = Self {
            voice: voice.into(),
            analyzer: analyzer.into(),
            target,
            metric,
            weight,
        };
        term.validate(0)?;
        Ok(term)
    }

    fn validate(&self, term: usize) -> Result<(), ObjectiveError> {
        if self.voice.trim().is_empty() {
            return Err(ObjectiveError::EmptyCandidateVoice { term });
        }
        if self.analyzer.trim().is_empty() {
            return Err(ObjectiveError::EmptyAnalyzer { term });
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err(ObjectiveError::InvalidWeight {
                term,
                weight: self.weight,
            });
        }
        match &self.target {
            Target::Vector(values) => validate_finite_vector(values, "target vector")?,
            Target::Distribution { mean, cov } => {
                validate_finite_vector(mean, "distribution mean")?;
                if let Some(covariance) = cov {
                    validate_covariance(covariance, mean.len())?;
                }
            }
            Target::Voice(name) if name.trim().is_empty() => {
                return Err(ObjectiveError::EmptyReferenceVoice { term });
            }
            Target::Genre { name, .. } if name.trim().is_empty() => {
                return Err(ObjectiveError::EmptyGenreName { term });
            }
            Target::Voice(_) | Target::Genre { .. } => {}
        }
        Ok(())
    }
}

/// A declarative target in an analyzer feature space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Literal feature vector.
    Vector(Vec<f64>),
    /// Distribution center and optional covariance matrix.
    Distribution {
        /// Distribution mean.
        mean: Vec<f64>,
        /// Symmetric positive-semidefinite covariance.
        cov: Option<Vec<Vec<f64>>>,
    },
    /// Analyze this named voice with the term's analyzer.
    Voice(String),
    /// Project a registered genre's descriptive axis features.
    Genre {
        /// Registered genre name.
        name: String,
        /// Axis that must agree with the analyzer's declared space.
        axis: Axis,
    },
}

/// Distance used to compare analyzed and target vectors.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistKind {
    /// Use the analyzer feature space's declared metric.
    FromSpace,
    /// Manhattan distance.
    L1,
    /// Euclidean distance.
    L2,
    /// Chebyshev distance.
    LInfty,
    /// Angular cosine distance in radians.
    ///
    /// Angular distance, rather than `1 - cosine_similarity`, is used because
    /// it satisfies the triangle inequality. It is a pseudometric on vectors:
    /// positive scalar multiples have distance zero.
    Cosine,
    /// Levenshtein distance over scalar coordinates.
    Edit,
    /// Mahalanobis distance; without a covariance this is identity-covariance
    /// L2.
    Mahalanobis,
}

/// Checked objective-scoring failure.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum ObjectiveError {
    /// The serialized schema version is unsupported.
    #[error("objective schema version {found} is unsupported; expected {supported}")]
    UnsupportedVersion {
        /// Version found in the objective.
        found: u32,
        /// Version this build interprets.
        supported: u32,
    },
    /// Objective names are stable data identifiers and cannot be empty.
    #[error("objective name cannot be empty")]
    EmptyObjectiveName,
    /// An objective with no terms carries no optimization information.
    #[error("objective must contain at least one term")]
    EmptyObjective,
    /// Candidate voice name is missing.
    #[error("objective term {term} has an empty candidate voice")]
    EmptyCandidateVoice {
        /// Term index.
        term: usize,
    },
    /// Analyzer name is missing.
    #[error("objective term {term} has an empty analyzer name")]
    EmptyAnalyzer {
        /// Term index.
        term: usize,
    },
    /// Reference voice name is missing.
    #[error("objective term {term} has an empty reference voice")]
    EmptyReferenceVoice {
        /// Term index.
        term: usize,
    },
    /// Genre name is missing.
    #[error("objective term {term} has an empty genre name")]
    EmptyGenreName {
        /// Term index.
        term: usize,
    },
    /// Weights must be finite and non-negative.
    #[error("objective term {term} has invalid weight {weight}")]
    InvalidWeight {
        /// Term index.
        term: usize,
        /// Invalid weight.
        weight: f64,
    },
    /// A named analyzer is absent.
    #[error("objective term {term} names unknown analyzer `{name}`")]
    UnknownAnalyzer {
        /// Term index.
        term: usize,
        /// Missing registry name.
        name: String,
    },
    /// Candidate voice is absent.
    #[error("objective term {term} names missing candidate voice `{name}`")]
    MissingCandidateVoice {
        /// Term index.
        term: usize,
        /// Missing voice.
        name: String,
    },
    /// Reference voice is absent.
    #[error("objective term {term} names missing reference voice `{name}`")]
    MissingReferenceVoice {
        /// Term index.
        term: usize,
        /// Missing voice.
        name: String,
    },
    /// Genre is absent or its refinement closure is invalid.
    #[error("genre target `{name}` could not be resolved: {detail}")]
    GenreResolution {
        /// Requested genre.
        name: String,
        /// Lookup or composition diagnostic.
        detail: String,
    },
    /// Requested genre axis is not populated.
    #[error("genre `{genre}` has no `{axis:?}` target data")]
    MissingGenreAxis {
        /// Genre name.
        genre: String,
        /// Missing axis.
        axis: Axis,
    },
    /// Analyzer and target axes disagree.
    #[error(
        "genre target axis {target_axis:?} does not match analyzer `{analyzer}` axis {analyzer_axis:?}"
    )]
    AxisMismatch {
        /// Analyzer name.
        analyzer: String,
        /// Analyzer-declared axis.
        analyzer_axis: Axis,
        /// Target-requested axis.
        target_axis: Axis,
    },
    /// No semantics-preserving projection exists for this analyzer/axis pair.
    #[error("genre axis {axis:?} has no projection for analyzer `{analyzer}`")]
    GenreProjectionUnavailable {
        /// Analyzer name.
        analyzer: String,
        /// Requested axis.
        axis: Axis,
    },
    /// Feature vectors have incompatible dimensions.
    #[error("feature dimension mismatch: left has {left}, right has {right}")]
    DimensionMismatch {
        /// Left vector size.
        left: usize,
        /// Right vector size.
        right: usize,
    },
    /// Analyzer violated its declared feature-space contract.
    #[error(
        "analyzer `{analyzer}` returned space `{actual_space}`/{actual_dims} dimensions; expected `{expected_space}`/{expected_dims}"
    )]
    AnalyzerContract {
        /// Analyzer registry name.
        analyzer: String,
        /// Declared space.
        expected_space: String,
        /// Declared dimensions.
        expected_dims: usize,
        /// Returned space.
        actual_space: String,
        /// Returned dimensions.
        actual_dims: usize,
    },
    /// A coordinate was NaN or infinite.
    #[error("{what} contains a non-finite coordinate at index {index}")]
    NonFiniteCoordinate {
        /// Value source.
        what: &'static str,
        /// Coordinate index.
        index: usize,
    },
    /// Feature-space metric cannot be interpreted numerically.
    #[error("feature space metric {kind:?} has no built-in distance interpretation")]
    UnsupportedSpaceMetric {
        /// Uninterpretable declared metric.
        kind: MetricKind,
    },
    /// Covariance shape is not square and dimension-matched.
    #[error(
        "covariance shape is invalid: expected {expected}x{expected}, got row lengths {rows:?}"
    )]
    InvalidCovarianceShape {
        /// Expected dimension.
        expected: usize,
        /// Actual row lengths.
        rows: Vec<usize>,
    },
    /// Covariance is not symmetric.
    #[error("covariance is not symmetric at ({row}, {column})")]
    CovarianceNotSymmetric {
        /// Row index.
        row: usize,
        /// Column index.
        column: usize,
    },
    /// Covariance cannot be treated as positive semidefinite.
    #[error("covariance is not positive semidefinite")]
    CovarianceNotPositiveSemidefinite,
    /// Weighted accumulation overflowed to a non-finite result.
    #[error("objective score became non-finite at term {term}")]
    NonFiniteScore {
        /// Term index.
        term: usize,
    },
    /// Distance arithmetic overflowed despite finite inputs.
    #[error("{kind:?} distance became non-finite")]
    NonFiniteDistance {
        /// Distance being evaluated.
        kind: DistKind,
    },
}

/// Interpret a declarative objective as a deterministic scalar score.
pub fn score(
    objective: &Objective,
    registry: &AnalyzerRegistry,
    voices: &BTreeMap<String, Pattern<MidiEvent>>,
    context: &AnalysisCtx,
) -> Result<f64, ObjectiveError> {
    objective.validate()?;
    let mut total = 0.0;
    for (term_index, term) in objective.terms.iter().enumerate() {
        let analyzer =
            registry
                .get(&term.analyzer)
                .ok_or_else(|| ObjectiveError::UnknownAnalyzer {
                    term: term_index,
                    name: term.analyzer.clone(),
                })?;
        let space = analyzer.space();
        let candidate =
            voices
                .get(&term.voice)
                .ok_or_else(|| ObjectiveError::MissingCandidateVoice {
                    term: term_index,
                    name: term.voice.clone(),
                })?;
        let candidate_features = analyzer.analyze(candidate, context);
        validate_analysis(&term.analyzer, &space, &candidate_features)?;

        let (target, covariance, requested_metric) = match &term.target {
            Target::Vector(values) => (values.clone(), None, term.metric),
            Target::Distribution { mean, cov } => (
                mean.clone(),
                cov.as_deref(),
                if cov.is_some() {
                    DistKind::Mahalanobis
                } else {
                    DistKind::L2
                },
            ),
            Target::Voice(name) => {
                let reference =
                    voices
                        .get(name)
                        .ok_or_else(|| ObjectiveError::MissingReferenceVoice {
                            term: term_index,
                            name: name.clone(),
                        })?;
                let target = analyzer.analyze(reference, context);
                validate_analysis(&term.analyzer, &space, &target)?;
                (target.values, None, term.metric)
            }
            Target::Genre { name, axis } => (
                project_genre_target(name, *axis, &space)?,
                None,
                term.metric,
            ),
        };
        let metric = resolve_metric(requested_metric, &space)?;
        let term_distance = if let Some(covariance) = covariance {
            mahalanobis_distance(&candidate_features.values, &target, covariance)?
        } else {
            distance(metric, &candidate_features.values, &target)?
        };
        total += term.weight * term_distance;
        if !total.is_finite() {
            return Err(ObjectiveError::NonFiniteScore { term: term_index });
        }
    }
    Ok(total)
}

fn validate_analysis(
    analyzer: &str,
    space: &FeatureSpace,
    feature: &crate::FeatureVec,
) -> Result<(), ObjectiveError> {
    if feature.space != space.name || feature.values.len() != space.dims {
        return Err(ObjectiveError::AnalyzerContract {
            analyzer: analyzer.to_owned(),
            expected_space: space.name.clone(),
            expected_dims: space.dims,
            actual_space: feature.space.clone(),
            actual_dims: feature.values.len(),
        });
    }
    validate_finite_vector(&feature.values, "analyzer output")
}

fn resolve_metric(kind: DistKind, space: &FeatureSpace) -> Result<DistKind, ObjectiveError> {
    if kind != DistKind::FromSpace {
        return Ok(kind);
    }
    match space.metric.kind {
        MetricKind::L1 => Ok(DistKind::L1),
        MetricKind::L2 => Ok(DistKind::L2),
        MetricKind::LInfty => Ok(DistKind::LInfty),
        MetricKind::Edit => Ok(DistKind::Edit),
        kind => Err(ObjectiveError::UnsupportedSpaceMetric { kind }),
    }
}

/// Compute a checked distance between equal-dimensional finite vectors.
pub fn distance(kind: DistKind, left: &[f64], right: &[f64]) -> Result<f64, ObjectiveError> {
    if left.len() != right.len() {
        return Err(ObjectiveError::DimensionMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    validate_finite_vector(left, "left vector")?;
    validate_finite_vector(right, "right vector")?;
    let result = match kind {
        DistKind::FromSpace => Err(ObjectiveError::UnsupportedSpaceMetric {
            kind: MetricKind::Free,
        }),
        DistKind::L1 => Ok(left.iter().zip(right).map(|(a, b)| (a - b).abs()).sum()),
        DistKind::L2 | DistKind::Mahalanobis => Ok(left
            .iter()
            .zip(right)
            .fold(0.0_f64, |norm, (a, b)| norm.hypot(a - b))),
        DistKind::LInfty => Ok(left
            .iter()
            .zip(right)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)),
        DistKind::Cosine => Ok(angular_cosine_distance(left, right)),
        DistKind::Edit => Ok(levenshtein(left, right) as f64),
    }?;
    if result.is_finite() {
        Ok(result)
    } else {
        Err(ObjectiveError::NonFiniteDistance { kind })
    }
}

fn angular_cosine_distance(left: &[f64], right: &[f64]) -> f64 {
    if left
        .iter()
        .zip(right)
        .all(|(left, right)| canonical_float_bits(*left) == canonical_float_bits(*right))
    {
        return 0.0;
    }
    let left_scale = left.iter().map(|value| value.abs()).fold(0.0, f64::max);
    let right_scale = right.iter().map(|value| value.abs()).fold(0.0, f64::max);
    if left_scale == 0.0 && right_scale == 0.0 {
        return 0.0;
    }
    if left_scale == 0.0 || right_scale == 0.0 {
        return std::f64::consts::FRAC_PI_2;
    }
    let scaled_left = left.iter().map(|value| value / left_scale);
    let scaled_right = right.iter().map(|value| value / right_scale);
    let pairs = scaled_left.zip(scaled_right).collect::<Vec<_>>();
    let left_norm = pairs
        .iter()
        .map(|(left, _)| left * left)
        .sum::<f64>()
        .sqrt();
    let right_norm = pairs
        .iter()
        .map(|(_, right)| right * right)
        .sum::<f64>()
        .sqrt();
    let dot = pairs.iter().map(|(left, right)| left * right).sum::<f64>();
    (dot / (left_norm * right_norm)).clamp(-1.0, 1.0).acos()
}

fn levenshtein(left: &[f64], right: &[f64]) -> usize {
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    let mut current = vec![0; right.len() + 1];
    for (left_index, left_value) in left.iter().enumerate() {
        current[0] = left_index + 1;
        for (right_index, right_value) in right.iter().enumerate() {
            let substitution = usize::from(
                canonical_float_bits(*left_value) != canonical_float_bits(*right_value),
            );
            current[right_index + 1] = (previous[right_index + 1] + 1)
                .min(current[right_index] + 1)
                .min(previous[right_index] + substitution);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

fn canonical_float_bits(value: f64) -> u64 {
    let bits = value.to_bits();
    if bits << 1 == 0 { 0 } else { bits }
}

/// Compute Mahalanobis distance with checked, numerically regularized
/// covariance factorization.
///
/// Positive-semidefinite singular matrices receive a deterministic diagonal
/// ridge no larger than `1e-8` of their scale. Indefinite matrices are
/// rejected rather than silently inverted.
pub fn mahalanobis_distance(
    point: &[f64],
    mean: &[f64],
    covariance: &[Vec<f64>],
) -> Result<f64, ObjectiveError> {
    if point.len() != mean.len() {
        return Err(ObjectiveError::DimensionMismatch {
            left: point.len(),
            right: mean.len(),
        });
    }
    validate_finite_vector(point, "Mahalanobis point")?;
    validate_finite_vector(mean, "Mahalanobis mean")?;
    validate_covariance(covariance, point.len())?;
    if point.is_empty() {
        return Ok(0.0);
    }
    let scale = covariance
        .iter()
        .enumerate()
        .map(|(index, row)| row[index].abs())
        .fold(1.0, f64::max);
    let factor = [0.0, 1.0e-12, 1.0e-10, 1.0e-8]
        .into_iter()
        .find_map(|relative| cholesky(covariance, relative * scale))
        .ok_or(ObjectiveError::CovarianceNotPositiveSemidefinite)?;
    let difference = point
        .iter()
        .zip(mean)
        .map(|(value, center)| value - center)
        .collect::<Vec<_>>();
    validate_finite_vector(&difference, "Mahalanobis difference")?;
    let mut solved = vec![0.0; difference.len()];
    for row in 0..factor.len() {
        let preceding = (0..row)
            .map(|column| factor[row][column] * solved[column])
            .sum::<f64>();
        solved[row] = (difference[row] - preceding) / factor[row][row];
    }
    let result = solved.iter().map(|value| value * value).sum::<f64>().sqrt();
    if result.is_finite() {
        Ok(result)
    } else {
        Err(ObjectiveError::NonFiniteDistance {
            kind: DistKind::Mahalanobis,
        })
    }
}

fn cholesky(matrix: &[Vec<f64>], ridge: f64) -> Option<Vec<Vec<f64>>> {
    let dimension = matrix.len();
    let mut factor = vec![vec![0.0; dimension]; dimension];
    for row in 0..dimension {
        for column in 0..=row {
            let prior = (0..column)
                .map(|index| factor[row][index] * factor[column][index])
                .sum::<f64>();
            let value = matrix[row][column] + if row == column { ridge } else { 0.0 } - prior;
            if row == column {
                if value <= 0.0 || !value.is_finite() {
                    return None;
                }
                factor[row][column] = value.sqrt();
            } else {
                factor[row][column] = value / factor[column][column];
            }
        }
    }
    Some(factor)
}

fn validate_finite_vector(values: &[f64], what: &'static str) -> Result<(), ObjectiveError> {
    if let Some(index) = values.iter().position(|value| !value.is_finite()) {
        Err(ObjectiveError::NonFiniteCoordinate { what, index })
    } else {
        Ok(())
    }
}

fn validate_covariance(covariance: &[Vec<f64>], dimension: usize) -> Result<(), ObjectiveError> {
    let rows = covariance.iter().map(Vec::len).collect::<Vec<_>>();
    if covariance.len() != dimension || rows.iter().any(|length| *length != dimension) {
        return Err(ObjectiveError::InvalidCovarianceShape {
            expected: dimension,
            rows,
        });
    }
    for (row, values) in covariance.iter().enumerate() {
        validate_finite_vector(values, "covariance")?;
        for (column, other_row) in covariance.iter().enumerate().take(row) {
            let scale = covariance[row][column]
                .abs()
                .max(other_row[row].abs())
                .max(1.0);
            if (covariance[row][column] - other_row[row]).abs() > NUMERIC_TOLERANCE * scale {
                return Err(ObjectiveError::CovarianceNotSymmetric { row, column });
            }
        }
    }
    if dimension > 0 {
        let scale = covariance
            .iter()
            .enumerate()
            .map(|(index, row)| row[index].abs())
            .fold(1.0, f64::max);
        if [0.0, 1.0e-12, 1.0e-10, 1.0e-8]
            .into_iter()
            .all(|relative| cholesky(covariance, relative * scale).is_none())
        {
            return Err(ObjectiveError::CovarianceNotPositiveSemidefinite);
        }
    }
    Ok(())
}

/// Resolve and project one genre axis into an analyzer's feature space.
///
/// Explicit `analysis.<analyzer>` or `<axis>.<analyzer>` arrays in the
/// genre's parameter bindings take precedence. Built-in analyzer projections
/// then consume typed feature fields rather than genre-name branches.
pub fn project_genre_target(
    name: &str,
    axis: Axis,
    space: &FeatureSpace,
) -> Result<Vec<f64>, ObjectiveError> {
    if axis != space.axis {
        return Err(ObjectiveError::AxisMismatch {
            analyzer: space.name.clone(),
            analyzer_axis: space.axis,
            target_axis: axis,
        });
    }
    let genre = neume_genres::compose_genres(&[name], Some(name), None).map_err(|error| {
        ObjectiveError::GenreResolution {
            name: name.to_owned(),
            detail: error.to_string(),
        }
    })?;
    let axis_name = axis_name(axis);
    for key in [
        format!("analysis.{}", space.name),
        format!("{axis_name}.{}", space.name),
    ] {
        if let Some(vector) = genre.parameter_bindings.get(&key).and_then(json_vector) {
            return Ok(vector);
        }
    }
    let parameters =
        axis_parameters(&genre, axis).ok_or_else(|| ObjectiveError::MissingGenreAxis {
            genre: name.to_owned(),
            axis,
        })?;
    if let Some(vector) = parameters.get(&space.name).and_then(json_vector) {
        return Ok(vector);
    }

    match (space.name.as_str(), axis) {
        ("pc_histogram", Axis::Pitch) => {
            let pitch = genre
                .pitch
                .as_ref()
                .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                    genre: name.to_owned(),
                    axis,
                })?;
            let modulus = pitch
                .pc_modulus
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| ObjectiveError::GenreProjectionUnavailable {
                    analyzer: space.name.clone(),
                    axis,
                })?;
            require_projection_dims(space.dims, modulus)?;
            Ok(vec![
                if pitch.has_pitch_content { 1.0 } else { 0.0 };
                space.dims
            ])
        }
        ("ic_vector", Axis::Pitch) => {
            let pitch = genre
                .pitch
                .as_ref()
                .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                    genre: name.to_owned(),
                    axis,
                })?;
            let modulus = pitch
                .pc_modulus
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| ObjectiveError::GenreProjectionUnavailable {
                    analyzer: space.name.clone(),
                    axis,
                })?;
            require_projection_dims(space.dims, modulus / 2 + 1)?;
            Ok(vec![
                if pitch.has_pitch_content { 1.0 } else { 0.0 };
                space.dims
            ])
        }
        ("syncopation", Axis::Rhythm) => {
            let rhythm = genre
                .rhythm
                .as_ref()
                .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                    genre: name.to_owned(),
                    axis,
                })?;
            require_projection_dims(space.dims, 1)?;
            Ok(vec![
                if matches!(rhythm.accent_discipline, AccentDiscipline::Syncopated) {
                    1.0
                } else {
                    0.0
                },
            ])
        }
        ("density", Axis::Rhythm) => {
            let rhythm = genre
                .rhythm
                .as_ref()
                .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                    genre: name.to_owned(),
                    axis,
                })?;
            require_projection_dims(space.dims, 1)?;
            Ok(vec![
                rhythm
                    .cycle_length
                    .unwrap_or_else(|| rhythm.grouping.iter().sum::<i64>())
                    .max(0) as f64,
            ])
        }
        ("contour", Axis::Motif) => {
            let motif = genre
                .motif
                .as_ref()
                .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                    genre: name.to_owned(),
                    axis,
                })?;
            require_projection_dims(space.dims, 3)?;
            if motif.has_pitch_content {
                Ok(vec![0.5, 0.0, 0.5])
            } else {
                Ok(vec![0.0, 1.0, 0.0])
            }
        }
        ("voice_leading_smoothness", Axis::Interaction) => {
            let interaction =
                genre
                    .interaction
                    .as_ref()
                    .ok_or_else(|| ObjectiveError::MissingGenreAxis {
                        genre: name.to_owned(),
                        axis,
                    })?;
            require_projection_dims(space.dims, 1)?;
            Ok(vec![
                interaction
                    .interval_semitones
                    .map_or(0.0, |interval| f64::from(interval.abs())),
            ])
        }
        _ => Err(ObjectiveError::GenreProjectionUnavailable {
            analyzer: space.name.clone(),
            axis,
        }),
    }
}

fn require_projection_dims(actual: usize, expected: usize) -> Result<(), ObjectiveError> {
    if actual == expected {
        Ok(())
    } else {
        Err(ObjectiveError::DimensionMismatch {
            left: actual,
            right: expected,
        })
    }
}

fn json_vector(value: &serde_json::Value) -> Option<Vec<f64>> {
    value
        .as_array()?
        .iter()
        .map(serde_json::Value::as_f64)
        .collect()
}

fn axis_parameters(genre: &neume_genres::Genre, axis: Axis) -> Option<&Parameters> {
    match axis {
        Axis::Pitch => genre.pitch.as_ref().map(|features| &features.parameters),
        Axis::Rhythm => genre.rhythm.as_ref().map(|features| &features.parameters),
        Axis::Groove => genre.groove.as_ref().map(|features| &features.parameters),
        Axis::Motif => genre.motif.as_ref().map(|features| &features.parameters),
        Axis::Form => genre.form.as_ref().map(|features| &features.parameters),
        Axis::Control => genre.control.as_ref().map(|features| &features.parameters),
        Axis::Space => genre.space.as_ref().map(|features| &features.parameters),
        Axis::Timbre => genre.timbre.as_ref().map(|features| &features.parameters),
        Axis::Interaction => genre
            .interaction
            .as_ref()
            .map(|features| &features.parameters),
    }
}

const fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Pitch => "pitch",
        Axis::Rhythm => "rhythm",
        Axis::Groove => "groove",
        Axis::Motif => "motif",
        Axis::Form => "form",
        Axis::Control => "control",
        Axis::Space => "space",
        Axis::Timbre => "timbre",
        Axis::Interaction => "interaction",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Ticks;
    use proptest::prelude::*;

    fn event(tick: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, 240, pitch, 100, 0).unwrap()
    }

    fn voices() -> BTreeMap<String, Pattern<MidiEvent>> {
        BTreeMap::from([
            (
                "candidate".to_owned(),
                Pattern::from_events([event(0, 60), event(480, 64), event(960, 67)], "candidate"),
            ),
            (
                "reference".to_owned(),
                Pattern::from_events([event(0, 62), event(480, 65), event(960, 69)], "reference"),
            ),
        ])
    }

    fn objective(target: Target, metric: DistKind) -> Objective {
        Objective::new(
            "test",
            vec![Term::new("candidate", "pc_histogram", target, metric, 1.0).unwrap()],
        )
        .unwrap()
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1.0e-12,
            "actual {actual}, expected {expected}"
        );
    }

    #[test]
    fn objective_round_trips_with_every_target_and_distance_variant() {
        let targets = [
            Target::Vector(vec![1.0, 2.0]),
            Target::Distribution {
                mean: vec![0.0, 1.0],
                cov: None,
            },
            Target::Distribution {
                mean: vec![0.0, 1.0],
                cov: Some(vec![vec![1.0, 0.0], vec![0.0, 1.0]]),
            },
            Target::Voice("reference".to_owned()),
            Target::Genre {
                name: "western_12tet".to_owned(),
                axis: Axis::Pitch,
            },
        ];
        let metrics = [
            DistKind::FromSpace,
            DistKind::L1,
            DistKind::L2,
            DistKind::LInfty,
            DistKind::Cosine,
            DistKind::Edit,
            DistKind::Mahalanobis,
        ];
        let terms = targets
            .into_iter()
            .flat_map(|target| {
                metrics
                    .into_iter()
                    .map(move |metric| (target.clone(), metric))
            })
            .enumerate()
            .map(|(index, (target, metric))| Term {
                voice: "candidate".to_owned(),
                analyzer: format!("analyzer-{index}"),
                target,
                metric,
                weight: index as f64,
            })
            .collect();
        let value = Objective {
            version: CURRENT_OBJECTIVE_VERSION,
            name: "round-trip".to_owned(),
            terms,
        };
        let encoded = serde_json::to_string_pretty(&value).unwrap();
        assert_eq!(serde_json::from_str::<Objective>(&encoded).unwrap(), value);
    }

    #[test]
    fn self_target_is_exactly_zero_and_candidate_voice_is_explicit() {
        let registry = AnalyzerRegistry::default_registry();
        let patterns = voices();
        let target = registry
            .get("pc_histogram")
            .unwrap()
            .analyze(&patterns["candidate"], &AnalysisCtx::standard());
        let value = objective(Target::Vector(target.values), DistKind::L2);
        assert_eq!(
            score(&value, &registry, &patterns, &AnalysisCtx::standard())
                .unwrap()
                .to_bits(),
            0.0_f64.to_bits()
        );
    }

    #[test]
    fn reference_voice_target_uses_the_terms_candidate_voice() {
        let registry = AnalyzerRegistry::default_registry();
        let patterns = voices();
        let comparison = Objective::new(
            "voice comparison",
            vec![
                Term::new(
                    "candidate",
                    "pc_histogram",
                    Target::Voice("reference".to_owned()),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let self_comparison = Objective::new(
            "voice self comparison",
            vec![
                Term::new(
                    "candidate",
                    "pc_histogram",
                    Target::Voice("candidate".to_owned()),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        assert!(score(&comparison, &registry, &patterns, &AnalysisCtx::standard()).unwrap() > 0.0);
        assert_eq!(
            score(
                &self_comparison,
                &registry,
                &patterns,
                &AnalysisCtx::standard()
            )
            .unwrap()
            .to_bits(),
            0.0_f64.to_bits()
        );
    }

    #[test]
    fn unsupported_schema_versions_are_rejected() {
        let value = Objective {
            version: CURRENT_OBJECTIVE_VERSION + 1,
            name: "future".to_owned(),
            terms: vec![
                Term::new(
                    "candidate",
                    "density",
                    Target::Vector(vec![1.0]),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        };
        assert!(matches!(
            value.validate(),
            Err(ObjectiveError::UnsupportedVersion { .. })
        ));
    }

    #[test]
    fn pinned_distances() {
        let left = [1.0, 2.0, 3.0];
        let right = [4.0, 2.0, -1.0];
        assert_close(distance(DistKind::L1, &left, &right).unwrap(), 7.0);
        assert_close(distance(DistKind::L2, &left, &right).unwrap(), 5.0);
        assert_close(distance(DistKind::LInfty, &left, &right).unwrap(), 4.0);
        assert_close(distance(DistKind::Edit, &left, &right).unwrap(), 2.0);
        assert_close(distance(DistKind::Mahalanobis, &left, &right).unwrap(), 5.0);
        assert!(
            (distance(DistKind::Cosine, &[1.0, 0.0], &[0.0, 1.0]).unwrap()
                - std::f64::consts::FRAC_PI_2)
                .abs()
                < 1.0e-12
        );
    }

    #[test]
    fn covariance_mahalanobis_is_pinned_and_singular_is_regularized() {
        let covariance = vec![vec![4.0, 0.0], vec![0.0, 9.0]];
        let value = mahalanobis_distance(&[2.0, 3.0], &[0.0, 0.0], &covariance).unwrap();
        assert!((value - 2.0_f64.sqrt()).abs() < 1.0e-12);

        let singular = vec![vec![1.0, 1.0], vec![1.0, 1.0]];
        let value = mahalanobis_distance(&[1.0, 1.0], &[0.0, 0.0], &singular).unwrap();
        assert!(value.is_finite());
        assert!((value - 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn malformed_and_indefinite_covariances_are_errors() {
        assert!(matches!(
            mahalanobis_distance(&[1.0, 2.0], &[0.0, 0.0], &[vec![1.0]]),
            Err(ObjectiveError::InvalidCovarianceShape { .. })
        ));
        assert!(matches!(
            mahalanobis_distance(&[1.0, 2.0], &[0.0, 0.0], &[vec![1.0, 2.0], vec![0.0, 1.0]]),
            Err(ObjectiveError::CovarianceNotSymmetric { .. })
        ));
        assert!(matches!(
            mahalanobis_distance(&[1.0, 2.0], &[0.0, 0.0], &[vec![-1.0, 0.0], vec![0.0, 1.0]]),
            Err(ObjectiveError::CovarianceNotPositiveSemidefinite)
        ));
    }

    #[test]
    fn validation_and_missing_registry_data_are_checked() {
        assert!(matches!(
            Term::new("", "density", Target::Vector(vec![0.0]), DistKind::L1, 1.0),
            Err(ObjectiveError::EmptyCandidateVoice { .. })
        ));
        assert!(matches!(
            Term::new(
                "candidate",
                "density",
                Target::Vector(vec![0.0]),
                DistKind::L1,
                -1.0
            ),
            Err(ObjectiveError::InvalidWeight { .. })
        ));
        let value = Objective::new(
            "unknown",
            vec![
                Term::new(
                    "candidate",
                    "not_registered",
                    Target::Vector(vec![0.0]),
                    DistKind::L1,
                    1.0,
                )
                .unwrap(),
            ],
        )
        .unwrap();
        assert!(matches!(
            score(
                &value,
                &AnalyzerRegistry::default_registry(),
                &voices(),
                &AnalysisCtx::standard()
            ),
            Err(ObjectiveError::UnknownAnalyzer { .. })
        ));
    }

    #[test]
    fn genre_target_projects_typed_features_and_scores_finitely() {
        let registry = AnalyzerRegistry::default_registry();
        let patterns = voices();
        let value = objective(
            Target::Genre {
                name: "western_12tet".to_owned(),
                axis: Axis::Pitch,
            },
            DistKind::L2,
        );
        let first = score(&value, &registry, &patterns, &AnalysisCtx::standard()).unwrap();
        let second = score(&value, &registry, &patterns, &AnalysisCtx::standard()).unwrap();
        assert!(first.is_finite());
        assert_eq!(first.to_bits(), second.to_bits());
    }

    #[test]
    fn distribution_without_covariance_forces_l2() {
        let registry = AnalyzerRegistry::default_registry();
        let patterns = voices();
        let mean = vec![0.0; 12];
        let l1_declared = objective(
            Target::Distribution {
                mean: mean.clone(),
                cov: None,
            },
            DistKind::L1,
        );
        let l2_declared = objective(Target::Distribution { mean, cov: None }, DistKind::L2);
        assert_eq!(
            score(&l1_declared, &registry, &patterns, &AnalysisCtx::standard()),
            score(&l2_declared, &registry, &patterns, &AnalysisCtx::standard())
        );
    }

    fn finite_vector() -> impl Strategy<Value = Vec<f64>> {
        prop::collection::vec(-20_i16..=20_i16, 0..8)
            .prop_map(|values| values.into_iter().map(f64::from).collect())
    }

    proptest! {
        #[test]
        fn metric_laws_l1_l2_linf_edit_and_mahalanobis(
            a in finite_vector(),
            b in finite_vector(),
            c in finite_vector(),
        ) {
            let dimension = a.len().min(b.len()).min(c.len());
            let a = &a[..dimension];
            let b = &b[..dimension];
            let c = &c[..dimension];
            for kind in [
                DistKind::L1,
                DistKind::L2,
                DistKind::LInfty,
                DistKind::Edit,
                DistKind::Mahalanobis,
            ] {
                let aa = distance(kind, a, a).unwrap();
                let ab = distance(kind, a, b).unwrap();
                let ba = distance(kind, b, a).unwrap();
                let ac = distance(kind, a, c).unwrap();
                let bc = distance(kind, b, c).unwrap();
                prop_assert!(aa.abs() <= 1.0e-12);
                prop_assert!((ab - ba).abs() <= 1.0e-10);
                prop_assert!(ac <= ab + bc + 1.0e-10);
            }
        }

        #[test]
        fn metric_laws_angular_cosine_pseudometric(
            a in prop::collection::vec(-20_i16..=20_i16, 1..8),
            b in prop::collection::vec(-20_i16..=20_i16, 1..8),
            c in prop::collection::vec(-20_i16..=20_i16, 1..8),
        ) {
            let dimension = a.len().min(b.len()).min(c.len());
            let to_f64 = |values: &[i16]| values[..dimension].iter().copied().map(f64::from).collect::<Vec<_>>();
            let a = to_f64(&a);
            let b = to_f64(&b);
            let c = to_f64(&c);
            let aa = distance(DistKind::Cosine, &a, &a).unwrap();
            let ab = distance(DistKind::Cosine, &a, &b).unwrap();
            let ba = distance(DistKind::Cosine, &b, &a).unwrap();
            let ac = distance(DistKind::Cosine, &a, &c).unwrap();
            let bc = distance(DistKind::Cosine, &b, &c).unwrap();
            prop_assert!(aa.abs() <= 1.0e-12);
            prop_assert!((ab - ba).abs() <= 1.0e-10);
            prop_assert!(ac <= ab + bc + 1.0e-9);
        }
    }
}
