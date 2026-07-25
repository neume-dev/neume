//! Corpus ingestion, sufficient statistics, and persistence.

use std::collections::BTreeMap;
use std::path::Path;

use neume_analysis::{AnalysisCtx, AnalyzerRegistry, Target};
use neume_core::{MidiEvent, Pattern};
use neume_foreign::{Language, Registry};
use panproto_schema::{Schema, SchemaBuilder};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Largest supported feature-vector dimension.
///
/// The bound makes malformed serialized corpora fail before allocating an
/// unbounded covariance matrix or statistics vectors.
pub const MAX_FEATURE_DIMS: usize = 65_536;

const DISTRIBUTION_SCHEMA_VERSION: u32 = 1;
const ROOT_VERTEX: &str = "corpus.distributions";

/// Corpus ingestion, validation, and persistence failure.
#[derive(Debug, Error)]
pub enum CorpusError {
    /// Reading a source file failed.
    #[error("could not read corpus source `{path}`: {source}")]
    Io {
        /// Source path.
        path: String,
        /// Underlying I/O failure.
        #[source]
        source: std::io::Error,
    },
    /// This corpus layer intentionally accepts score-bearing formats only.
    #[error("corpus ingestion does not support language {0:?}")]
    UnsupportedLanguage(Language),
    /// Foreign parsing failed.
    #[error("foreign parse failed: {0}")]
    Foreign(#[from] neume_foreign::LanguageError),
    /// A format-specific structural bridge failed.
    #[error("{language:?} score bridge failed: {detail}")]
    Bridge {
        /// Source language.
        language: Language,
        /// Bridge diagnostic.
        detail: String,
    },
    /// Two imported voices would overwrite one another.
    #[error("score contains duplicate voice name `{0}`")]
    DuplicateVoice(String),
    /// Corpus contains no voices.
    #[error("cannot distill an empty corpus")]
    EmptyCorpus,
    /// Requested analyzer name occurs more than once.
    #[error("analyzer `{0}` was requested more than once")]
    DuplicateAnalyzer(String),
    /// Requested analyzer is absent from the registry.
    #[error("unknown analyzer `{0}`")]
    UnknownAnalyzer(String),
    /// Analyzer output disagreed with its declared feature space.
    #[error(
        "analyzer `{analyzer}` returned `{actual_space}`/{actual_dims} dimensions; expected `{expected_space}`/{expected_dims}"
    )]
    AnalyzerContract {
        /// Analyzer name.
        analyzer: String,
        /// Declared feature-space name.
        expected_space: String,
        /// Declared dimensions.
        expected_dims: usize,
        /// Returned feature-space name.
        actual_space: String,
        /// Returned dimensions.
        actual_dims: usize,
    },
    /// Distribution analyzer identifiers differ.
    #[error("cannot pool analyzer `{left}` with `{right}`")]
    AnalyzerMismatch {
        /// Left analyzer.
        left: String,
        /// Right analyzer.
        right: String,
    },
    /// Statistics vector dimensions differ.
    #[error("distribution dimension mismatch: left {left}, right {right}")]
    DimensionMismatch {
        /// Left dimension.
        left: usize,
        /// Right dimension.
        right: usize,
    },
    /// Requested feature dimension is too large.
    #[error("feature dimension {dims} exceeds maximum {max}")]
    TooManyDimensions {
        /// Requested dimension.
        dims: usize,
        /// Maximum dimension.
        max: usize,
    },
    /// Analyzer identifiers are stable keys and cannot be empty.
    #[error("distribution analyzer name cannot be empty")]
    EmptyAnalyzer,
    /// An observation count overflowed.
    #[error("distribution observation count overflowed")]
    CountOverflow,
    /// A histogram counter overflowed.
    #[error("distribution histogram counter overflowed at coordinate {index}")]
    HistogramOverflow {
        /// Coordinate index.
        index: usize,
    },
    /// A feature or statistic is not finite.
    #[error("{what} has a non-finite coordinate at index {index}")]
    NonFinite {
        /// Statistic source.
        what: &'static str,
        /// Coordinate.
        index: usize,
    },
    /// Squaring or summing a coordinate overflowed.
    #[error("sufficient-statistic arithmetic overflowed at coordinate {index}")]
    StatisticOverflow {
        /// Coordinate.
        index: usize,
    },
    /// Empty distributions do not have moments.
    #[error("distribution `{analyzer}` has no observations")]
    NoObservations {
        /// Analyzer name.
        analyzer: String,
    },
    /// Deserialized statistics violate a sufficient-statistic invariant.
    #[error("distribution `{analyzer}` is inconsistent: {detail}")]
    InvalidStatistics {
        /// Analyzer name.
        analyzer: String,
        /// Invariant diagnostic.
        detail: String,
    },
    /// A panproto schema could not be built.
    #[error("distribution schema error: {0}")]
    Schema(#[from] panproto_schema::SchemaError),
    /// A schema does not encode corpus distributions.
    #[error("invalid distribution schema: {0}")]
    SchemaFormat(String),
    /// JSON-encoded constraint data is invalid.
    #[error("distribution constraint JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// History persistence failed.
    #[error("distribution history error: {0}")]
    History(#[from] neume_history::HistoryError),
}

/// Checked sufficient statistics for one analyzer's feature vectors.
///
/// `hist[i]` counts observations whose coordinate `i` is strictly positive.
/// Together with `n`, `sum`, and `sum_sq`, it preserves occupancy, mean, and
/// diagonal population covariance under incremental pooling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureDistribution {
    /// Analyzer registry name.
    pub analyzer: String,
    /// Number of feature vectors observed.
    pub n: u64,
    /// Coordinate sums.
    pub sum: Vec<f64>,
    /// Coordinate sums of squares.
    pub sum_sq: Vec<f64>,
    /// Per-coordinate positive-observation counts.
    pub hist: Vec<u64>,
}

