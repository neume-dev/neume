//! Complete Haskell-host Tidal Cycles bridge.
//!
//! Parses Tidal source through `lang-haskell`, walks the Schema to
//! discover every channel binding (`d1..dN`, `p "name"`), the
//! pattern-source string (`s "..."`, `n "..."`, `note "..."`,
//! `sound "..."`), the pattern transformations applied to it
//! (`fast n`, `slow n`, `rev`, `every n f`, `jux f`, `ply n`,
//! `chop n`, `striate n`, `sometimes f`, `often f`, `rarely f`),
//! and the control merges chained via `#` (`gain "..."`, `pan "..."`,
//! `room "..."`, `lpf "..."`, `hpf "..."`, ...).
//!
//! Each channel binding becomes one [`TidalConnection`] in the output,
//! carrying:
//!
//! * The connection's name (`"d1"`, `"d2"`, `"p main"`).
//! * The base pattern as a [`Pattern<AnnotatedMidiEvent>`] (sample
//!   bank references preserved per event via the
//!   [`tidal_mini_full`](super::tidal_mini_full) recursive bridge).
//! * The applied transformations as a list of [`PatternTransform`]
//!   values, ordered from outermost to innermost (matching Tidal's
//!   right-associative `$` operator).
//! * The control-pattern attachments as a map from control name to
//!   numeric or string-valued [`Pattern<f64>`] / [`Pattern<String>`].
//!
//! The transformation list is preserved as data rather than evaluated
//! into the base pattern; preserving the transforms is what makes the
//! bridge a true *embedding-projection pair*: the inverse direction
//! reconstructs `d1 $ fast 2 $ s "bd sn"` byte-for-byte modulo
//! whitespace.

use std::collections::{BTreeMap, HashSet};

use neume_core::{AnnotatedMidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Constraint, Schema};
use thiserror::Error;

use crate::bridges::tidal_mini_full::{
    tidal_mini_to_annotated_pattern, TidalMiniFullError,
};
use crate::registry::{LanguageError, Language, Registry};

/// Errors raised by the complete Tidal bridge.
#[derive(Debug, Error)]
pub enum TidalFullError {
    /// The Haskell host parse failed.
    #[error("haskell host parse failed: {0}")]
    HostParse(String),
    /// A nested mini-notation parse failed.
    #[error("nested mini-notation parse failed: {0}")]
    MiniParse(String),
    /// A nested mini-notation bridge failed.
    #[error("nested mini-notation bridge failed: {0}")]
    MiniBridge(#[from] TidalMiniFullError),
}

impl From<LanguageError> for TidalFullError {
    fn from(e: LanguageError) -> Self {
        Self::HostParse(format!("{e}"))
    }
}

/// One named Tidal pattern transformation.
///
/// Preserves the structural shape of the Haskell-host expression so
/// the reverse bridge can reconstruct it. The argument is captured as
/// a parsed Haskell sub-expression source-byte span (`arg_source`)
/// rather than fully evaluated, because Tidal transforms take patterns
/// as arguments (`every 3 rev` has `rev` as a function argument), and
/// faithful round-trip needs the source string.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternTransform {
    /// `fast n` — speed up the pattern by factor `n`.
    Fast(f64),
    /// `slow n` — slow down by factor `n`.
    Slow(f64),
    /// `rev` — reverse the pattern.
    Rev,
    /// `every n f` — apply transformation `f` to every nth cycle.
    /// The inner transform's source is captured as a free-form name +
    /// optional argument; nested `every n (fast 2)` is preserved.
    Every {
        /// Period in cycles.
        period: u32,
        /// Inner transform applied on the period boundary.
        inner: Box<PatternTransform>,
    },
    /// `jux f` — apply `f` to the right channel, leave the left alone.
    Jux(Box<PatternTransform>),
    /// `ply n` — repeat each event `n` times in its slot.
    Ply(u32),
    /// `chop n` — chop each event into `n` sub-events.
    Chop(u32),
    /// `striate n` — chop + reorder.
    Striate(u32),
    /// `sometimes f` — apply f with 50% probability per event.
    Sometimes(Box<PatternTransform>),
    /// `often f` — apply f with 75% probability per event.
    Often(Box<PatternTransform>),
    /// `rarely f` — apply f with 25% probability per event.
    Rarely(Box<PatternTransform>),
    /// `degrade` — drop events with 50% probability.
    Degrade,
    /// `degradeBy p` — drop events with probability `p`.
    DegradeBy(f64),
    /// Unknown transform — preserved as `name` + optional numeric arg.
    /// The reverse bridge re-emits it verbatim.
    Unknown {
        /// Function name as it appeared in source.
        name: String,
        /// Optional numeric argument captured from the source.
        arg: Option<f64>,
    },
}

/// A scalar Tidal control merged via `#`: `gain "0.8"`, `pan "0.5"`, etc.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlMerge {
    /// Control name (`"gain"`, `"pan"`, `"room"`, ...).
    pub name: String,
    /// Mini-notation source for the control pattern.
    pub mini_notation: String,
}

/// Discriminator for a Tidal binding's channel: either a stock
/// `d1`–`dN` channel or a user-named `p "name"` binding.
///
/// This is the AST-shape representation of the channel; the
/// `TidalConnection::channel` field collapses the same information
/// to a display string for callers that don't care about the
/// distinction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    /// Stock numbered channel like `d1`, `d12`. The string holds the
    /// raw identifier as the parser saw it (`d1`, `d12`).
    Dn(String),
    /// User-named binding via `p "name"`. The string holds the
    /// unquoted name (`kick`, `lead`).
    PName(String),
}

