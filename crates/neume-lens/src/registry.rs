//! `Lens` trait and `LensRegistry` for trait-based dispatch of pattern
//! transformations.
//!
//! Each built-in transformation registers as a `Lens` instance whose `apply`
//! method parses its expected arguments from a `&[LensArg]` slice and returns
//! the transformed pattern. User-defined short-form and long-form lenses are
//! registered into the same registry at parse time.
//!
//! Stochastic lenses without an explicit seed are deterministic under
//! [`LensCtx::seed_path`]. This intentionally replaces their thread-random
//! fallback. An explicit positional seed or `seed = N` keeps the direct
//! integer-seeded stream, while path-derived calls are isolated by lens name
//! and occurrence. Per-cycle expansion reserves [`SeedLabel::Index`] for the
//! cycle number.

use neume_core::ticks::Ticks;
use neume_core::{CycleForm, HarmonicContext, MidiEvent, Pattern};
use neume_stoch::{SeedLabel, SeedPath};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

/// One argument to a lens application, in the typed form the registry
/// dispatches over.
///
/// The DSL evaluator translates `Expr` argument values into `LensArg`s
/// before calling `Lens::apply`; this keeps `neume-lens` decoupled from the
/// DSL's expression AST.
#[derive(Debug, Clone, PartialEq)]
pub enum LensArg {
    /// Signed integer (often a semitone count, bar count, or tick delta).
    Int(i32),
    /// Unsigned integer (often a count, channel number, or pixel count).
    UInt(u32),
    /// Floating-point (often a probability, ratio, or curve parameter).
    Float(f64),
    /// String (often a mode name or symbolic tag).
    Str(String),
    /// A nested expression evaluated upstream; lenses that need to recurse
    /// into the DSL evaluator carry the original `Expr` in this variant.
    /// (`String` rather than `dyn Any` so the registry stays serde-friendly
    /// and `neume-lens` doesn't depend on `neume-dsl`.)
    Expr(String),
    /// A symbol literal (e.g. `:above`, `:breathe`, `:onset`). Used by
    /// lenses that accept enum-like tags.
    Symbol(String),
    /// A homogeneous list of arguments. Used by lenses like `accent`
    /// (list of beat offsets) and `ghost` (list of positions).
    List(Vec<LensArg>),
    /// A fixed-size tuple of arguments. Used by lenses like `push_pull`
    /// whose primary argument is a list of `(beat_index, offset)` pairs.
    Tuple(Vec<LensArg>),
}

/// Canonical ordered key for a [`LensArg`].
///
/// Registry arguments intentionally retain ordinary `f64` semantics and
/// therefore cannot implement `Ord`. Sequential stochastic processes use this
/// wrapper as their alphabet key: floats are represented by their exact IEEE
/// bit pattern and nested values are ordered recursively.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LensArgKey {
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
    List(Vec<LensArgKey>),
    /// Ordered tuple.
    Tuple(Vec<LensArgKey>),
}

impl From<&LensArg> for LensArgKey {
    fn from(argument: &LensArg) -> Self {
        match argument {
            LensArg::Int(value) => Self::Int(*value),
            LensArg::UInt(value) => Self::UInt(*value),
            LensArg::Float(value) => Self::Float(value.to_bits()),
            LensArg::Str(value) => Self::Str(value.clone()),
            LensArg::Expr(value) => Self::Expr(value.clone()),
            LensArg::Symbol(value) => Self::Symbol(value.clone()),
            LensArg::List(values) => Self::List(values.iter().map(Self::from).collect()),
            LensArg::Tuple(values) => Self::Tuple(values.iter().map(Self::from).collect()),
        }
    }
}

#[cfg(test)]
mod lens_arg_key_tests {
    use std::collections::BTreeSet;

    use super::{LensArg, LensArgKey};

    #[test]
    fn canonical_key_preserves_float_bits_and_nested_structure() {
        let negative_zero = LensArgKey::from(&LensArg::Float(-0.0));
        let positive_zero = LensArgKey::from(&LensArg::Float(0.0));
        assert_ne!(negative_zero, positive_zero);

        let keys = [
            LensArg::Tuple(vec![
                LensArg::Symbol("transpose".to_owned()),
                LensArg::Int(7),
            ]),
            LensArg::Tuple(vec![
                LensArg::Symbol("transpose".to_owned()),
                LensArg::Int(12),
            ]),
        ]
        .iter()
        .map(LensArgKey::from)
        .collect::<BTreeSet<_>>();
        assert_eq!(keys.len(), 2);
    }
}

/// Context every lens application receives.
#[derive(Clone)]
pub struct LensCtx {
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
    /// Piece and voice seed prefix shared by stochastic lenses.
    pub seed_path: SeedPath,
    /// Statement-order occurrence of this lens application.
    pub seed_occurrence: u64,
    /// Explicit `seed = N` override supplied by the DSL call.
    pub seed_override: Option<u64>,
    /// Harmonic field selected by a context-taking lens such as `chord`.
    pub harmonic_context: Option<Arc<dyn HarmonicContext + Send + Sync>>,
}