impl FeatureDistribution {
    /// Construct the checked monoid unit for an analyzer and dimension.
    pub fn empty(analyzer: impl Into<String>, dims: usize) -> Result<Self, CorpusError> {
        let analyzer = analyzer.into();
        if analyzer.trim().is_empty() {
            return Err(CorpusError::EmptyAnalyzer);
        }
        if dims > MAX_FEATURE_DIMS {
            return Err(CorpusError::TooManyDimensions {
                dims,
                max: MAX_FEATURE_DIMS,
            });
        }
        Ok(Self {
            analyzer,
            n: 0,
            sum: vec![0.0; dims],
            sum_sq: vec![0.0; dims],
            hist: vec![0; dims],
        })
    }

    /// Construct one distribution atom from a feature-vector observation.
    pub fn from_observation(
        analyzer: impl Into<String>,
        values: &[f64],
    ) -> Result<Self, CorpusError> {
        let mut distribution = Self::empty(analyzer, values.len())?;
        for (index, value) in values.iter().copied().enumerate() {
            if !value.is_finite() {
                return Err(CorpusError::NonFinite {
                    what: "feature vector",
                    index,
                });
            }
            let square = value * value;
            if !square.is_finite() {
                return Err(CorpusError::StatisticOverflow { index });
            }
            distribution.sum[index] = value;
            distribution.sum_sq[index] = square;
            distribution.hist[index] = u64::from(value > 0.0);
        }
        distribution.n = 1;
        Ok(distribution)
    }

    /// Number of feature coordinates.
    #[must_use]
    pub fn dims(&self) -> usize {
        self.sum.len()
    }

