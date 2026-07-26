//! `PatternTransform` trait and `PatternTransformRegistry` for trait-based dispatch of pattern
//! transformations.
//!
//! Each built-in transformation registers as a `PatternTransform` instance whose `apply`
//! method parses its expected arguments from a `&[PatternTransformArg]` slice and returns
//! the transformed pattern. User-defined short-form and long-form transforms are
//! registered into the same registry at parse time.
//!
//! Stochastic transforms without an explicit seed are deterministic under
//! [`PatternTransformContext::seed_path`]. This intentionally replaces their thread-random
//! fallback. An explicit positional seed or `seed = N` keeps the direct
//! integer-seeded stream, while path-derived calls are isolated by transform name
//! and occurrence. Per-cycle expansion reserves [`SeedLabel::Index`] for the
//! cycle number.

use neume_core::ticks::Ticks;
use neume_core::{CycleForm, HarmonicContext, MidiEvent, Pattern};
use neume_stoch::{SeedLabel, SeedPath};
use neume_transform::{TransformError, TransformName};
use std::collections::BTreeMap;
use std::sync::Arc;
use thiserror::Error;

/// One argument to a transform application, in the typed form the registry
/// dispatches over.
///
/// The DSL evaluator translates `Expr` argument values into `PatternTransformArg`s
/// before calling `PatternTransform::apply`; this keeps `neume-transform` decoupled from the
/// DSL's expression AST.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternTransformArg {
    /// Signed integer (often a semitone count, bar count, or tick delta).
    Int(i32),
    /// Unsigned integer (often a count, channel number, or pixel count).
    UInt(u32),
    /// Floating-point (often a probability, ratio, or curve parameter).
    Float(f64),
    /// String (often a mode name or symbolic tag).
    Str(String),
    /// A nested expression evaluated upstream; transforms that need to recurse
    /// into the DSL evaluator carry the original `Expr` in this variant.
    /// (`String` rather than `dyn Any` so the registry stays serde-friendly
    /// and `neume-transform` doesn't depend on `neume-dsl`.)
    Expr(String),
    /// A symbol literal (e.g. `:above`, `:breathe`, `:onset`). Used by
    /// transforms that accept enum-like tags.
    Symbol(String),
    /// A homogeneous list of arguments. Used by transforms like `accent`
    /// (list of beat offsets) and `ghost` (list of positions).
    List(Vec<PatternTransformArg>),
    /// A fixed-size tuple of arguments. Used by transforms like `push_pull`
    /// whose primary argument is a list of `(beat_index, offset)` pairs.
    Tuple(Vec<PatternTransformArg>),
}

/// Canonical ordered key for a [`PatternTransformArg`].
///
/// Registry arguments intentionally retain ordinary `f64` semantics and
/// therefore cannot implement `Ord`. Sequential stochastic processes use this
/// wrapper as their alphabet key: floats are represented by their exact IEEE
/// bit pattern and nested values are ordered recursively.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PatternTransformArgKey {
    /// Signed integer.
    Int(i32),
    /// Unsigned integer.
    UInt(u32),
    /// Exact IEEE-754 bit pattern.
    Float(u64),
    /// String argument.
    Str(String),
    /// Opaque expression source.
    Expr(String),
    /// Symbol argument.
    Symbol(String),
    /// Ordered homogeneous list.
    List(Vec<PatternTransformArgKey>),
    /// Ordered tuple.
    Tuple(Vec<PatternTransformArgKey>),
}

impl From<&PatternTransformArg> for PatternTransformArgKey {
    fn from(argument: &PatternTransformArg) -> Self {
        match argument {
            PatternTransformArg::Int(value) => Self::Int(*value),
            PatternTransformArg::UInt(value) => Self::UInt(*value),
            PatternTransformArg::Float(value) => Self::Float(value.to_bits()),
            PatternTransformArg::Str(value) => Self::Str(value.clone()),
            PatternTransformArg::Expr(value) => Self::Expr(value.clone()),
            PatternTransformArg::Symbol(value) => Self::Symbol(value.clone()),
            PatternTransformArg::List(values) => {
                Self::List(values.iter().map(Self::from).collect())
            }
            PatternTransformArg::Tuple(values) => {
                Self::Tuple(values.iter().map(Self::from).collect())
            }
        }
    }
}

#[cfg(test)]
mod transform_arg_key_tests {
    use std::collections::BTreeSet;

    use super::{PatternTransformArg, PatternTransformArgKey};