impl std::fmt::Debug for LensCtx {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LensCtx")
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

impl LensCtx {
    /// Authoritative ticks per bar from the active cycle.
    #[must_use]
    pub fn bar_ticks(&self) -> Ticks {
        self.cycle.cycle_ticks()
    }

    /// Derive the seed for one stochastic lens invocation.
    ///
    /// Explicit positional or keyword seeds retain their direct
    /// `ChaCha8Rng::seed_from_u64` meaning. An unseeded lens is deterministic
    /// under the piece seed and is isolated by lens name and occurrence.
    #[must_use]
    pub fn stochastic_seed(&self, lens_name: &str, positional: Option<u64>) -> u64 {
        positional
            .or(self.seed_override)
            .unwrap_or_else(|| self.stochastic_path(lens_name).draw_u64())
    }

    /// Return whether this invocation has an explicit seed override.
    #[must_use]
    pub fn explicit_seed(&self, positional: Option<u64>) -> Option<u64> {
        positional.or(self.seed_override)
    }

    /// Derive the hierarchical path for one stochastic lens invocation.
    #[must_use]
    pub fn stochastic_path(&self, lens_name: &str) -> SeedPath {
        self.seed_path
            .child(SeedLabel::Name(lens_name.to_owned()))
            .child(SeedLabel::Index(self.seed_occurrence))
    }
}

/// Errors raised by lens application.
#[derive(Debug, Error)]
pub enum LensError {
    /// The lens name is not in the registry.
    #[error("unknown lens `{name}`")]
    Unknown {
        /// The unknown lens name.
        name: String,
    },
    /// An argument is missing or of the wrong type.
    #[error("lens `{lens}`: argument {position}: {message}")]
    BadArg {
        /// The lens being applied.
        lens: String,
        /// 0-based argument position.
        position: usize,
        /// Human-readable reason.
        message: String,
    },
    /// The lens cannot be applied to this pattern for an instance-specific
    /// reason (e.g., a long-form lens whose source schema doesn't match).
    #[error("lens `{lens}`: {message}")]
    Inapplicable {
        /// The lens being applied.
        lens: String,
        /// Human-readable reason.
        message: String,
    },
}

/// A pattern-transforming lens.
///
/// Implementations are stateless; the entire input is `(p, args, ctx)` and
/// the output is `(new_pattern, new_span)`. The trait is object-safe so
/// instances live in the registry as `Arc<dyn Lens>`.
pub trait Lens: Send + Sync {
    /// The lens name (the key used by [`LensRegistry::get`]).
    fn name(&self) -> &str;

    /// Apply the lens to a pattern.
    ///
    /// # Errors
    ///
    /// Returns [`LensError::BadArg`] when arguments are missing or of the
    /// wrong type, or [`LensError::Inapplicable`] when the lens cannot
    /// transform the supplied pattern.
    fn apply(
        &self,
        p: &Pattern<MidiEvent>,
        args: &[LensArg],
        ctx: &LensCtx,
    ) -> Result<(Pattern<MidiEvent>, Ticks), LensError>;
}

/// Registry of named lenses.
///
/// Built-in lenses are populated by [`Self::default`]; user-defined lenses
/// are added via [`Self::insert`] at parse time.
#[derive(Default)]
pub struct LensRegistry {
    entries: HashMap<String, Arc<dyn Lens>>,
}

impl LensRegistry {
    /// Construct an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Register a lens. Replaces any existing entry of the same name.
    pub fn insert(&mut self, lens: Arc<dyn Lens>) {
        let name = lens.name().to_owned();
        self.entries.insert(name, lens);
    }

    /// Look up a lens by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Arc<dyn Lens>> {
        self.entries.get(name)
    }

    /// Apply the named lens.
    ///
    /// # Errors
    ///
    /// Returns [`LensError::Unknown`] if the name is not in the registry;
    /// otherwise forwards the result of [`Lens::apply`].
    pub fn apply(
        &self,
        name: &str,
        p: &Pattern<MidiEvent>,
        args: &[LensArg],
        ctx: &LensCtx,
    ) -> Result<(Pattern<MidiEvent>, Ticks), LensError> {
        let lens = self.get(name).ok_or_else(|| LensError::Unknown {
            name: name.to_owned(),
        })?;
        lens.apply(p, args, ctx)
    }

    /// Number of registered lenses.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` iff no lenses are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate registered lens names (alphabetical).
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.entries.keys().cloned().collect();
        names.sort();
        names
    }
}

// ---------------------------------------------------------------------------
// Helper functions for argument extraction. Each `expect_*` returns either
// the parsed value or a `LensError::BadArg` for a uniform diagnostic.
// ---------------------------------------------------------------------------