    /// Validate vector shapes, finiteness, and count invariants.
    pub fn validate(&self) -> Result<(), CorpusError> {
        if self.analyzer.trim().is_empty() {
            return Err(CorpusError::EmptyAnalyzer);
        }
        let dims = self.sum.len();
        if dims > MAX_FEATURE_DIMS {
            return Err(CorpusError::TooManyDimensions {
                dims,
                max: MAX_FEATURE_DIMS,
            });
        }
        if self.sum_sq.len() != dims || self.hist.len() != dims {
            return Err(CorpusError::InvalidStatistics {
                analyzer: self.analyzer.clone(),
                detail: format!(
                    "sum/sum_sq/hist lengths are {}/{}/{}",
                    dims,
                    self.sum_sq.len(),
                    self.hist.len()
                ),
            });
        }
        for (index, value) in self.sum.iter().enumerate() {
            if !value.is_finite() {
                return Err(CorpusError::NonFinite { what: "sum", index });
            }
        }
        for (index, value) in self.sum_sq.iter().enumerate() {
            if !value.is_finite() {
                return Err(CorpusError::NonFinite {
                    what: "sum_sq",
                    index,
                });
            }
            if *value < 0.0 {
                return Err(CorpusError::InvalidStatistics {
                    analyzer: self.analyzer.clone(),
                    detail: format!("sum_sq[{index}] is negative"),
                });
            }
        }
        if self.n != 0 {
            let denominator = self.n as f64;
            for (index, (sum, sum_sq)) in self.sum.iter().zip(&self.sum_sq).enumerate() {
                let mean = sum / denominator;
                let raw_variance = sum_sq / denominator - mean * mean;
                let scale = (sum_sq / denominator).abs().max(mean.abs()).max(1.0);
                if raw_variance < 0.0 && raw_variance.abs() > f64::EPSILON * 16.0 * scale {
                    return Err(CorpusError::InvalidStatistics {
                        analyzer: self.analyzer.clone(),
                        detail: format!(
                            "sum and sum_sq imply negative variance at coordinate {index}"
                        ),
                    });
                }
            }
        }
        if let Some(index) = self.hist.iter().position(|count| *count > self.n) {
            return Err(CorpusError::InvalidStatistics {
                analyzer: self.analyzer.clone(),
                detail: format!("hist[{index}] exceeds observation count"),
            });
        }
        if self.n == 0
            && (self.sum.iter().any(|value| value.to_bits() != 0)
                || self.sum_sq.iter().any(|value| value.to_bits() != 0)
                || self.hist.iter().any(|count| *count != 0))
        {
            return Err(CorpusError::InvalidStatistics {
                analyzer: self.analyzer.clone(),
                detail: "zero observations carry nonzero statistics".to_owned(),
            });
        }
        Ok(())
    }

