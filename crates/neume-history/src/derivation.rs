//! Content-addressed render derivations.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use panproto_schema::{Schema, SchemaBuilder, SchemaOverlap, schema_pushout};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Derivation schema format version.
pub const DERIVATION_SCHEMA_VERSION: u32 = 1;

/// One render's source schema, semantic trace, and written artifacts.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Derivation {
    /// Parsed source program.
    pub program: Schema,
    /// Scheduling and bridge decisions that produced the artifacts.
    pub trace: Trace,
    /// Digests of bytes written by the render.
    pub artifacts: Vec<ArtifactDigest>,
}

/// Scheduling trace stored beside the parsed program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    /// Effective tempo.
    pub bpm: f64,
    /// Effective pulses per quarter.
    pub ppq: u32,
    /// Applied lenses in evaluation order.
    pub lens_applications: Vec<LensApplication>,
    /// Genre pushouts in evaluation order.
    pub genre_pushouts: Vec<PushoutRecord>,
    /// Foreign-language bridge invocations.
    pub bridge_invocations: Vec<BridgeRecord>,
    /// Build-time neume crate versions.
    pub crate_versions: BTreeMap<String, String>,
}

/// Narrow input supplied by the scheduler's render-trace adapter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceInput {
    /// Applied lenses in voice-then-pipe order.
    pub lens_applications: Vec<LensApplication>,
    /// Genre compositions performed during scheduling.
    pub genre_pushouts: Vec<PushoutRecord>,
    /// Source bridges used before or during scheduling.
    pub bridge_invocations: Vec<BridgeRecord>,
    /// Additional participating crate versions.
    pub crate_versions: BTreeMap<String, String>,
}

impl Trace {
    /// Build a trace from scheduler-owned records without coupling the
    /// scheduler to `neume-history`.
    #[must_use]
    pub fn from_input(bpm: f64, ppq: u32, input: TraceInput) -> Self {
        let mut crate_versions = BTreeMap::from([
            (
                "neume-core".to_owned(),
                env!("CARGO_PKG_VERSION").to_owned(),
            ),
            ("neume-dsl".to_owned(), env!("CARGO_PKG_VERSION").to_owned()),
            (
                "neume-history".to_owned(),
                env!("CARGO_PKG_VERSION").to_owned(),
            ),
        ]);
        crate_versions.extend(input.crate_versions);
        Self {
            bpm,
            ppq,
            lens_applications: input.lens_applications,
            genre_pushouts: input.genre_pushouts,
            bridge_invocations: input.bridge_invocations,
            crate_versions,
        }
    }
}

/// One lens invocation recorded by the scheduler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensApplication {
    /// Voice being transformed.
    pub voice: String,
    /// Registry or user lens name.
    pub lens: String,
    /// Canonical argument strings.
    pub args: Vec<String>,
    /// Effective explicit seed when one exists.
    pub seed: Option<u64>,
}

/// One genre pushout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushoutRecord {
    /// Genre/schema inputs.
    pub inputs: Vec<String>,
    /// Named conflict policy, if supplied.
    pub policy: Option<String>,
}

/// One parser or structural bridge invocation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeRecord {
    /// Source language.
    pub language: String,
    /// Stable source path label.
    pub source_path: String,
}

/// Digest of one artifact actually written to disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactDigest {
    /// Artifact path recorded at render time.
    pub path: String,
    /// Output format name.
    pub format: String,
    /// Lowercase SHA-256 hex digest.
    pub sha256: String,
}