    #[test]
    fn canonical_key_preserves_float_bits_and_nested_structure() {
        let negative_zero = PatternTransformArgKey::from(&PatternTransformArg::Float(-0.0));
        let positive_zero = PatternTransformArgKey::from(&PatternTransformArg::Float(0.0));
        assert_ne!(negative_zero, positive_zero);

        let keys = [
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::Symbol("transpose".to_owned()),
                PatternTransformArg::Int(7),
            ]),
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::Symbol("transpose".to_owned()),
                PatternTransformArg::Int(12),
            ]),
        ]
        .iter()
        .map(PatternTransformArgKey::from)
        .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), 2);
    }
}

/// Context every transform application receives.
#[derive(Clone)]
pub struct PatternTransformContext {
    /// The current input pattern's declared span.
    pub span: Ticks,
    /// Pointed, grouped cycle active at this application.
    pub cycle: CycleForm,
    /// Pulses per quarter note.
    pub ppq: u32,
    /// Default MIDI channel for the current voice.
    pub channel: u8,
    /// Voice name for diagnostics.
    pub voice_name: String,
    /// Piece and voice seed prefix shared by stochastic transforms.
    pub seed_path: SeedPath,
    /// Statement-order occurrence of this transform application.
    pub seed_occurrence: u64,
    /// Explicit `seed = N` override supplied by the DSL call.
    pub seed_override: Option<u64>,
    /// Harmonic field selected by a context-taking transform such as `chord`.
    pub harmonic_context: Option<Arc<dyn HarmonicContext + Send + Sync>>,
}

impl std::fmt::Debug for PatternTransformContext {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PatternTransformContext")
            .field("span", &self.span)
            .field("cycle", &self.cycle)
            .field("ppq", &self.ppq)
            .field("channel", &self.channel)
            .field("voice_name", &self.voice_name)
            .field("seed_path", &self.seed_path)
            .field("seed_occurrence", &self.seed_occurrence)
            .field("seed_override", &self.seed_override)
            .field(
                "harmonic_context",
                &self.harmonic_context.as_ref().map(|context| context.name()),
            )
            .finish()
    }
}

impl PatternTransformContext {
    /// Authoritative ticks per bar from the active cycle.
    #[must_use]
    pub fn bar_ticks(&self) -> Ticks {
        self.cycle.cycle_ticks()
    }

    /// Derive the seed for one stochastic transform invocation.
    ///
    /// Explicit positional or keyword seeds retain their direct
    /// `ChaCha8Rng::seed_from_u64` meaning. An unseeded transform is deterministic
    /// under the piece seed and is isolated by transform name and occurrence.
    #[must_use]
    pub fn stochastic_seed(&self, transform_name: &str, positional: Option<u64>) -> u64 {
        positional
            .or(self.seed_override)
            .unwrap_or_else(|| self.stochastic_path(transform_name).draw_u64())
    }

    /// Return whether this invocation has an explicit seed override.
    #[must_use]
    pub fn explicit_seed(&self, positional: Option<u64>) -> Option<u64> {
        positional.or(self.seed_override)
    }

    /// Derive the hierarchical path for one stochastic transform invocation.
    #[must_use]
    pub fn stochastic_path(&self, transform_name: &str) -> SeedPath {
        self.seed_path
            .child(SeedLabel::Name(transform_name.to_owned()))
            .child(SeedLabel::Index(self.seed_occurrence))
    }
}

/// Errors raised by transform application.
#[derive(Debug, Error)]
pub enum PatternTransformError {
    /// A registry entry did not have a valid stable transform name.
    #[error("invalid pattern transform name `{name}`: {message}")]
    InvalidName {
        /// Rejected name.
        name: String,
        /// Stable-name validation diagnostic.
        message: String,
    },
    /// The transform name is not in the registry.
    #[error("unknown pattern transform `{name}`")]
    Unknown {
        /// The unknown transform name.
        name: String,
    },
    /// An argument is missing or of the wrong type.
    #[error("pattern transform `{transform}`: argument {position}: {message}")]
    BadArg {
        /// The transform being applied.
        transform: String,
        /// 0-based argument position.
        position: usize,
        /// Human-readable reason.
        message: String,
    },
    /// The transform cannot be applied for an instance-specific reason.
    #[error("pattern transform `{transform}`: {message}")]
    Inapplicable {
        /// The transform being applied.
        transform: String,
        /// Human-readable reason.
        message: String,
    },
}