    /// Pool two sufficient-statistic summaries without losing information.
    pub fn pool(&self, other: &Self) -> Result<Self, CorpusError> {
        self.validate()?;
        other.validate()?;
        if self.analyzer != other.analyzer {
            return Err(CorpusError::AnalyzerMismatch {
                left: self.analyzer.clone(),
                right: other.analyzer.clone(),
            });
        }
        if self.dims() != other.dims() {
            return Err(CorpusError::DimensionMismatch {
                left: self.dims(),
                right: other.dims(),
            });
        }
        let n = self
            .n
            .checked_add(other.n)
            .ok_or(CorpusError::CountOverflow)?;
        let sum = checked_float_add(&self.sum, &other.sum, "sum")?;
        let sum_sq = checked_float_add(&self.sum_sq, &other.sum_sq, "sum_sq")?;
        let hist = self
            .hist
            .iter()
            .zip(&other.hist)
            .enumerate()
            .map(|(index, (left, right))| {
                left.checked_add(*right)
                    .ok_or(CorpusError::HistogramOverflow { index })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let pooled = Self {
            analyzer: self.analyzer.clone(),
            n,
            sum,
            sum_sq,
            hist,
        };
        pooled.validate()?;
        Ok(pooled)
    }

    /// Population mean of every feature coordinate.
    pub fn mean(&self) -> Result<Vec<f64>, CorpusError> {
        self.validate()?;
        if self.n == 0 {
            return Err(CorpusError::NoObservations {
                analyzer: self.analyzer.clone(),
            });
        }
        let denominator = self.n as f64;
        Ok(self.sum.iter().map(|value| value / denominator).collect())
    }

    /// Population variance of every feature coordinate.
    pub fn variance(&self) -> Result<Vec<f64>, CorpusError> {
        let mean = self.mean()?;
        let denominator = self.n as f64;
        self.sum_sq
            .iter()
            .zip(mean)
            .enumerate()
            .map(|(index, (sum_sq, center))| {
                let raw = sum_sq / denominator - center * center;
                if raw >= 0.0 {
                    Ok(raw)
                } else {
                    let scale = (sum_sq / denominator).abs().max(center.abs()).max(1.0);
                    if raw.abs() <= f64::EPSILON * 16.0 * scale {
                        Ok(0.0)
                    } else {
                        Err(CorpusError::InvalidStatistics {
                            analyzer: self.analyzer.clone(),
                            detail: format!("variance[{index}] is negative ({raw})"),
                        })
                    }
                }
            })
            .collect()
    }

    /// Convert this summary into FAN-02's diagonal-covariance distribution
    /// target.
    pub fn to_target(&self) -> Result<Target, CorpusError> {
        let mean = self.mean()?;
        let variance = self.variance()?;
        let mut covariance = vec![vec![0.0; self.dims()]; self.dims()];
        for (index, value) in variance.into_iter().enumerate() {
            covariance[index][index] = value;
        }
        Ok(Target::Distribution {
            mean,
            cov: Some(covariance),
        })
    }
}

fn checked_float_add(
    left: &[f64],
    right: &[f64],
    what: &'static str,
) -> Result<Vec<f64>, CorpusError> {
    left.iter()
        .zip(right)
        .enumerate()
        .map(|(index, (left, right))| {
            let value = *left + *right;
            if value.is_finite() {
                Ok(value)
            } else if left.is_finite() && right.is_finite() {
                Err(CorpusError::StatisticOverflow { index })
            } else {
                Err(CorpusError::NonFinite { what, index })
            }
        })
        .collect()
}

/// Ingest one ABC, Lilypond, Standard MIDI, or MusicXML score.
pub fn ingest(
    path: &Path,
    language: Language,
) -> Result<BTreeMap<String, Pattern<MidiEvent>>, CorpusError> {
    if !matches!(
        language,
        Language::Abc | Language::Lilypond | Language::Smf | Language::MusicXml
    ) {
        return Err(CorpusError::UnsupportedLanguage(language));
    }
    let bytes = std::fs::read(path).map_err(|source| CorpusError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let path_label = path.to_string_lossy();
    let schema = Registry::global().parse(language, &bytes, &path_label)?;
    match language {
        Language::Abc => {
            let pattern =
                neume_foreign::abc_to_pattern(&schema).map_err(|error| CorpusError::Bridge {
                    language,
                    detail: error.to_string(),
                })?;
            singleton_score(path, pattern)
        }
        Language::Lilypond => {
            let pattern = neume_foreign::lilypond_to_pattern(&schema).map_err(|error| {
                CorpusError::Bridge {
                    language,
                    detail: error.to_string(),
                }
            })?;
            singleton_score(path, pattern)
        }
        Language::Smf => {
            let score =
                neume_foreign::smf_to_patterns(&schema).map_err(|error| CorpusError::Bridge {
                    language,
                    detail: error.to_string(),
                })?;
            imported_score(score)
        }
        Language::MusicXml => {
            let score = neume_foreign::musicxml_to_pattern(&schema).map_err(|error| {
                CorpusError::Bridge {
                    language,
                    detail: error.to_string(),
                }
            })?;
            imported_score(score)
        }
        _ => Err(CorpusError::UnsupportedLanguage(language)),
    }
}

fn singleton_score(
    path: &Path,
    mut pattern: Pattern<MidiEvent>,
) -> Result<BTreeMap<String, Pattern<MidiEvent>>, CorpusError> {
    let name = path
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .filter(|name| !name.is_empty())
        .unwrap_or("voice")
        .to_owned();
    pattern.name.clone_from(&name);
    Ok(BTreeMap::from([(name, pattern)]))
}

fn imported_score(
    score: neume_foreign::ImportedScore,
) -> Result<BTreeMap<String, Pattern<MidiEvent>>, CorpusError> {
    let mut voices = BTreeMap::new();
    for (index, mut voice) in score.voices.into_iter().enumerate() {
        let name = if voice.name.trim().is_empty() {
            format!("voice-{}", index + 1)
        } else {
            voice.name
        };
        voice.notes.name.clone_from(&name);
        if voices.insert(name.clone(), voice.notes).is_some() {
            return Err(CorpusError::DuplicateVoice(name));
        }
    }
    if voices.is_empty() {
        Err(CorpusError::EmptyCorpus)
    } else {
        Ok(voices)
    }
}

/// Analyze every corpus voice and pool one distribution per requested
/// analyzer.
pub fn distill(
    corpus: &BTreeMap<String, Pattern<MidiEvent>>,
    registry: &AnalyzerRegistry,
    analyzers: &[String],
    context: &AnalysisCtx,
) -> Result<BTreeMap<String, FeatureDistribution>, CorpusError> {
    if corpus.is_empty() {
        return Err(CorpusError::EmptyCorpus);
    }
    let mut distilled = BTreeMap::new();
    for analyzer_name in analyzers {
        if distilled.contains_key(analyzer_name) {
            return Err(CorpusError::DuplicateAnalyzer(analyzer_name.clone()));
        }
        let analyzer = registry
            .get(analyzer_name)
            .ok_or_else(|| CorpusError::UnknownAnalyzer(analyzer_name.clone()))?;
        let space = analyzer.space();
        let mut distribution = FeatureDistribution::empty(analyzer_name, space.dims)?;
        for pattern in corpus.values() {
            let feature = analyzer.analyze(pattern, context);
            if feature.space != space.name || feature.values.len() != space.dims {
                return Err(CorpusError::AnalyzerContract {
                    analyzer: analyzer_name.clone(),
                    expected_space: space.name.clone(),
                    expected_dims: space.dims,
                    actual_space: feature.space,
                    actual_dims: feature.values.len(),
                });
            }
            let observation =
                FeatureDistribution::from_observation(analyzer_name, &feature.values)?;
            distribution = distribution.pool(&observation)?;
        }
        distilled.insert(analyzer_name.clone(), distribution);
    }
    Ok(distilled)
}

/// Serialize distributions into a deterministic `neume_core` panproto
/// schema.
pub fn distributions_to_schema(
    distributions: &BTreeMap<String, FeatureDistribution>,
) -> Result<Schema, CorpusError> {
    let protocol = neume_foreign::neume_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex(ROOT_VERTEX, "feature_distribution_set", None)?
        .entry(ROOT_VERTEX)
        .constraint(
            ROOT_VERTEX,
            "version",
            &DISTRIBUTION_SCHEMA_VERSION.to_string(),
        )
        .constraint(ROOT_VERTEX, "count", &distributions.len().to_string());
    for (index, (name, distribution)) in distributions.iter().enumerate() {
        distribution.validate()?;
        if name != &distribution.analyzer {
            return Err(CorpusError::InvalidStatistics {
                analyzer: distribution.analyzer.clone(),
                detail: format!("map key `{name}` differs from analyzer"),
            });
        }
        let id = format!("corpus.distribution.{index}");
        builder = builder.vertex(&id, "feature_distribution", None)?;
        builder = builder.edge(ROOT_VERTEX, &id, "distribution", Some("distribution"))?;
        builder = builder
            .constraint(&id, "index", &index.to_string())
            .constraint(&id, "analyzer", &distribution.analyzer)
            .constraint(&id, "n", &distribution.n.to_string())
            .constraint(&id, "sum", &serde_json::to_string(&distribution.sum)?)
            .constraint(&id, "sum_sq", &serde_json::to_string(&distribution.sum_sq)?)
            .constraint(&id, "hist", &serde_json::to_string(&distribution.hist)?);
    }
    builder.build().map_err(CorpusError::from)
}

/// Recover checked feature distributions from a corpus schema.
pub fn distributions_from_schema(
    schema: &Schema,
) -> Result<BTreeMap<String, FeatureDistribution>, CorpusError> {
    if schema.protocol != "neume_core" {
        return Err(CorpusError::SchemaFormat(format!(
            "expected neume_core protocol, found {}",
            schema.protocol
        )));
    }
    let root = schema
        .vertices
        .values()
        .find(|vertex| {
            vertex.id.as_ref() == ROOT_VERTEX && vertex.kind.as_ref() == "feature_distribution_set"
        })
        .ok_or_else(|| CorpusError::SchemaFormat("missing distribution root".to_owned()))?;
    let version = constraint(schema, &root.id, "version")?
        .parse::<u32>()
        .map_err(|error| CorpusError::SchemaFormat(format!("invalid version: {error}")))?;
    if version != DISTRIBUTION_SCHEMA_VERSION {
        return Err(CorpusError::SchemaFormat(format!(
            "unsupported version {version}"
        )));
    }
    let mut vertices = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "feature_distribution")
        .map(|vertex| {
            let index = constraint(schema, &vertex.id, "index")?
                .parse::<usize>()
                .map_err(|error| CorpusError::SchemaFormat(format!("invalid index: {error}")))?;
            Ok((index, vertex))
        })
        .collect::<Result<Vec<_>, CorpusError>>()?;
    vertices.sort_by_key(|(index, _)| *index);
    let mut distributions = BTreeMap::new();
    for (_, vertex) in vertices {
        let analyzer = constraint(schema, &vertex.id, "analyzer")?.to_owned();
        let distribution = FeatureDistribution {
            analyzer: analyzer.clone(),
            n: constraint(schema, &vertex.id, "n")?
                .parse::<u64>()
                .map_err(|error| CorpusError::SchemaFormat(format!("invalid n: {error}")))?,
            sum: serde_json::from_str(constraint(schema, &vertex.id, "sum")?)?,
            sum_sq: serde_json::from_str(constraint(schema, &vertex.id, "sum_sq")?)?,
            hist: serde_json::from_str(constraint(schema, &vertex.id, "hist")?)?,
        };
        distribution.validate()?;
        if distributions
            .insert(analyzer.clone(), distribution)
            .is_some()
        {
            return Err(CorpusError::SchemaFormat(format!(
                "duplicate analyzer `{analyzer}`"
            )));
        }
    }
    let declared_count = constraint(schema, &root.id, "count")?
        .parse::<usize>()
        .map_err(|error| CorpusError::SchemaFormat(format!("invalid count: {error}")))?;
    if declared_count != distributions.len() {
        return Err(CorpusError::SchemaFormat(format!(
            "declared {declared_count} distributions, decoded {}",
            distributions.len()
        )));
    }
    Ok(distributions)
}

fn constraint<'a>(
    schema: &'a Schema,
    vertex: &panproto_gat::Name,
    sort: &str,
) -> Result<&'a str, CorpusError> {
    schema
        .constraints
        .get(vertex)
        .and_then(|constraints| {
            constraints
                .iter()
                .find(|constraint| constraint.sort.as_ref() == sort)
        })
        .map(|constraint| constraint.value.as_str())
        .ok_or_else(|| CorpusError::SchemaFormat(format!("{vertex} lacks `{sort}`")))
}