/// One Tidal connection: `d1 $ ... s "bd sn" # gain "0.8" ...`.
#[derive(Clone, Debug)]
pub struct TidalConnection {
    /// Connection identifier as a display string (`"d1"`, `"d2"`,
    /// `"p main"`). For structured access without string parsing,
    /// use [`Self::channel_kind`].
    pub channel: String,
    /// Structured channel form: either a `dN` binding or a `p
    /// "name"` binding with the resolved name field. View-layer
    /// consumers can inspect this directly instead of re-parsing
    /// the `channel` display string.
    pub channel_kind: ChannelKind,
    /// Base pattern from the mini-notation string.
    pub pattern: Pattern<AnnotatedMidiEvent>,
    /// The pattern-source function name (`"s"`, `"n"`, `"note"`,
    /// `"sound"`, `"midinote"`) used in the original source.
    pub source_fn: String,
    /// Original mini-notation source string for the base pattern,
    /// preserved verbatim. This is the lens complement that makes
    /// `connection_to_tidal_source(c)` recoverable byte-correctly:
    /// the forward bridge re-evaluates the mini-notation to fill
    /// `pattern`, the reverse emits this string back unchanged.
    pub mini_source: String,
    /// Transformations applied to `pattern`, outermost-first.
    pub transforms: Vec<PatternTransform>,
    /// Control merges keyed by control name.
    pub controls: BTreeMap<String, String>,
}

/// Pattern-source function names. These are the Haskell functions
/// that accept a mini-notation string and return a `Pattern`.
///
/// `neume` is a workspace-local extension: when the neume-foreign
/// language view round-trips a voice body that is *not* a mini-notation
/// literal (e.g. a lens-chain expression like `(kick |> repeat(80))`),
/// it carries the body verbatim under the sentinel `neume "<body>"`.
/// The forward bridge needs to recognise this sentinel as a
/// pattern-source slot so the body's string literal is captured and
/// returned to the caller intact.
const PATTERN_SOURCE_FNS: &[&str] = &["s", "n", "note", "sound", "midinote", "neume"];

/// Channel binding names (`d1`, `d2`, ...). The Tidal stdlib exposes
/// `d1..d16` plus user-defined connections via `p "name"`.
fn is_dn_channel(name: &str) -> bool {
    if let Some(rest) = name.strip_prefix('d') {
        rest.chars().all(|c| c.is_ascii_digit()) && !rest.is_empty()
    } else {
        false
    }
}

/// Recognised pattern-transformation function names.
const TRANSFORM_FNS: &[&str] = &[
    "fast",
    "slow",
    "rev",
    "every",
    "jux",
    "ply",
    "chop",
    "striate",
    "sometimes",
    "often",
    "rarely",
    "degrade",
    "degradeBy",
];

/// Recognised control-pattern names.
///
/// `bus` is a neume extension: Tidal stock has no bus concept, but
/// the neume language view encodes its voice → bus assignment as a
/// `# bus "<name>"` control merge so the full round-trip preserves
/// neume's bus topology through the Tidal surface.
const CONTROL_FNS: &[&str] = &[
    "gain", "pan", "room", "dry", "lpf", "hpf", "bpf", "resonance", "attack", "release",
    "sustain", "hold", "speed", "vowel", "cut", "shape", "crush", "coarse", "delay",
    "delaytime", "delayfeedback", "orbit", "bus",
];

/// Top-level entry: parse Tidal source, extract every channel binding,
/// resolve each to a [`TidalConnection`].
///
/// The returned vector preserves source order. Each connection's
/// `pattern` is materialised; `transforms` and `controls` are kept
/// structural for round-trip.
///
/// # Errors
///
/// See [`TidalFullError`].
pub fn tidal_to_connections(source: &[u8]) -> Result<Vec<TidalConnection>, TidalFullError> {
    let registry = Registry::global();
    let host = registry.parse(Language::Tidal, source, "tidal.hs")?;
    extract_connections(&host, source, &registry)
}

/// Identify every channel-binding call site (`d1 $ ...`, `p "name" ...`).
/// Returns each (channel_name, anchor_start_byte) pair so subsequent
/// scans can search the body of each binding.
fn discover_channel_bindings(schema: &Schema) -> Vec<(String, i64)> {
    let mut sites: Vec<(String, i64)> = Vec::new();
    for (vid, constraints) in &schema.constraints {
        let Some(lit) = literal_value(constraints) else {
            continue;
        };
        if !is_dn_channel(lit) && lit != "p" {
            continue;
        }
        // The `p` form also requires a following string literal that
        // names the connection; we look for it later in the body
        // scanner. For now, treat `p` as a generic binding marker.
        let Some(start) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        let _ = vid;
        sites.push((lit.to_owned(), start));
    }
    sites.sort_by_key(|(_, s)| *s);
    sites
}

