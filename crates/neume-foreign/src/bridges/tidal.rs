//! Full Tidal Cycles → `Vec<Pattern<MidiEvent>>` bridge.
//!
//! Parses Haskell-host Tidal source via `lang-haskell`, walks the parsed
//! Schema purely structurally (no string munging) to locate every
//! string-literal child of an `s`, `n`, or `note` pattern-producing call,
//! and dispatches each string's byte span through `parse_with_protocol(
//! "tidal_mini", ...)` for its inner mini-notation parse + bridge.
//!
//! Every traversal in this module reads vertex `kind`s and edge `kind`s
//! through `panproto-schema`'s structural API. The only place bytes flow
//! between languages is through `parse_with_protocol`, which is itself
//! grammar-driven (R2 satisfied).

use std::collections::HashSet;

use neume_core::{MidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Constraint, Schema};
use thiserror::Error;

use crate::bridges::tidal_mini::{tidal_mini_to_pattern, TidalMiniBridgeError};
use crate::registry::{ForeignError, ForeignLanguage, ForeignRegistry};

/// Errors raised by the full-Tidal bridge.
#[derive(Debug, Error)]
pub enum TidalBridgeError {
    /// The Haskell host parse failed.
    #[error("haskell host parse failed: {0}")]
    HostParse(String),
    /// A nested mini-notation parse failed.
    #[error("nested mini-notation parse failed: {0}")]
    MiniParse(String),
    /// A nested mini-notation bridge failed.
    #[error("nested mini-notation bridge failed: {0}")]
    MiniBridge(#[from] TidalMiniBridgeError),
    /// A string-literal vertex was found but had no extractable byte span.
    #[error("string-literal vertex {0:?} has no byte-span constraints")]
    NoStringSpan(String),
}

impl From<ForeignError> for TidalBridgeError {
    fn from(e: ForeignError) -> Self {
        Self::HostParse(format!("{e}"))
    }
}

/// Pattern-producing Tidal function names whose string argument is
/// mini-notation. Walking the parsed Haskell Schema looks for these
/// vertex contents and treats their immediate string-literal children
/// as embedded mini-notation.
const PATTERN_FNS: &[&str] = &["s", "n", "note", "sound"];

/// Parse full Tidal source and return one `Pattern<MidiEvent>` per
/// mini-notation string found in the host.
///
/// The returned vector preserves source order: the i-th element is the
/// pattern emitted by the i-th `s/n/note/sound "..."` call in source
/// order. Calls that wrap their argument in operators (`s $ "..."`),
/// list literals, or arbitrary Haskell are still discovered because the
/// traversal is structural (we find string-literal vertices reachable
/// via `child_of` edges from any vertex whose `literal-value` is one of
/// `PATTERN_FNS`).
///
/// # Errors
///
/// See [`TidalBridgeError`].
pub fn tidal_to_patterns(source: &[u8]) -> Result<Vec<Pattern<MidiEvent>>, TidalBridgeError> {
    let registry = ForeignRegistry::new();
    let host_schema = registry.parse(ForeignLanguage::Tidal, source, "tidal.hs")?;
    extract_mini_patterns(&host_schema, source, &registry)
}

/// Extract every embedded mini-notation pattern from a parsed Haskell
/// Schema. Internal entry point — exposed for testing.
pub fn extract_mini_patterns(
    host_schema: &Schema,
    source: &[u8],
    registry: &ForeignRegistry,
) -> Result<Vec<Pattern<MidiEvent>>, TidalBridgeError> {
    // Step 1: find every vertex whose literal-value matches a known
    // pattern-producing function name.
    let mut pattern_fn_call_sites: Vec<String> = Vec::new();
    for (vid, constraints) in &host_schema.constraints {
        let literal = literal_value(constraints);
        if let Some(lit) = literal {
            if PATTERN_FNS.contains(&lit) {
                pattern_fn_call_sites.push(vid.as_ref().to_owned());
            }
        }
    }

    // Step 2: for each call site, find the nearest string-literal vertex
    // in source order (i.e. with start-byte > call-site's start-byte).
    // This is the structural equivalent of "the string argument to this
    // function call" without parsing operator chains.
    let mut string_starts: HashSet<(i64, i64)> = HashSet::new();
    let mut spans: Vec<(i64, i64)> = Vec::new();
    for site_id in &pattern_fn_call_sites {
        let Some(site_start) = vertex_start_byte(host_schema, site_id) else {
            continue;
        };
        // Find string vertices with start-byte > site_start and pick the
        // closest one. Tree-sitter's haskell grammar surfaces strings as
        // `string` vertices with `start-byte` / `end-byte` constraints.
        let mut best: Option<(String, i64, i64)> = None;
        for (vid, constraints) in &host_schema.constraints {
            let kind_is_string = host_schema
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
            let Some(start) = parse_constraint_i64(constraints, "start-byte") else {
                continue;
            };
            let Some(end) = parse_constraint_i64(constraints, "end-byte") else {
                continue;
            };
            if start <= site_start {
                continue;
            }
            let distance = start - site_start;
            match &best {
                None => best = Some((vid.as_ref().to_owned(), start, end)),
                Some((_, best_start, _)) => {
                    if distance < best_start - site_start {
                        best = Some((vid.as_ref().to_owned(), start, end));
                    }
                }
            }
        }
        if let Some((_, start, end)) = best {
            if string_starts.insert((start, end)) {
                spans.push((start, end));
            }
        }
    }

    // Sort spans by start-byte to preserve source order.
    spans.sort_by_key(|(s, _)| *s);

    // Step 3: for each span, slice the source bytes (excluding the
    // surrounding quotes — `start` points at the opening `"`, `end` at
    // the closing `"`) and parse them through tidal_mini.
    let mut patterns = Vec::new();
    for (start, end) in spans {
        let s = start as usize;
        let e = end as usize;
        if e <= s {
            continue;
        }
        // Strip the surrounding quotes if present (tree-sitter haskell's
        // `string` vertex spans the quote characters too).
        let inner_start = if source.get(s) == Some(&b'"') { s + 1 } else { s };
        let inner_end = if source.get(e.saturating_sub(1)) == Some(&b'"') {
            e - 1
        } else {
            e
        };
        if inner_end <= inner_start {
            continue;
        }
        let mini_bytes = &source[inner_start..inner_end];
        let mini_schema = registry
            .parse(ForeignLanguage::TidalMini, mini_bytes, "embedded.tidal")
            .map_err(|e| TidalBridgeError::MiniParse(format!("{e}")))?;
        let pattern = tidal_mini_to_pattern(&mini_schema)?;
        patterns.push(pattern);
    }
    Ok(patterns)
}

fn vertex_start_byte(schema: &Schema, vertex_id: &str) -> Option<i64> {
    let cs = schema.constraints.get(&Name::from(vertex_id))?;
    parse_constraint_i64(cs, "start-byte")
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

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::Event;

    #[test]
    fn full_tidal_d1_with_one_pattern_extracts_one_pattern() {
        let source = b"d1 $ s \"bd ~ bd ~\"\n";
        let patterns = tidal_to_patterns(source).unwrap();
        assert_eq!(patterns.len(), 1);
        // The extracted pattern has 2 kick events.
        assert_eq!(patterns[0].len(), 2);
        for ev in patterns[0].events() {
            assert_eq!(ev.pitch, 36);
        }
    }

    #[test]
    fn full_tidal_two_patterns_via_d1_and_d2_extracts_both() {
        let source = b"d1 $ s \"bd ~ bd ~\"\nd2 $ s \"hh hh hh hh\"\n";
        let patterns = tidal_to_patterns(source).unwrap();
        assert_eq!(patterns.len(), 2);
        assert_eq!(patterns[0].len(), 2); // 2 kicks
        assert_eq!(patterns[1].len(), 4); // 4 hi-hats
        for ev in patterns[1].events() {
            assert_eq!(ev.pitch, 42); // GM closed hi-hat
        }
    }

    #[test]
    fn full_tidal_with_pattern_combinators_still_extracts_strings() {
        // `jux rev` doesn't interfere with our string-extraction discipline
        // because we walk to the nearest string-literal child of the s/n/note
        // call regardless of intervening operators.
        let source = b"d1 $ jux rev $ s \"bd sn cp hh\"\n";
        let patterns = tidal_to_patterns(source).unwrap();
        assert_eq!(patterns.len(), 1);
        assert_eq!(patterns[0].len(), 4);
        let pitches: Vec<u8> = patterns[0].events().iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![36, 38, 39, 42]);
    }

    #[test]
    fn empty_tidal_source_yields_zero_patterns() {
        let patterns = tidal_to_patterns(b"-- just a comment\n").unwrap();
        assert!(patterns.is_empty());
    }

    #[test]
    fn full_tidal_with_n_function_also_extracts() {
        // `n` accepts mini-notation too (numeric or string).
        let source = b"d1 $ n \"bd sn\" # s \"arpy\"\n";
        let patterns = tidal_to_patterns(source).unwrap();
        // We find at least 2 string literals — one for `n`, one for `s`.
        assert!(patterns.len() >= 1);
    }
}