/// Project a distribution schema into the existing olog abstraction.
pub fn distributions_olog(
    distributions: &BTreeMap<String, FeatureDistribution>,
) -> Result<neume_olog::Olog, CorpusError> {
    Ok(neume_olog::Olog::from_schema(distributions_to_schema(
        distributions,
    )?))
}

/// Serialize and commit distributions through the history facade.
pub fn commit_distributions(
    history: &mut neume_history::History,
    distributions: &BTreeMap<String, FeatureDistribution>,
    message: &str,
    author: &str,
) -> Result<neume_history::Revision, CorpusError> {
    let schema = distributions_to_schema(distributions)?;
    history
        .commit_schema(&schema, message, author)
        .map_err(CorpusError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_analysis::{DistKind, Objective, Term, score};
    use neume_core::BAR;
    use proptest::prelude::*;

    fn event(start: i64, duration: i64, pitch: u8) -> MidiEvent {
        MidiEvent::new(start, duration, pitch, 100, 0).unwrap()
    }

    fn two_voice_corpus() -> BTreeMap<String, Pattern<MidiEvent>> {
        BTreeMap::from([
            (
                "one".to_owned(),
                Pattern::from_events([event(0, BAR, 60)], "one"),
            ),
            (
                "two".to_owned(),
                Pattern::from_events([event(0, BAR / 2, 60), event(BAR / 2, BAR / 2, 64)], "two"),
            ),
        ])
    }

    #[test]
    fn distill_mean_and_variance_match_hand_computation() {
        let distributions = distill(
            &two_voice_corpus(),
            &AnalyzerRegistry::default_registry(),
            &["density".to_owned()],
            &AnalysisCtx::standard(),
        )
        .unwrap();
        let density = &distributions["density"];
        assert_eq!(density.n, 2);
        assert_eq!(density.hist, vec![2]);
        assert!((density.mean().unwrap()[0] - 1.5).abs() < 1.0e-12);
        assert!((density.variance().unwrap()[0] - 0.25).abs() < 1.0e-12);
    }

    #[test]
    fn checked_pool_rejects_mismatch_and_overflow() {
        let left = FeatureDistribution::from_observation("a", &[1.0]).unwrap();
        let right = FeatureDistribution::from_observation("b", &[1.0]).unwrap();
        assert!(matches!(
            left.pool(&right),
            Err(CorpusError::AnalyzerMismatch { .. })
        ));
        let overflow = FeatureDistribution {
            analyzer: "a".to_owned(),
            n: u64::MAX,
            sum: vec![0.0],
            sum_sq: vec![0.0],
            hist: vec![0],
        };
        assert!(matches!(
            overflow.pool(&left),
            Err(CorpusError::CountOverflow)
        ));
    }

    #[test]
    fn schema_and_olog_round_trip() {
        let distributions = distill(
            &two_voice_corpus(),
            &AnalyzerRegistry::default_registry(),
            &["density".to_owned(), "ic_vector".to_owned()],
            &AnalysisCtx::standard(),
        )
        .unwrap();
        let schema = distributions_to_schema(&distributions).unwrap();
        assert_eq!(distributions_from_schema(&schema).unwrap(), distributions);
        let olog = distributions_olog(&distributions).unwrap();
        assert_eq!(olog.concept_count(), schema.vertices.len());
    }

    #[test]
    fn history_identical_inputs_have_empty_diff() {
        let distributions = distill(
            &two_voice_corpus(),
            &AnalyzerRegistry::default_registry(),
            &["density".to_owned()],
            &AnalysisCtx::standard(),
        )
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        let mut history = neume_history::History::init(directory.path()).unwrap();
        let first = commit_distributions(&mut history, &distributions, "distill", "test").unwrap();
        let stored = history.schema_at(first).unwrap();
        assert_eq!(distributions_from_schema(&stored).unwrap(), distributions);

        // panproto-vcs rejects a consecutive no-op commit. Commit a changed
        // digest between the identical inputs so reproducibility is checked
        // as a real two-revision schema diff.
        let mut changed = distributions.clone();
        changed.insert(
            "density".to_owned(),
            changed["density"]
                .pool(&FeatureDistribution::from_observation("density", &[2.0]).unwrap())
                .unwrap(),
        );
        commit_distributions(&mut history, &changed, "changed digest", "test").unwrap();
        let identical =
            commit_distributions(&mut history, &distributions, "distill again", "test").unwrap();
        assert!(history.diff(first, identical).unwrap().is_empty());
    }

    #[test]
    fn pooled_target_scores_held_out_voice_finitely() {
        let registry = AnalyzerRegistry::default_registry();
        let directory = tempfile::tempdir().unwrap();
        let abc_path = directory.path().join("training-abc.abc");
        let lilypond_path = directory.path().join("training-lilypond.ly");
        std::fs::write(&abc_path, include_bytes!("../tests/fixtures/scale.abc")).unwrap();
        std::fs::write(&lilypond_path, include_bytes!("../tests/fixtures/scale.ly")).unwrap();
        let mut corpus = ingest(&abc_path, Language::Abc).unwrap();
        corpus.extend(ingest(&lilypond_path, Language::Lilypond).unwrap());
        let distributions = distill(
            &corpus,
            &registry,
            &["ic_vector".to_owned(), "syncopation".to_owned()],
            &AnalysisCtx::standard(),
        )
        .unwrap();
        let held_out = Pattern::from_events(
            [event(0, BAR / 2, 62), event(BAR / 2, BAR / 2, 67)],
            "held_out",
        );
        let voices = BTreeMap::from([("held_out".to_owned(), held_out)]);
        for analyzer in ["ic_vector", "syncopation"] {
            let objective = Objective::new(
                format!("{analyzer} corpus target"),
                vec![
                    Term::new(
                        "held_out",
                        analyzer,
                        distributions[analyzer].to_target().unwrap(),
                        DistKind::Mahalanobis,
                        1.0,
                    )
                    .unwrap(),
                ],
            )
            .unwrap();
            assert!(
                score(&objective, &registry, &voices, &AnalysisCtx::standard())
                    .unwrap()
                    .is_finite()
            );
        }
    }

    fn small_distribution() -> impl Strategy<Value = FeatureDistribution> {
        prop::collection::vec(prop::array::uniform3(-10_i8..=10_i8), 0..8).prop_map(
            |observations| {
                observations.iter().fold(
                    FeatureDistribution::empty("law", 3).unwrap(),
                    |distribution, observation| {
                        distribution
                            .pool(
                                &FeatureDistribution::from_observation(
                                    "law",
                                    &observation.map(f64::from),
                                )
                                .unwrap(),
                            )
                            .unwrap()
                    },
                )
            },
        )
    }

    proptest! {
        #[test]
        fn pool_is_associative_commutative_and_unital(
            left in small_distribution(),
            middle in small_distribution(),
            right in small_distribution(),
        ) {
            let empty = FeatureDistribution::empty("law", 3).unwrap();
            let left_middle = left.pool(&middle).unwrap();
            prop_assert_eq!(
                left_middle.pool(&right).unwrap(),
                left.pool(&middle.pool(&right).unwrap()).unwrap()
            );
            prop_assert_eq!(left.pool(&middle).unwrap(), middle.pool(&left).unwrap());
            prop_assert_eq!(left.pool(&empty).unwrap(), left.clone());
            prop_assert_eq!(empty.pool(&left).unwrap(), left);
        }
    }
}

#[cfg(test)]
mod ingestion_tests {
    use super::*;

    const ABC: &str = include_str!("../tests/fixtures/scale.abc");
    const LILYPOND: &str = include_str!("../tests/fixtures/scale.ly");
    const MUSICXML: &str = include_str!("../tests/fixtures/scale.musicxml");

    fn write_fixture(directory: &Path, name: &str, body: &[u8]) -> std::path::PathBuf {
        let path = directory.join(name);
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn ingests_abc_lilypond_and_musicxml_through_existing_bridges() {
        let directory = tempfile::tempdir().unwrap();
        for (name, language, body) in [
            ("scale.abc", Language::Abc, ABC.as_bytes()),
            ("scale.ly", Language::Lilypond, LILYPOND.as_bytes()),
            ("scale.musicxml", Language::MusicXml, MUSICXML.as_bytes()),
        ] {
            let path = write_fixture(directory.path(), name, body);
            let voices = ingest(&path, language).unwrap();
            assert_eq!(voices.len(), 1, "{language:?}");
            assert!(!voices.values().next().unwrap().is_empty(), "{language:?}");
        }
    }

    #[test]
    fn ingests_midi_through_registry_and_smf_bridge() {
        let directory = tempfile::tempdir().unwrap();
        let midi_path = directory.path().join("scale.mid");
        let pattern = Pattern::from_events(
            [
                MidiEvent::new(0, 240, 60, 100, 0).unwrap(),
                MidiEvent::new(480, 240, 64, 100, 0).unwrap(),
            ],
            "lead",
        );
        neume_output::write_midi(&pattern, &midi_path, 120.0, 480, "lead", &[], None).unwrap();
        let voices = ingest(&midi_path, Language::Smf).unwrap();
        assert_eq!(voices.len(), 1);
        assert_eq!(voices.values().next().unwrap().len(), 2);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;
    use neume_cat::laws::check_monoid_model;
    use neume_cat::theories::dynamics;

    #[test]
    fn panproto_checker_certifies_the_closed_unit_submodel() {
        // Natural-number sufficient statistics form an infinite commutative
        // monoid, so their only finite closed submodel is the unit. The
        // checker certifies the actual pool operation on that submodel;
        // nontrivial sampled laws are property-tested above.
        let empty = FeatureDistribution::empty("law", 2).unwrap();
        let carrier = [empty.clone()];
        let violations = check_monoid_model(
            "FeatureDistribution",
            &dynamics::theory(),
            dynamics::MARKS,
            dynamics::EMPTY_OP,
            dynamics::UNION_OP,
            &carrier,
            empty,
            |left, right| left.pool(right).unwrap(),
        )
        .unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