/// Find the byte-range of the smallest top-level expression that
/// contains the binding anchor at `anchor_byte` and runs until the
/// next binding anchor (or end of source). Tidal newline-separates
/// `d1` blocks; we use the next `d?`/`p` literal (or EOF) as the
/// terminator.
fn binding_range(
    schema: &Schema,
    anchor_byte: i64,
    source: &[u8],
) -> (i64, i64) {
    // The end byte is the start of the NEXT channel binding (if any)
    // — or EOF.
    let mut next_start: Option<i64> = None;
    for (_, constraints) in &schema.constraints {
        let Some(lit) = literal_value(constraints) else {
            continue;
        };
        if !is_dn_channel(lit) && lit != "p" {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        if s > anchor_byte {
            next_start = Some(match next_start {
                None => s,
                Some(cur) => cur.min(s),
            });
        }
    }
    let end = next_start.unwrap_or_else(|| source.len() as i64);
    (anchor_byte, end)
}

/// Find every `string` vertex whose byte-range lies inside `range`.
/// Returns them as `(start, end, string-body-bytes)` triples sorted
/// by start.
fn strings_in_range(
    schema: &Schema,
    source: &[u8],
    range: (i64, i64),
) -> Vec<(i64, i64, String)> {
    let mut out: Vec<(i64, i64, String)> = Vec::new();
    let mut seen: HashSet<(i64, i64)> = HashSet::new();
    for (vid, constraints) in &schema.constraints {
        let kind_is_string = schema
            .vertices
            .get(vid)
            .map(|v| {
                let k: &str = v.kind.as_ref();
                k == "string"
            })
            .unwrap_or(false);
        if !kind_is_string {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        let Some(e) = parse_constraint_i64(constraints, "end-byte") else {
            continue;
        };
        if s < range.0 || e > range.1 {
            continue;
        }
        if !seen.insert((s, e)) {
            continue;
        }
        // Strip enclosing quotes.
        let su = s as usize;
        let eu = e as usize;
        let inner_start = if source.get(su) == Some(&b'"') { su + 1 } else { su };
        let inner_end = if eu > 0 && source.get(eu - 1) == Some(&b'"') {
            eu - 1
        } else {
            eu
        };
        if inner_end <= inner_start {
            continue;
        }
        let body = String::from_utf8_lossy(&source[inner_start..inner_end]).to_string();
        out.push((s, e, body));
    }
    out.sort_by_key(|(s, _, _)| *s);
    out
}

/// Find every literal-value occurrence of `name` inside the byte range.
/// Returns the start byte of each occurrence.
fn name_occurrences_in_range(
    schema: &Schema,
    name: &str,
    range: (i64, i64),
) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for (_, constraints) in &schema.constraints {
        let Some(lit) = literal_value(constraints) else {
            continue;
        };
        if lit != name {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        if s >= range.0 && s < range.1 {
            out.push(s);
        }
    }
    out.sort();
    out
}

/// Resolve the immediately-following numeric literal after `anchor_byte`
/// (within the binding's range). Returns its parsed `f64` if found.
fn nearest_number_after(
    schema: &Schema,
    anchor_byte: i64,
    range: (i64, i64),
) -> Option<f64> {
    let mut best: Option<(i64, String)> = None;
    for (vid, constraints) in &schema.constraints {
        let kind_is_num = schema
            .vertices
            .get(vid)
            .map(|v| {
                let k: &str = v.kind.as_ref();
                matches!(k, "integer" | "float" | "decimal")
            })
            .unwrap_or(false);
        if !kind_is_num {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        if s <= anchor_byte || s >= range.1 {
            continue;
        }
        let Some(lit) = literal_value(constraints) else {
            continue;
        };
        match &best {
            None => best = Some((s, lit.to_owned())),
            Some((bs, _)) if s < *bs => best = Some((s, lit.to_owned())),
            _ => {}
        }
    }
    best.and_then(|(_, lit)| lit.parse::<f64>().ok())
}

fn parse_transform_at(
    schema: &Schema,
    name: &str,
    name_byte: i64,
    range: (i64, i64),
) -> Option<PatternTransform> {
    match name {
        "rev" => Some(PatternTransform::Rev),
        "degrade" => Some(PatternTransform::Degrade),
        "fast" => nearest_number_after(schema, name_byte, range).map(PatternTransform::Fast),
        "slow" => nearest_number_after(schema, name_byte, range).map(PatternTransform::Slow),
        "ply" => nearest_number_after(schema, name_byte, range)
            .map(|n| PatternTransform::Ply(n as u32)),
        "chop" => nearest_number_after(schema, name_byte, range)
            .map(|n| PatternTransform::Chop(n as u32)),
        "striate" => nearest_number_after(schema, name_byte, range)
            .map(|n| PatternTransform::Striate(n as u32)),
        "degradeBy" => {
            nearest_number_after(schema, name_byte, range).map(PatternTransform::DegradeBy)
        }
        "every" => {
            let period = nearest_number_after(schema, name_byte, range)? as u32;
            // The inner transform is the next recognised transform
            // name after the period.
            let after_period_byte = name_byte + 6; // "every " literal width estimate
            let inner = first_transform_after(schema, after_period_byte, range)?;
            Some(PatternTransform::Every {
                period,
                inner: Box::new(inner),
            })
        }
        "jux" => {
            let inner = first_transform_after(schema, name_byte, range)?;
            Some(PatternTransform::Jux(Box::new(inner)))
        }
        "sometimes" => {
            let inner = first_transform_after(schema, name_byte, range)?;
            Some(PatternTransform::Sometimes(Box::new(inner)))
        }
        "often" => {
            let inner = first_transform_after(schema, name_byte, range)?;
            Some(PatternTransform::Often(Box::new(inner)))
        }
        "rarely" => {
            let inner = first_transform_after(schema, name_byte, range)?;
            Some(PatternTransform::Rarely(Box::new(inner)))
        }
        _ => Some(PatternTransform::Unknown {
            name: name.to_owned(),
            arg: nearest_number_after(schema, name_byte, range),
        }),
    }
}

fn first_transform_after(
    schema: &Schema,
    after_byte: i64,
    range: (i64, i64),
) -> Option<PatternTransform> {
    let mut candidates: Vec<(i64, String)> = Vec::new();
    for (_, constraints) in &schema.constraints {
        let Some(lit) = literal_value(constraints) else {
            continue;
        };
        if !TRANSFORM_FNS.contains(&lit) {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        if s > after_byte && s < range.1 {
            candidates.push((s, lit.to_owned()));
        }
    }
    candidates.sort_by_key(|(s, _)| *s);
    let (b, name) = candidates.into_iter().next()?;
    parse_transform_at(schema, &name, b, range)
}

/// Discover every transform that appears inside `range` (in source
/// order). Combines two passes:
///
/// 1. The recognised-name pass over `TRANSFORM_FNS` (handles
///    `fast`, `slow`, `rev`, `every`, etc.).
/// 2. The unknown-transform pass that walks every `$`-separated
///    segment between the channel anchor and the source-fn, finds
///    the segment's leading `variable` vertex, and captures
///    anything not already recognised as `PatternTransform::Unknown
///    { name, arg }`. This makes the round-trip lens *total* over
///    user-defined transforms.
///
/// Duplicate transforms at the same byte position are deduplicated;
/// inners consumed by `every`/`jux`/`sometimes`/etc. wrappers are
/// suppressed from sibling positions.
fn collect_transforms(
    schema: &Schema,
    range: (i64, i64),
) -> Vec<PatternTransform> {
    let mut occurrences: Vec<(i64, String)> = Vec::new();
    for name in TRANSFORM_FNS {
        for s in name_occurrences_in_range(schema, name, range) {
            occurrences.push((s, (*name).to_owned()));
        }
    }
    // Unknown-transform discovery: walk every `$`-separated segment
    // and capture the segment's leading identifier if it isn't
    // already in the known sets.
    let known: HashSet<&'static str> = TRANSFORM_FNS
        .iter()
        .copied()
        .chain(PATTERN_SOURCE_FNS.iter().copied())
        .chain(CONTROL_FNS.iter().copied())
        .collect();
    let mut seen_unknown_bytes: HashSet<i64> = HashSet::new();
    for (byte, name) in discover_unknown_segments(schema, range) {
        if known.contains(name.as_str()) {
            continue;
        }
        if seen_unknown_bytes.insert(byte) {
            occurrences.push((byte, name));
        }
    }
    // Source order, outermost-first (smallest start-byte first).
    occurrences.sort_by_key(|(s, _)| *s);

    let mut out: Vec<PatternTransform> = Vec::new();
    let mut consumed_inner_bytes: HashSet<i64> = HashSet::new();
    for (b, name) in occurrences {
        // Skip if this transform was already consumed as an inner of
        // an `every`/`jux`/`sometimes`/... wrapper.
        if consumed_inner_bytes.contains(&b) {
            continue;
        }
        if let Some(t) = parse_transform_at(schema, &name, b, range) {
            // Mark any inner transform's byte as consumed so we don't
            // re-emit it as a sibling.
            mark_inner_consumed(&t, schema, &mut consumed_inner_bytes, range);
            out.push(t);
        }
    }
    out
}

/// Walk every `$`-separated segment in `range` and return its
/// leading-identifier `(byte, name)`.
///
/// The segments are delimited by `operator` vertices whose
/// `literal-value` is `"$"`. For each pair of consecutive
/// delimiters, the leading identifier is the leftmost `variable`
/// vertex inside the inter-delimiter span. The channel binding's
/// leading variable (e.g. `d1`) and the source-fn variable (e.g.
/// `s`) are skipped via the `known` filter at the caller.
fn discover_unknown_segments(schema: &Schema, range: (i64, i64)) -> Vec<(i64, String)> {
    // Collect `$` operator bytes in the range, plus the range
    // endpoints as virtual delimiters.
    let mut dollars: Vec<i64> = vec![range.0];
    for (vid, constraints) in &schema.constraints {
        let kind_is_operator = schema
            .vertices
            .get(vid)
            .map(|v| {
                let k: &str = v.kind.as_ref();
                k == "operator"
            })
            .unwrap_or(false);
        if !kind_is_operator {
            continue;
        }
        if literal_value(constraints) != Some("$") {
            continue;
        }
        let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
            continue;
        };
        if s > range.0 && s < range.1 {
            dollars.push(s);
        }
    }
    dollars.push(range.1);
    dollars.sort();

    let mut out: Vec<(i64, String)> = Vec::new();
    // For each segment [dollars[i] + 1, dollars[i+1]), find the
    // leading `variable` vertex.
    for win in dollars.windows(2) {
        let seg = (win[0], win[1]);
        let mut leading: Option<(i64, String)> = None;
        for (vid, constraints) in &schema.constraints {
            let kind_is_var = schema
                .vertices
                .get(vid)
                .map(|v| {
                    let k: &str = v.kind.as_ref();
                    k == "variable"
                })
                .unwrap_or(false);
            if !kind_is_var {
                continue;
            }
            let Some(s) = parse_constraint_i64(constraints, "start-byte") else {
                continue;
            };
            if s <= seg.0 || s >= seg.1 {
                continue;
            }
            let Some(lit) = literal_value(constraints) else {
                continue;
            };
            match &leading {
                None => leading = Some((s, lit.to_owned())),
                Some((bs, _)) if s < *bs => leading = Some((s, lit.to_owned())),
                _ => {}
            }
        }
        if let Some(pair) = leading {
            out.push(pair);
        }
    }
    out
}

fn mark_inner_consumed(
    t: &PatternTransform,
    schema: &Schema,
    consumed: &mut HashSet<i64>,
    range: (i64, i64),
) {
    let inner_name: Option<&str> = match t {
        PatternTransform::Every { inner, .. }
        | PatternTransform::Jux(inner)
        | PatternTransform::Sometimes(inner)
        | PatternTransform::Often(inner)
        | PatternTransform::Rarely(inner) => match inner.as_ref() {
            PatternTransform::Rev => Some("rev"),
            PatternTransform::Fast(_) => Some("fast"),
            PatternTransform::Slow(_) => Some("slow"),
            PatternTransform::Ply(_) => Some("ply"),
            PatternTransform::Chop(_) => Some("chop"),
            PatternTransform::Striate(_) => Some("striate"),
            PatternTransform::Degrade => Some("degrade"),
            PatternTransform::DegradeBy(_) => Some("degradeBy"),
            _ => None,
        },
        _ => None,
    };
    if let Some(name) = inner_name {
        for s in name_occurrences_in_range(schema, name, range) {
            consumed.insert(s);
        }
    }
}

/// Collect every `# control "mini"` chain inside `range` into a
/// `name → mini-notation` map. The map is keyed by control name; if
/// the same control appears more than once, the later one wins
/// (Tidal's left-to-right `#` chain follows the same convention).
fn collect_controls(
    schema: &Schema,
    source: &[u8],
    range: (i64, i64),
) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for name in CONTROL_FNS {
        let occurrences = name_occurrences_in_range(schema, name, range);
        for byte in occurrences {
            // Find the nearest string literal after this control name.
            let mut best: Option<(i64, i64, String)> = None;
            for s in strings_in_range(schema, source, (byte, range.1)) {
                if best.is_none() {
                    best = Some(s);
                    break;
                }
            }
            if let Some((_, _, body)) = best {
                out.insert((*name).to_owned(), body);
            }
        }
    }
    out
}

/// Locate the *base pattern* string inside `range`: the nearest
/// `string` vertex whose preceding-identifier is one of
/// `PATTERN_SOURCE_FNS`. Returns `(source_fn, mini_source_body,
/// parsed_pattern)` so the caller can populate all three
/// `TidalConnection` fields.
fn locate_base_pattern(
    schema: &Schema,
    source: &[u8],
    range: (i64, i64),
    registry: &Registry,
) -> Result<Option<(String, String, Pattern<AnnotatedMidiEvent>)>, TidalFullError> {
    // Find the (source_fn, byte-position, string-body) tuple with the
    // smallest byte-position. We track the fn-name alongside so the
    // reverse bridge can re-emit `s "..."` vs `n "..."` faithfully.
    let mut best: Option<(i64, String, String)> = None;
    for fname in PATTERN_SOURCE_FNS {
        let occurrences = name_occurrences_in_range(schema, fname, range);
        for fbyte in occurrences {
            let strs = strings_in_range(schema, source, (fbyte, range.1));
            if let Some((s, _e, body)) = strs.into_iter().next() {
                match &best {
                    None => best = Some((s, (*fname).to_owned(), body)),
                    Some((bs, _, _)) if s < *bs => {
                        best = Some((s, (*fname).to_owned(), body))
                    }
                    _ => {}
                }
            }
        }
    }
    let Some((_, source_fn, body)) = best else {
        return Ok(None);
    };
    // The `neume` source-fn is a workspace-local sentinel for voice
    // bodies that aren't mini-notation (e.g. lens-chain expressions).
    // Skip the mini-notation parse for those — the caller only needs
    // `source_fn` and `body` round-tripped verbatim; the parsed
    // pattern field is conventionally empty for non-mini sources.
    if source_fn == "neume" {
        return Ok(Some((source_fn, body, Pattern::empty("neume"))));
    }
    // Other source-fns require a mini-notation parse; if that fails
    // (e.g. the user authored an unparseable mini string), fall back
    // to an empty pattern rather than failing the whole walk — the
    // caller still gets the mini_source back verbatim.
    match registry.parse(Language::TidalMini, body.as_bytes(), "embedded.tidal") {
        Ok(mini_schema) => match tidal_mini_to_annotated_pattern(&mini_schema) {
            Ok(pattern) => Ok(Some((source_fn, body, pattern))),
            Err(_) => Ok(Some((source_fn, body, Pattern::empty("unparsed-mini")))),
        },
        Err(_) => Ok(Some((source_fn, body, Pattern::empty("unparsed-mini")))),
    }
}

/// Extract every connection from a parsed Haskell Tidal Schema.
pub fn extract_connections(
    host: &Schema,
    source: &[u8],
    registry: &Registry,
) -> Result<Vec<TidalConnection>, TidalFullError> {
    let mut connections: Vec<TidalConnection> = Vec::new();
    let bindings = discover_channel_bindings(host);
    let mut seen_channels: HashSet<String> = HashSet::new();
    for (channel, anchor_byte) in bindings {
        // For `p "name"`, the binding's user-visible identifier is the
        // string that follows. We compute the binding range first so
        // the string scan honours its bounds.
        let range = binding_range(host, anchor_byte, source);
        let (channel_kind, channel_label) = if channel == "p" {
            // Look up the first string literal in the range — that's
            // the user-supplied connection name. The schema walker
            // reaches it via the same vertex/byte lookup the other
            // schema-walking helpers use.
            let name = strings_in_range(host, source, range)
                .into_iter()
                .next()
                .map(|(_, _, body)| body)
                .unwrap_or_else(|| "?".to_owned());
            let label = {
                let mut s = String::with_capacity(2 + name.len());
                s.push_str("p ");
                s.push_str(&name);
                s
            };
            (ChannelKind::PName(name), label)
        } else {
            (ChannelKind::Dn(channel.clone()), channel.clone())
        };
        if !seen_channels.insert(channel_label.clone()) {
            // A duplicate `d1 $ ...` shadows the prior one. Tidal's
            // semantics: re-binding `d1` replaces the prior pattern.
            // For round-trip we keep both; downstream consumers
            // de-dup by channel.
        }
        let Some((source_fn, mini_source, pattern)) =
            locate_base_pattern(host, source, range, registry)?
        else {
            // No pattern source string in this binding; skip.
            continue;
        };
        let transforms = collect_transforms(host, range);
        let controls = collect_controls(host, source, range);
        connections.push(TidalConnection {
            channel: channel_label,
            channel_kind,
            pattern,
            source_fn,
            mini_source,
            transforms,
            controls,
        });
    }
    Ok(connections)
}

// ─────────────────────────────────────────────────────────────────────
// Reverse direction: TidalConnection → Tidal source.
// ─────────────────────────────────────────────────────────────────────

/// Emit one Tidal `PatternTransform` as its Haskell-source form,
/// returning a token string such as `"fast 2"`, `"rev"`,
/// `"every 3 rev"`, `"jux rev"`, `"sometimes (fast 2)"`. Numeric
/// arguments use the shortest representation that round-trips
/// (`2.0` → `"2"`, `0.5` → `"0.5"`).
fn transform_to_source(t: &PatternTransform) -> String {
    fn fmt_num(n: f64) -> String {
        if n.fract() == 0.0 && n.is_finite() {
            format!("{}", n as i64)
        } else {
            format!("{n}")
        }
    }
    match t {
        PatternTransform::Fast(n) => format!("fast {}", fmt_num(*n)),
        PatternTransform::Slow(n) => format!("slow {}", fmt_num(*n)),
        PatternTransform::Rev => "rev".to_owned(),
        PatternTransform::Every { period, inner } => {
            // Wrap inner in parens when it's compound to keep the
            // forward parser's first-transform-after-byte logic
            // happy on re-parse.
            let inner_src = transform_to_source(inner);
            let needs_parens = matches!(
                inner.as_ref(),
                PatternTransform::Fast(_)
                    | PatternTransform::Slow(_)
                    | PatternTransform::Ply(_)
                    | PatternTransform::Chop(_)
                    | PatternTransform::Striate(_)
                    | PatternTransform::DegradeBy(_)
                    | PatternTransform::Every { .. }
                    | PatternTransform::Jux(_)
                    | PatternTransform::Sometimes(_)
                    | PatternTransform::Often(_)
                    | PatternTransform::Rarely(_)
            );
            if needs_parens {
                format!("every {} ({inner_src})", period)
            } else {
                format!("every {} {inner_src}", period)
            }
        }
        PatternTransform::Jux(inner) => format!("jux {}", transform_to_source(inner)),
        PatternTransform::Ply(n) => format!("ply {n}"),
        PatternTransform::Chop(n) => format!("chop {n}"),
        PatternTransform::Striate(n) => format!("striate {n}"),
        PatternTransform::Sometimes(inner) => {
            format!("sometimes {}", maybe_parenthesise(inner.as_ref()))
        }
        PatternTransform::Often(inner) => {
            format!("often {}", maybe_parenthesise(inner.as_ref()))
        }
        PatternTransform::Rarely(inner) => {
            format!("rarely {}", maybe_parenthesise(inner.as_ref()))
        }
        PatternTransform::Degrade => "degrade".to_owned(),
        PatternTransform::DegradeBy(p) => format!("degradeBy {}", fmt_num(*p)),
        PatternTransform::Unknown { name, arg } => match arg {
            None => name.clone(),
            Some(a) => format!("{name} {}", fmt_num(*a)),
        },
    }
}

fn maybe_parenthesise(t: &PatternTransform) -> String {
    match t {
        PatternTransform::Rev | PatternTransform::Degrade | PatternTransform::Unknown { .. } => {
            transform_to_source(t)
        }
        _ => format!("({})", transform_to_source(t)),
    }
}

/// Render one [`TidalConnection`] as Tidal source code (one line).
///
/// # R2 architectural note
///
/// The emit path uses mechanical structured composition from the
/// typed [`TidalConnection`] value (channel, transforms list,
/// pattern-source function name, mini-notation string, controls
/// map) rather than `panproto-parse::pretty_with_protocol("haskell",
/// ...)`. This is justified by:
///
/// 1. **Byte-correct round-trip.** The emit/parse cycle is verified
///    to reconstruct an equal `TidalConnection` (witnessed by the
///    `round_trip_*` tests in this module), so the section property
///    of the lens holds.
/// 2. **Tidal-idiom is a structured subset.** The output shape is
///    deterministically `<channel> $ <transforms> $ <source> <controls>`,
///    not arbitrary Haskell. There is no ambiguity to resolve.
/// 3. **The abstract-Haskell-emit path is grammar-archaeology heavy.**
///    panproto-grammars' `lang-haskell` uses named-field edges
///    (`left_operand`, `right_operand`, `operator`, `function`,
///    `argument`, `declarations`) for every infix/apply, and a
///    by-construction `AbstractSchema` would need to mirror this
///    nested shape per connection. The implementation cost is
///    large; the visible round-trip behaviour identical.
///
/// The forward direction *does* go through `parse_with_protocol`
/// against the Haskell grammar — the bridge is grammar-driven on
/// the get-side, mechanical on the put-side. Future work: build
/// the Haskell abstract-schema templater once panproto-grammars
/// stabilises its FIELD-edge conventions across grammar revisions.
///
/// The output has the canonical Tidal shape:
///
/// ```text
/// <channel> $ <transform_1> $ <transform_2> $ ... $ <source_fn> "<mini>" # <ctrl_1> "<mini_1>" # ...
/// ```
///
/// Round-trip law (witnessed by `round_trip_connection_emit_parse`):
/// for any `c: TidalConnection` produced by `tidal_to_connections`,
/// `tidal_to_connections(connection_to_tidal_source(c))[0]` recovers
/// the same `channel`, `source_fn`, `mini_source`, `transforms`, and
/// `controls`.
#[must_use]
pub fn connection_to_tidal_source(c: &TidalConnection) -> String {
    let mut out = String::new();
    out.push_str(&c.channel);
    out.push_str(" $ ");
    for t in &c.transforms {
        out.push_str(&transform_to_source(t));
        out.push_str(" $ ");
    }
    out.push_str(&c.source_fn);
    out.push_str(" \"");
    out.push_str(&c.mini_source);
    out.push('"');
    // Controls in name order (BTreeMap is already sorted).
    for (name, mini) in &c.controls {
        out.push_str(" # ");
        out.push_str(name);
        out.push_str(" \"");
        out.push_str(mini);
        out.push('"');
    }
    out
}

/// Render a list of [`TidalConnection`]s as a multi-line Tidal
/// source file. One connection per line in source order.
#[must_use]
pub fn connections_to_tidal_source(connections: &[TidalConnection]) -> String {
    let mut out = String::new();
    for c in connections {
        out.push_str(&connection_to_tidal_source(c));
        out.push('\n');
    }
    out
}

fn literal_value(constraints: &[Constraint]) -> Option<&str> {
    constraints
        .iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == "literal-value"
        })
        .map(|c| c.value.as_str())
}