/// A pattern-transforming transform.
///
/// Implementations are stateless; the entire input is `(p, args, ctx)` and
/// the output is `(new_pattern, new_span)`. The trait is object-safe so
/// instances live in the registry as `Arc<dyn PatternTransform>`.
pub trait PatternTransform: Send + Sync {
    /// The transform name (the key used by [`PatternTransformRegistry::get`]).
    fn name(&self) -> &str;

    /// Apply the transform to a pattern.
    ///
    /// # Errors
    ///
    /// Returns [`PatternTransformError::BadArg`] when arguments are missing or of the
    /// wrong type, or [`PatternTransformError::Inapplicable`] when the transform cannot
    /// transform the supplied pattern.
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError>;
}

/// Registry of named transforms.
///
/// Built-in transforms are populated by [`Self::default`]; user-defined transforms
/// are added via [`Self::insert`] at parse time.
#[derive(Default)]
pub struct PatternTransformRegistry {
    entries: BTreeMap<TransformName, Arc<dyn PatternTransform>>,
}

impl PatternTransformRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Register a transform under a validated [`TransformName`].
    ///
    /// Replaces and returns any existing entry with the same stable name.
    pub fn insert(
        &mut self,
        transform: Arc<dyn PatternTransform>,
    ) -> Result<Option<Arc<dyn PatternTransform>>, PatternTransformError> {
        let text = transform.name().to_owned();
        let name = TransformName::new(text.clone()).map_err(|error| invalid_name(text, error))?;
        Ok(self.entries.insert(name, transform))
    }

    /// Look up a transform by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<dyn PatternTransform>> {
        let name = TransformName::new(name.to_owned()).ok()?;
        self.entries.get(&name)
    }

    /// Apply the named transform.
    ///
    /// # Errors
    ///
    /// Returns [`PatternTransformError::Unknown`] if the name is not in the registry;
    /// otherwise forwards the result of [`PatternTransform::apply`].
    pub fn apply(
        &self,
        name: &str,
        p: &Pattern<MidiEvent>,
        args: &[PatternTransformArg],
        ctx: &PatternTransformContext,
    ) -> Result<(Pattern<MidiEvent>, Ticks), PatternTransformError> {
        let transform = self
            .get(name)
            .ok_or_else(|| PatternTransformError::Unknown {
                name: name.to_owned(),
            })?;
        transform.apply(p, args, ctx)
    }

    /// Number of registered transforms.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` iff no transforms are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate registered transform names (alphabetical).
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.entries
            .keys()
            .map(|name| name.as_str().to_owned())
            .collect()
    }

    /// Iterate validated transform names in stable alphabetical order.
    pub fn registered_names(&self) -> impl ExactSizeIterator<Item = &TransformName> {
        self.entries.keys()
    }
}

fn invalid_name(name: String, error: TransformError) -> PatternTransformError {
    PatternTransformError::InvalidName {
        name,
        message: error.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Helper functions for argument extraction. Each `expect_*` returns either
// the parsed value or a `PatternTransformError::BadArg` for a uniform diagnostic.
// ---------------------------------------------------------------------------

/// Extract a signed integer at position `pos`, with diagnostic on failure.
///
/// # Errors
///
/// Returns `PatternTransformError::BadArg` when the argument is missing or not an int.
pub fn expect_i32(
    args: &[PatternTransformArg],
    pos: usize,
    transform: &str,
) -> Result<i32, PatternTransformError> {
    match args.get(pos) {
        Some(PatternTransformArg::Int(n)) => Ok(*n),
        Some(PatternTransformArg::UInt(n)) => {
            Ok(
                i32::try_from(*n).map_err(|_| PatternTransformError::BadArg {
                    transform: transform.to_owned(),
                    position: pos,
                    message: format!("value {n} does not fit in i32"),
                })?,
            )
        }
        Some(PatternTransformArg::Float(f)) => Ok(*f as i32),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: pos,
            message: format!("expected i32, got {other:?}"),
        }),
    }
}

/// Extract an unsigned integer at position `pos`.
///
/// # Errors
///
/// Returns `PatternTransformError::BadArg` when the argument is missing, negative, or not
/// an integer.
pub fn expect_u32(
    args: &[PatternTransformArg],
    pos: usize,
    transform: &str,
) -> Result<u32, PatternTransformError> {
    match args.get(pos) {
        Some(PatternTransformArg::UInt(n)) => Ok(*n),
        Some(PatternTransformArg::Int(n)) if *n >= 0 => Ok(*n as u32),
        Some(PatternTransformArg::Float(f)) if *f >= 0.0 => Ok(*f as u32),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: pos,
            message: format!("expected u32, got {other:?}"),
        }),
    }
}