impl ArtifactDigest {
    /// Hash the bytes currently stored at `path`.
    ///
    /// # Errors
    ///
    /// Returns [`DerivationError::Io`] when the artifact cannot be read.
    pub fn from_file(path: &Path, format: impl Into<String>) -> Result<Self, DerivationError> {
        let bytes = std::fs::read(path).map_err(|source| DerivationError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let digest = Sha256::digest(bytes);
        let mut sha256 = String::with_capacity(64);
        for byte in digest {
            write!(&mut sha256, "{byte:02x}").expect("writing to String cannot fail");
        }
        Ok(Self {
            path: path.display().to_string(),
            format: format.into(),
            sha256,
        })
    }
}

/// Derivation validation, hashing, or schema-construction error.
#[derive(Debug, Error)]
pub enum DerivationError {
    /// An artifact could not be read.
    #[error("could not read artifact `{path}`: {source}")]
    Io {
        /// Artifact path.
        path: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// Trace metadata is invalid.
    #[error("invalid derivation: {0}")]
    Invalid(String),
    /// Panproto rejected the trace schema or coproduct.
    #[error("derivation schema error: {0}")]
    Schema(#[from] panproto_schema::SchemaError),
}

impl Derivation {
    /// Construct the categorical coproduct of the parsed program and the
    /// versioned trace/artifact schema.
    ///
    /// # Errors
    ///
    /// Returns [`DerivationError`] for invalid metadata or schema failures.
    pub fn to_schema(&self) -> Result<Schema, DerivationError> {
        if !self.trace.bpm.is_finite() || self.trace.bpm <= 0.0 {
            return Err(DerivationError::Invalid(
                "bpm must be finite and positive".to_owned(),
            ));
        }
        if self.trace.ppq == 0 {
            return Err(DerivationError::Invalid("ppq must be positive".to_owned()));
        }
        let trace = self.trace_schema()?;
        let (coproduct, _, _) = schema_pushout(&self.program, &trace, &SchemaOverlap::default())?;
        Ok(coproduct)
    }

    fn trace_schema(&self) -> Result<Schema, DerivationError> {
        let protocol = neume_core::neume_core_protocol();
        let mut builder = SchemaBuilder::new(&protocol)
            .vertex("derivation", "render_derivation", None)?
            .entry("derivation")
            .constraint(
                "derivation",
                "version",
                &DERIVATION_SCHEMA_VERSION.to_string(),
            )
            .constraint("derivation", "bpm", &self.trace.bpm.to_string())
            .constraint("derivation", "ppq", &self.trace.ppq.to_string());

        for (index, lens) in self.trace.lens_applications.iter().enumerate() {
            let id = format!("derivation.lens.{index}");
            builder = builder.vertex(&id, "lens_application", None)?;
            builder = builder.edge("derivation", &id, "lens_application", Some("lens"))?;
            builder = builder
                .constraint(&id, "index", &index.to_string())
                .constraint(&id, "voice", &lens.voice)
                .constraint(&id, "lens", &lens.lens)
                .constraint(&id, "args", &lens.args.join("\u{1f}"))
                .constraint(
                    &id,
                    "seed",
                    &lens.seed.map_or_else(String::new, |seed| seed.to_string()),
                );
        }
        for (index, pushout) in self.trace.genre_pushouts.iter().enumerate() {
            let id = format!("derivation.pushout.{index}");
            builder = builder.vertex(&id, "genre_pushout", None)?;
            builder = builder.edge("derivation", &id, "genre_pushout", Some("pushout"))?;
            builder = builder
                .constraint(&id, "index", &index.to_string())
                .constraint(&id, "inputs", &pushout.inputs.join("\u{1f}"))
                .constraint(&id, "policy", pushout.policy.as_deref().unwrap_or(""));
        }
        for (index, bridge) in self.trace.bridge_invocations.iter().enumerate() {
            let id = format!("derivation.bridge.{index}");
            builder = builder.vertex(&id, "bridge_invocation", None)?;
            builder = builder.edge("derivation", &id, "bridge_invocation", Some("bridge"))?;
            builder = builder
                .constraint(&id, "index", &index.to_string())
                .constraint(&id, "language", &bridge.language)
                .constraint(&id, "source_path", &bridge.source_path);
        }
        for (index, (name, version)) in self.trace.crate_versions.iter().enumerate() {
            let id = format!("derivation.crate.{index}");
            builder = builder.vertex(&id, "crate_version", None)?;
            builder = builder.edge("derivation", &id, "crate_version", Some("crate"))?;
            builder = builder
                .constraint(&id, "name", name)
                .constraint(&id, "version", version);
        }
        for (index, artifact) in self.artifacts.iter().enumerate() {
            let id = format!("derivation.artifact.{index}");
            builder = builder.vertex(&id, "artifact_digest", None)?;
            builder = builder.edge("derivation", &id, "artifact_digest", Some("artifact"))?;
            builder = builder
                .constraint(&id, "index", &index.to_string())
                .constraint(&id, "path", &artifact.path)
                .constraint(&id, "format", &artifact.format)
                .constraint(&id, "sha256", &artifact.sha256);
        }
        Ok(builder.build()?)
    }
}