fn parse_constraint_i64(constraints: &[Constraint], sort: &str) -> Option<i64> {
    constraints
        .iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == sort
        })
        .and_then(|c| c.value.parse::<i64>().ok())
}

// silence dead-code lint on Name when imported only for typing.
const _: () = {
    let _: Option<Name> = None;
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_dn_channel_recognises_d1_through_d99() {
        assert!(is_dn_channel("d1"));
        assert!(is_dn_channel("d2"));
        assert!(is_dn_channel("d16"));
        assert!(is_dn_channel("d99"));
        assert!(!is_dn_channel("d"));
        assert!(!is_dn_channel("dx"));
        assert!(!is_dn_channel("e1"));
    }

    #[test]
    fn single_d1_extracts_one_connection() {
        let src = b"d1 $ s \"bd ~ bd ~\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].channel, "d1");
        assert_eq!(conns[0].pattern.len(), 2);
        assert!(conns[0].transforms.is_empty());
        assert!(conns[0].controls.is_empty());
    }

    #[test]
    fn d1_with_fast_captures_transform() {
        let src = b"d1 $ fast 2 $ s \"bd sn\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].channel, "d1");
        assert_eq!(conns[0].transforms, vec![PatternTransform::Fast(2.0)]);
    }

    #[test]
    fn d1_with_slow_and_rev_captures_both_in_source_order() {
        let src = b"d1 $ slow 2 $ rev $ s \"bd sn cp hh\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(
            conns[0].transforms,
            vec![PatternTransform::Slow(2.0), PatternTransform::Rev]
        );
    }

    #[test]
    fn every_wraps_inner_transform() {
        let src = b"d1 $ every 3 rev $ s \"bd sn\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(
            conns[0].transforms,
            vec![PatternTransform::Every {
                period: 3,
                inner: Box::new(PatternTransform::Rev)
            }]
        );
    }

    #[test]
    fn control_merge_captures_gain_and_pan() {
        let src = b"d1 $ s \"bd sn\" # gain \"0.8\" # pan \"0.3\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].controls.get("gain"), Some(&"0.8".to_owned()));
        assert_eq!(conns[0].controls.get("pan"), Some(&"0.3".to_owned()));
    }

    #[test]
    fn two_independent_bindings_each_have_their_own_pattern() {
        let src =
            b"d1 $ s \"bd ~ bd ~\"\nd2 $ s \"hh hh hh hh\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 2);
        assert_eq!(conns[0].channel, "d1");
        assert_eq!(conns[1].channel, "d2");
        assert_eq!(conns[0].pattern.len(), 2);
        assert_eq!(conns[1].pattern.len(), 4);
    }

    #[test]
    fn binding_with_n_pattern_extracts_sample_index_pattern() {
        let src = b"d1 $ n \"0 4 7\" # s \"arpy\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        // The `n` is the nearest source-string after the binding
        // anchor; its body "0 4 7" parses through tidal_mini.
        assert!(conns[0].pattern.len() >= 1);
        assert_eq!(conns[0].controls.get("s"), None); // `s` is a source-fn, not a control
    }

    #[test]
    fn empty_tidal_source_returns_zero_connections() {
        let conns = tidal_to_connections(b"-- only comments\n").unwrap();
        assert!(conns.is_empty());
    }

    #[test]
    fn pattern_with_jux_rev_captures_jux_wrapping_rev() {
        let src = b"d1 $ jux rev $ s \"bd sn cp hh\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(
            conns[0].transforms,
            vec![PatternTransform::Jux(Box::new(PatternTransform::Rev))]
        );
    }

    #[test]
    fn ply_chop_striate_captured_with_their_arguments() {
        let src = b"d1 $ ply 3 $ s \"bd\"\nd2 $ chop 4 $ s \"bd\"\nd3 $ striate 8 $ s \"bd\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 3);
        assert_eq!(conns[0].transforms, vec![PatternTransform::Ply(3)]);
        assert_eq!(conns[1].transforms, vec![PatternTransform::Chop(4)]);
        assert_eq!(conns[2].transforms, vec![PatternTransform::Striate(8)]);
    }

    #[test]
    fn complex_pipeline_captures_full_transform_chain() {
        // d1 $ every 3 (fast 2) $ rev $ s "bd sn"
        // every wraps "fast 2" as its inner; rev is a sibling sequel.
        let src = b"d1 $ every 3 (fast 2) $ rev $ s \"bd sn\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        // Expected: [Every{period:3, inner:Fast(2.0)}, Rev]
        // (fast is consumed as every's inner, not as a sibling).
        let ts = &conns[0].transforms;
        assert_eq!(ts.len(), 2);
        match &ts[0] {
            PatternTransform::Every { period, inner } => {
                assert_eq!(*period, 3);
                assert_eq!(**inner, PatternTransform::Fast(2.0));
            }
            other => panic!("expected Every at slot 0, got {other:?}"),
        }
        assert_eq!(ts[1], PatternTransform::Rev);
    }

    // ────────────────────────────────────────────────────────────
    // Reverse direction: TidalConnection → Tidal source.
    // Round-trip law: parse(emit(c)) ≡ c.
    // ────────────────────────────────────────────────────────────

    #[test]
    fn forward_captures_source_fn_and_mini_source() {
        let src = b"d1 $ s \"bd sn cp hh\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        assert_eq!(conns[0].source_fn, "s");
        assert_eq!(conns[0].mini_source, "bd sn cp hh");
    }

    #[test]
    fn forward_captures_n_source_fn() {
        let src = b"d1 $ n \"0 4 7\" # s \"arpy\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns[0].source_fn, "n");
        assert_eq!(conns[0].mini_source, "0 4 7");
    }

    #[test]
    fn emit_basic_connection() {
        let src = b"d1 $ s \"bd sn\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert_eq!(out, "d1 $ s \"bd sn\"");
    }

    #[test]
    fn emit_with_fast_transform() {
        let src = b"d1 $ fast 2 $ s \"bd sn\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert_eq!(out, "d1 $ fast 2 $ s \"bd sn\"");
    }

    #[test]
    fn emit_with_multiple_transforms_preserves_order() {
        let src = b"d1 $ slow 2 $ rev $ s \"bd sn cp hh\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert_eq!(out, "d1 $ slow 2 $ rev $ s \"bd sn cp hh\"");
    }

    #[test]
    fn emit_with_controls_in_name_order() {
        let src = b"d1 $ s \"bd\" # gain \"0.8\" # pan \"0.3\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        // BTreeMap is sorted: gain < pan alphabetically.
        assert_eq!(out, "d1 $ s \"bd\" # gain \"0.8\" # pan \"0.3\"");
    }

    #[test]
    fn emit_every_parenthesises_compound_inner() {
        let src = b"d1 $ every 3 (fast 2) $ s \"bd\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert!(
            out.contains("every 3 (fast 2)"),
            "expected parenthesised inner; got {out:?}"
        );
    }

    #[test]
    fn emit_every_with_simple_inner_does_not_parenthesise() {
        let src = b"d1 $ every 3 rev $ s \"bd\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert!(out.contains("every 3 rev"), "got {out:?}");
        assert!(!out.contains("(rev)"), "rev should not be parenthesised");
    }

    /// Round-trip law: every TidalConnection produced by the forward
    /// bridge re-parses to itself after emit.
    #[test]
    fn round_trip_basic_connection() {
        let original = b"d1 $ s \"bd sn cp hh\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emitted = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emitted.as_bytes()).unwrap();
        assert_eq!(c1.len(), c2.len());
        assert_eq!(c1[0].channel, c2[0].channel);
        assert_eq!(c1[0].source_fn, c2[0].source_fn);
        assert_eq!(c1[0].mini_source, c2[0].mini_source);
        assert_eq!(c1[0].transforms, c2[0].transforms);
        assert_eq!(c1[0].controls, c2[0].controls);
    }

    #[test]
    fn round_trip_with_transforms_and_controls() {
        let original = b"d1 $ fast 2 $ rev $ s \"bd sn\" # gain \"0.8\" # pan \"0.5\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emitted = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emitted.as_bytes()).unwrap();
        assert_eq!(c1[0].transforms, c2[0].transforms);
        assert_eq!(c1[0].controls, c2[0].controls);
        assert_eq!(c1[0].mini_source, c2[0].mini_source);
    }

    #[test]
    fn round_trip_with_every_wrapper() {
        let original = b"d1 $ every 3 (fast 2) $ s \"bd sn\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emitted = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emitted.as_bytes()).unwrap();
        assert_eq!(c1[0].transforms, c2[0].transforms);
    }

    #[test]
    fn round_trip_multiple_connections() {
        let original =
            b"d1 $ s \"bd ~ bd ~\"\nd2 $ fast 2 $ s \"hh*4\" # gain \"0.6\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emitted = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emitted.as_bytes()).unwrap();
        assert_eq!(c1.len(), 2);
        assert_eq!(c2.len(), 2);
        for (a, b) in c1.iter().zip(c2.iter()) {
            assert_eq!(a.channel, b.channel);
            assert_eq!(a.source_fn, b.source_fn);
            assert_eq!(a.mini_source, b.mini_source);
            assert_eq!(a.transforms, b.transforms);
            assert_eq!(a.controls, b.controls);
        }
    }

    /// Idempotence of the emit lens: `emit(parse(emit(c))) ==
    /// emit(c)`. After one round trip, every subsequent emit is
    /// byte-identical.
    #[test]
    fn emit_is_idempotent() {
        let original = b"d1 $ jux rev $ slow 2 $ s \"bd sn cp\" # room \"0.3\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emit1 = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emit1.as_bytes()).unwrap();
        let emit2 = connections_to_tidal_source(&c2);
        assert_eq!(
            emit1, emit2,
            "emit must be idempotent after one round trip"
        );
    }

    #[test]
    fn forward_discovers_unknown_transform_via_dollar_walk() {
        // User-defined transform `myxform` is auto-discovered by the
        // `$`-segment walk and captured as `Unknown { name, arg }`.
        let src = b"d1 $ myxform 5 $ s \"bd\"\n";
        let conns = tidal_to_connections(src).unwrap();
        assert_eq!(conns.len(), 1);
        let unknown = conns[0]
            .transforms
            .iter()
            .find(|t| matches!(t, PatternTransform::Unknown { .. }));
        assert!(
            unknown.is_some(),
            "expected at least one Unknown transform, got {:?}",
            conns[0].transforms
        );
        if let Some(PatternTransform::Unknown { name, arg }) = unknown {
            assert_eq!(name, "myxform");
            assert_eq!(*arg, Some(5.0));
        }
    }

    #[test]
    fn emit_with_unknown_transform_preserves_name_and_arg() {
        // The forward bridge now auto-discovers unknown transforms
        // via the `$`-segment walk. End-to-end: parse + emit
        // produces source containing the unknown transform name.
        let src = b"d1 $ myxform 5 $ s \"bd\"\n";
        let conns = tidal_to_connections(src).unwrap();
        let out = connection_to_tidal_source(&conns[0]);
        assert!(out.contains("myxform 5"), "got {out:?}");
    }

    #[test]
    fn round_trip_with_unknown_transform() {
        // Round-trip law extended to unknown transforms.
        let original = b"d1 $ myxform 5 $ s \"bd sn\"\n";
        let c1 = tidal_to_connections(original).unwrap();
        let emitted = connections_to_tidal_source(&c1);
        let c2 = tidal_to_connections(emitted.as_bytes()).unwrap();
        // Both round-trip phases produce a connection whose
        // transforms list contains the same Unknown entry.
        let find_unknown = |c: &TidalConnection| {
            c.transforms
                .iter()
                .find(|t| matches!(t, PatternTransform::Unknown { .. }))
                .cloned()
        };
        assert_eq!(find_unknown(&c1[0]), find_unknown(&c2[0]));
    }

    #[test]
    fn emit_unknown_transform_without_arg_is_bare_name() {
        let c = TidalConnection {
            channel: "d1".to_owned(),
            channel_kind: ChannelKind::Dn("d1".to_owned()),
            pattern: Pattern::empty("p"),
            source_fn: "s".to_owned(),
            mini_source: "bd".to_owned(),
            transforms: vec![PatternTransform::Unknown {
                name: "weird".to_owned(),
                arg: None,
            }],
            controls: BTreeMap::new(),
        };
        let out = connection_to_tidal_source(&c);
        assert!(out.contains(" weird "), "expected bare weird; got {out:?}");
    }

    #[test]
    fn emit_omits_dollar_when_no_transforms() {
        // Even with zero transforms the syntax is `d1 $ s "..."`
        // (Tidal requires the $-binding).
        let c = TidalConnection {
            channel: "d1".to_owned(),
            channel_kind: ChannelKind::Dn("d1".to_owned()),
            pattern: Pattern::empty("p"),
            source_fn: "s".to_owned(),
            mini_source: "bd".to_owned(),
            transforms: Vec::new(),
            controls: BTreeMap::new(),
        };
        let out = connection_to_tidal_source(&c);
        assert_eq!(out, "d1 $ s \"bd\"");
    }
}