/// Extract an `f64` at position `pos`.
///
/// # Errors
///
/// Returns `PatternTransformError::BadArg` when the argument is missing or not numeric.
pub fn expect_f64(
    args: &[PatternTransformArg],
    pos: usize,
    transform: &str,
) -> Result<f64, PatternTransformError> {
    match args.get(pos) {
        Some(PatternTransformArg::Float(f)) => Ok(*f),
        Some(PatternTransformArg::Int(n)) => Ok(f64::from(*n)),
        Some(PatternTransformArg::UInt(n)) => Ok(f64::from(*n)),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: pos,
            message: format!("expected f64, got {other:?}"),
        }),
    }
}

/// Extract an optional `u64` (e.g. a seed) at position `pos`.
#[must_use]
pub fn opt_u64(args: &[PatternTransformArg], pos: usize) -> Option<u64> {
    match args.get(pos)? {
        PatternTransformArg::UInt(n) => Some(u64::from(*n)),
        PatternTransformArg::Int(n) if *n >= 0 => Some(*n as u64),
        PatternTransformArg::Float(f) if *f >= 0.0 => Some(*f as u64),
        _ => None,
    }
}

/// Extract an optional `i64` at position `pos`.
#[must_use]
pub fn opt_i64(args: &[PatternTransformArg], pos: usize) -> Option<i64> {
    match args.get(pos)? {
        PatternTransformArg::Int(n) => Some(i64::from(*n)),
        PatternTransformArg::UInt(n) => Some(i64::from(*n)),
        PatternTransformArg::Float(f) => Some(*f as i64),
        _ => None,
    }
}

/// Extract an optional `f64` at position `pos`.
#[must_use]
pub fn opt_f64(args: &[PatternTransformArg], pos: usize) -> Option<f64> {
    match args.get(pos)? {
        PatternTransformArg::Float(f) => Some(*f),
        PatternTransformArg::Int(n) => Some(f64::from(*n)),
        PatternTransformArg::UInt(n) => Some(f64::from(*n)),
        _ => None,
    }
}

/// Extract a [`PatternTransformArg::Symbol`] at position `pos`.
///
/// # Errors
///
/// Returns `PatternTransformError::BadArg` when the argument is missing or not a symbol.
pub fn expect_symbol<'a>(
    args: &'a [PatternTransformArg],
    pos: usize,
    transform: &str,
) -> Result<&'a str, PatternTransformError> {
    match args.get(pos) {
        Some(PatternTransformArg::Symbol(s)) => Ok(s.as_str()),
        Some(PatternTransformArg::Str(s)) => Ok(s.as_str()),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: pos,
            message: format!("expected Symbol, got {other:?}"),
        }),
    }
}

/// Optional symbol at position `pos`, returning `None` rather than an error
/// if the position is absent or non-symbolic. Useful for transforms with
/// defaultable enum-style arguments.
#[must_use]
pub fn opt_symbol<'a>(args: &'a [PatternTransformArg], pos: usize) -> Option<&'a str> {
    match args.get(pos)? {
        PatternTransformArg::Symbol(s) | PatternTransformArg::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

/// Extract a [`PatternTransformArg::List`] at position `pos` as a slice of arguments.
///
/// # Errors
///
/// Returns `PatternTransformError::BadArg` when the argument is missing or not a list.
pub fn expect_list<'a>(
    args: &'a [PatternTransformArg],
    pos: usize,
    transform: &str,
) -> Result<&'a [PatternTransformArg], PatternTransformError> {
    match args.get(pos) {
        Some(PatternTransformArg::List(items)) => Ok(items.as_slice()),
        other => Err(PatternTransformError::BadArg {
            transform: transform.to_owned(),
            position: pos,
            message: format!("expected List, got {other:?}"),
        }),
    }
}

/// Optional list at position `pos`, returning an empty slice if absent.
#[must_use]
pub fn opt_list<'a>(args: &'a [PatternTransformArg], pos: usize) -> &'a [PatternTransformArg] {
    match args.get(pos) {
        Some(PatternTransformArg::List(items)) => items.as_slice(),
        _ => &[],
    }
}