/// Extract a signed integer at position `pos`, with diagnostic on failure.
///
/// # Errors
///
/// Returns `LensError::BadArg` when the argument is missing or not an int.
pub fn expect_i32(args: &[LensArg], pos: usize, lens: &str) -> Result<i32, LensError> {
    match args.get(pos) {
        Some(LensArg::Int(n)) => Ok(*n),
        Some(LensArg::UInt(n)) => Ok(i32::try_from(*n).map_err(|_| LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("value {n} does not fit in i32"),
        })?),
        Some(LensArg::Float(f)) => Ok(*f as i32),
        other => Err(LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("expected i32, got {other:?}"),
        }),
    }
}

/// Extract an unsigned integer at position `pos`.
///
/// # Errors
///
/// Returns `LensError::BadArg` when the argument is missing, negative, or not
/// an integer.
pub fn expect_u32(args: &[LensArg], pos: usize, lens: &str) -> Result<u32, LensError> {
    match args.get(pos) {
        Some(LensArg::UInt(n)) => Ok(*n),
        Some(LensArg::Int(n)) if *n >= 0 => Ok(*n as u32),
        Some(LensArg::Float(f)) if *f >= 0.0 => Ok(*f as u32),
        other => Err(LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("expected u32, got {other:?}"),
        }),
    }
}

/// Extract an `f64` at position `pos`.
///
/// # Errors
///
/// Returns `LensError::BadArg` when the argument is missing or not numeric.
pub fn expect_f64(args: &[LensArg], pos: usize, lens: &str) -> Result<f64, LensError> {
    match args.get(pos) {
        Some(LensArg::Float(f)) => Ok(*f),
        Some(LensArg::Int(n)) => Ok(f64::from(*n)),
        Some(LensArg::UInt(n)) => Ok(f64::from(*n)),
        other => Err(LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("expected f64, got {other:?}"),
        }),
    }
}

/// Extract an optional `u64` (e.g. a seed) at position `pos`.
#[must_use]
pub fn opt_u64(args: &[LensArg], pos: usize) -> Option<u64> {
    match args.get(pos)? {
        LensArg::UInt(n) => Some(u64::from(*n)),
        LensArg::Int(n) if *n >= 0 => Some(*n as u64),
        LensArg::Float(f) if *f >= 0.0 => Some(*f as u64),
        _ => None,
    }
}

/// Extract an optional `i64` at position `pos`.
#[must_use]
pub fn opt_i64(args: &[LensArg], pos: usize) -> Option<i64> {
    match args.get(pos)? {
        LensArg::Int(n) => Some(i64::from(*n)),
        LensArg::UInt(n) => Some(i64::from(*n)),
        LensArg::Float(f) => Some(*f as i64),
        _ => None,
    }
}

/// Extract an optional `f64` at position `pos`.
#[must_use]
pub fn opt_f64(args: &[LensArg], pos: usize) -> Option<f64> {
    match args.get(pos)? {
        LensArg::Float(f) => Some(*f),
        LensArg::Int(n) => Some(f64::from(*n)),
        LensArg::UInt(n) => Some(f64::from(*n)),
        _ => None,
    }
}

/// Extract a [`LensArg::Symbol`] at position `pos`.
///
/// # Errors
///
/// Returns `LensError::BadArg` when the argument is missing or not a symbol.
pub fn expect_symbol<'a>(
    args: &'a [LensArg],
    pos: usize,
    lens: &str,
) -> Result<&'a str, LensError> {
    match args.get(pos) {
        Some(LensArg::Symbol(s)) => Ok(s.as_str()),
        Some(LensArg::Str(s)) => Ok(s.as_str()),
        other => Err(LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("expected Symbol, got {other:?}"),
        }),
    }
}

/// Optional symbol at position `pos`, returning `None` rather than an error
/// if the position is absent or non-symbolic. Useful for lenses with
/// defaultable enum-style arguments.
#[must_use]
pub fn opt_symbol<'a>(args: &'a [LensArg], pos: usize) -> Option<&'a str> {
    match args.get(pos)? {
        LensArg::Symbol(s) | LensArg::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

/// Extract a [`LensArg::List`] at position `pos` as a slice of arguments.
///
/// # Errors
///
/// Returns `LensError::BadArg` when the argument is missing or not a list.
pub fn expect_list<'a>(
    args: &'a [LensArg],
    pos: usize,
    lens: &str,
) -> Result<&'a [LensArg], LensError> {
    match args.get(pos) {
        Some(LensArg::List(items)) => Ok(items.as_slice()),
        other => Err(LensError::BadArg {
            lens: lens.to_owned(),
            position: pos,
            message: format!("expected List, got {other:?}"),
        }),
    }
}

/// Optional list at position `pos`, returning an empty slice if absent.
#[must_use]
pub fn opt_list<'a>(args: &'a [LensArg], pos: usize) -> &'a [LensArg] {
    match args.get(pos) {
        Some(LensArg::List(items)) => items.as_slice(),
        _ => &[],
    }
}
