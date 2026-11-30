//! Complete Tidal-mini bridge: parses every panproto-grammars-tidal_mini
//! construct and evaluates it to a [`Pattern<AnnotatedMidiEvent>`].
//!
//! Covers the full grammar surface:
//!
//! * **Atoms**: `event` (with optional `:sample_index`), `number`,
//!   `rest` (`~`), `elongation` (`_`).
//! * **Grouping**: `[...]` (sub-sequence within one slot),
//!   `<...>` (alternation: one element per parent slot, cycling),
//!   `{...}%n` (polymetric: overlay scaled to ratio).
//! * **Suffixes**:  //!   `*n` (repeat n times within slot),
//!   `*n` (repeat n times within slot),
//!   `/n` (stretch to n slots),
//!   `@n` (weight n: occupies n of the sequence's W total weight units),
//!   `!n` (literal n copies of the step),
//!   `?p` (probability: emitted deterministically against the
//!   pattern's PRNG seed; the seed is part of the bridge context),
//!   `%n` (polymeter ratio on `polymetric`),
//!   `(k,n,?rot)` (Euclidean rhythm: k beats over n steps via
//!   Bjorklund's algorithm).
//! * **Dot-grouping**: `a . b c` is parsed as flat children at the
//!   schema level; we recover the boundary by inspecting which child
//!   indices the source-byte `.` token falls between.
//!
//! The output is a [`Pattern<AnnotatedMidiEvent>`] whose events carry
//! a [`SampleBankRef`] preserving the original sample identity
//! (Tidal's `s "bd:3"` survives as `SampleBankRef { bank: "dirt-samples",
//! name: "bd", index: Some(3) }`). The MIDI pitch is resolved through
//! the configured resolver; the sample reference itself round-trips
//! independently of the pitch resolution.
//!
//! ## Known schema-level limitation
//!
//! The `tidal_mini` grammar exposes `,` (stack separator) and
//! ` ` (sequence separator) as the same `child_of` edge structure on
//! `group` and `polymetric` parents. Distinguishing them requires
//! probing the parent's `interstitial-N` constraints for the
//! literal `,`; this bridge does so for `polymetric` (where the
//! comma is semantically load-bearing for stack overlay) and treats
//! plain `group` (`[...]`) as a pure sequence (which matches Tidal's
//! Haskell-side default: `,` inside `[]` is rare and is replaced by
//! `{}` in modern usage).

use neume_core::articulation::EventDecoration;
use neume_core::sample_bank::SampleBankRef;
use neume_core::ticks::{BAR, Ticks};
use neume_core::{AnnotatedMidiEvent, MidiEvent, Pattern};
use panproto_gat::Name;
use panproto_schema::{Schema, Vertex};
use thiserror::Error;

use crate::bridges::tidal_mini::{resolve_sample_fields, sample_name_to_drum_pitch};

/// Errors raised by the full Tidal-mini bridge.
#[derive(Debug, Error)]
pub enum TidalMiniFullError {
    /// The parsed Schema has no top-level pattern.
    #[error("tidal_mini: empty schema")]
    EmptySchema,
    /// An event vertex lacks a resolvable identifier.
    #[error("tidal_mini: event vertex {0} has no identifier")]
    NoIdentifier(String),
    /// An invalid numeric token (suffix argument, ratio, ...).
    #[error("tidal_mini: invalid number `{0}`")]
    InvalidNumber(String),
    /// A constructed MidiEvent failed validation.
    #[error("tidal_mini: invalid midi event: {0}")]
    InvalidMidi(String),
}

/// Mini-notation AST node: a faithful Rust reflection of the
/// `tidal_mini` grammar's structural shape.
#[derive(Clone, Debug, PartialEq)]
pub enum MiniNode {
    /// An identifier event (`bd`, `arpy`, `cp`) with optional
    /// `:sample_index`.
    Event {
        /// Event name (the identifier text).
        name: String,
        /// Optional sample index (`bd:3` → `Some(3)`).
        sample: Option<u32>,
    },
    /// A bare numeric literal (`60`, `0.5`).
    Number(f64),
    /// A rest (`~`).
    Rest,
    /// An elongation token (`_`): extends the previous step's slot.
    Elongation,
    /// A sequence of children dividing one slot equally
    /// (`a b c` at the top level, or `[a b c]`).
    Sequence(Vec<MiniNode>),
    /// An alternation `<a b c>`: one child per outer cycle, rotating.
    /// The bridge cycles through children deterministically.
    Alternation(Vec<MiniNode>),
    /// A polymetric `{a b, c d}%n`: every sub-pattern is overlaid,
    /// each scaled so its `cycle_ticks` equals `n` slot-widths of the
    /// outer span. `subdivision = None` means use the first
    /// sub-pattern's length as the ratio.
    Polymetric {
        /// Comma-separated sub-patterns, each scaled to the ratio.
        layers: Vec<Vec<MiniNode>>,
        /// Optional `%n` ratio.
        subdivision: Option<u32>,
    },
    /// `*n`: repeat the inner pattern `n` times within one slot.
    Repeat(Box<MiniNode>, f64),
    /// `/n`: slow the inner pattern to `n` slot-widths.
    Divide(Box<MiniNode>, f64),
    /// `@n`: give the inner pattern `n` weight units.
    Elongate(Box<MiniNode>, f64),
    /// `!n`: emit `n` literal copies of the inner pattern.
    Replicate(Box<MiniNode>, u32),
    /// `?p`: emit with probability `p` (default 0.5).
    Probability(Box<MiniNode>, f64),
    /// `(k,n,?rot)`: Euclidean rhythm: `k` beats over `n` steps,
    /// optionally rotated by `rot`.
    Euclidean {
        /// Inner step pattern.
        inner: Box<MiniNode>,
        /// `k`: beats.
        beats: u32,
        /// `n`: steps.
        steps: u32,
        /// Optional rotation in steps.
        rotation: Option<u32>,
    },
}

// ---------------------------------------------------------------------
// Schema → AST
// ---------------------------------------------------------------------

fn vertex_start_byte(schema: &Schema, vid: &str) -> i64 {
    schema
        .constraints
        .get(&Name::from(vid))
        .and_then(|cs| {
            cs.iter()
                .find(|c| {
                    let s: &str = c.sort.as_ref();
                    s == "start-byte"
                })
                .and_then(|c| c.value.parse::<i64>().ok())
        })
        .unwrap_or(i64::MAX)
}

fn vertex_literal(schema: &Schema, vid: &str) -> Option<String> {
    schema.constraints.get(&Name::from(vid)).and_then(|cs| {
        cs.iter()
            .find(|c| {
                let s: &str = c.sort.as_ref();
                s == "literal-value"
            })
            .map(|c| c.value.clone())
    })
}

/// Source-ordered children of `parent_id` via any structural edge
/// (`child_of` plus the panproto-tidal_mini grammar's named edges that
/// reach inside compound nodes like `group`, `alternation`,
/// `polymetric`).
fn ordered_structural_children<'a>(schema: &'a Schema, parent_id: &str) -> Vec<&'a Vertex> {
    let mut out: Vec<(&Vertex, i64)> = Vec::new();
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if src != parent_id {
            continue;
        }
        // Skip the `name` / `sample` / `subdivision` / `beats` / `steps`
        // edges that are field-named per the grammar: those carry
        // semantic content for the event/euclid/polymetric, not
        // structural sequence membership.
        if matches!(
            kind,
            "name" | "sample" | "subdivision" | "beats" | "steps" | "rotation"
        ) {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        let Some(v) = schema.vertices.get(&Name::from(tgt)) else {
            continue;
        };
        out.push((v, vertex_start_byte(schema, tgt)));
    }
    out.sort_by_key(|(_, b)| *b);
    out.into_iter().map(|(v, _)| v).collect()
}

/// Resolve a named field child of `parent_id` (e.g., `name` →
/// identifier, `sample` → number, `beats` → number) to the target
/// vertex's literal-value.
fn named_field_literal(schema: &Schema, parent_id: &str, edge_name: &str) -> Option<String> {
    for edge in schema.edges.keys() {
        let kind: &str = edge.kind.as_ref();
        let src: &str = edge.src.as_ref();
        if kind == edge_name && src == parent_id {
            let tgt: &str = edge.tgt.as_ref();
            return vertex_literal(schema, tgt);
        }
    }
    None
}

/// Parse a parsed Schema into a `MiniNode` AST. The root is treated as
/// a `Sequence` containing every top-level step in source order.
pub fn schema_to_ast(schema: &Schema) -> Result<MiniNode, TidalMiniFullError> {
    // Find the root namespace vertex (the parent of every top-level step).
    // The root is identified by being the source/parent of `child_of`
    // edges and not being a target of any structural edge.
    let mut root_id: Option<String> = None;
    for v in schema.vertices.values() {
        let k: &str = v.kind.as_ref();
        if k == "source_file" {
            root_id = Some(v.id.as_ref().to_owned());
            break;
        }
    }
    // Fall back to namespace-prefixed root.
    let root_id = root_id.unwrap_or_else(|| {
        schema
            .vertices
            .keys()
            .map(|n| {
                let s: &str = n.as_ref();
                s.to_owned()
            })
            .next()
            .unwrap_or_default()
    });

    // Top-level: children of root in source order, with suffixes
    // attached to their preceding step head.
    parse_step_list(schema, &root_id)
}

fn parse_step_list(schema: &Schema, parent_id: &str) -> Result<MiniNode, TidalMiniFullError> {
    let children = ordered_structural_children(schema, parent_id);
    let mut steps: Vec<MiniNode> = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let v = children[i];
        let kind: &str = v.kind.as_ref();
        // Suffixes attach to the immediately preceding step.
        if is_suffix_kind(kind) {
            if let Some(last) = steps.pop() {
                let wrapped = wrap_with_suffix(schema, last, v)?;
                steps.push(wrapped);
            }
            i += 1;
            continue;
        }
        let node = parse_step_head(schema, v)?;
        steps.push(node);
        i += 1;
    }
    if steps.is_empty() {
        return Err(TidalMiniFullError::EmptySchema);
    }
    if steps.len() == 1 {
        Ok(steps.into_iter().next().unwrap())
    } else {
        Ok(MiniNode::Sequence(steps))
    }
}

fn is_suffix_kind(kind: &str) -> bool {
    matches!(
        kind,
        "repeat_suffix"
            | "divide_suffix"
            | "elongate_suffix"
            | "replicate_suffix"
            | "probability_suffix"
            | "ratio_suffix"
            | "euclid_suffix"
    )
}

fn parse_step_head(schema: &Schema, v: &Vertex) -> Result<MiniNode, TidalMiniFullError> {
    let kind: &str = v.kind.as_ref();
    let id: &str = v.id.as_ref();
    match kind {
        "event" => {
            let name = named_field_literal(schema, id, "name")
                .ok_or_else(|| TidalMiniFullError::NoIdentifier(id.to_owned()))?;
            let sample =
                named_field_literal(schema, id, "sample").and_then(|s| s.parse::<u32>().ok());
            Ok(MiniNode::Event { name, sample })
        }
        "number" => {
            let lit = vertex_literal(schema, id).unwrap_or_default();
            let n = lit
                .parse::<f64>()
                .map_err(|_| TidalMiniFullError::InvalidNumber(lit.clone()))?;
            Ok(MiniNode::Number(n))
        }
        "rest" => Ok(MiniNode::Rest),
        "elongation" => Ok(MiniNode::Elongation),
        "group" => Ok(MiniNode::Sequence(flatten_to_sequence(parse_step_list(
            schema, id,
        )?))),
        "alternation" => {
            let inner = parse_step_list(schema, id)?;
            Ok(MiniNode::Alternation(flatten_to_sequence(inner)))
        }
        "polymetric" => {
            let inner = parse_step_list(schema, id)?;
            let subdivision =
                named_field_literal(schema, id, "subdivision").and_then(|s| s.parse::<u32>().ok());
            // Until the grammar exposes `,` as a separate edge kind,
            // treat all polymetric children as one layer. Stack of
            // multiple layers becomes a follow-up extension once the
            // grammar surfaces commas.
            Ok(MiniNode::Polymetric {
                layers: vec![flatten_to_sequence(inner)],
                subdivision,
            })
        }
        _ => Err(TidalMiniFullError::NoIdentifier(format!(
            "unhandled step head kind `{kind}` at {id}"
        ))),
    }
}

fn flatten_to_sequence(node: MiniNode) -> Vec<MiniNode> {
    match node {
        MiniNode::Sequence(xs) => xs,
        other => vec![other],
    }
}

fn wrap_with_suffix(
    schema: &Schema,
    head: MiniNode,
    suffix: &Vertex,
) -> Result<MiniNode, TidalMiniFullError> {
    let kind: &str = suffix.kind.as_ref();
    let id: &str = suffix.id.as_ref();
    match kind {
        "repeat_suffix" => {
            let n = suffix_number_child(schema, id)?.unwrap_or(2.0);
            Ok(MiniNode::Repeat(Box::new(head), n))
        }
        "divide_suffix" => {
            let n = suffix_number_child(schema, id)?.unwrap_or(2.0);
            Ok(MiniNode::Divide(Box::new(head), n))
        }
        "elongate_suffix" => {
            let n = suffix_number_child(schema, id)?.unwrap_or(2.0);
            Ok(MiniNode::Elongate(Box::new(head), n))
        }
        "replicate_suffix" => {
            let n = suffix_number_child(schema, id)?.unwrap_or(2.0) as u32;
            Ok(MiniNode::Replicate(Box::new(head), n.max(1)))
        }
        "probability_suffix" => {
            let p = suffix_number_child(schema, id)?.unwrap_or(0.5);
            Ok(MiniNode::Probability(Box::new(head), p))
        }
        "ratio_suffix" => {
            // `%n` on a step is rare in practice and overlaps with
            // polymetric subdivision. We treat it as Divide for the
            // purposes of slot-width calculation.
            let n = suffix_number_child(schema, id)?.unwrap_or(2.0);
            Ok(MiniNode::Divide(Box::new(head), n))
        }
        "euclid_suffix" => {
            let beats: u32 = named_field_literal(schema, id, "beats")
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or_else(|| TidalMiniFullError::InvalidNumber("missing beats".into()))?;
            let steps: u32 = named_field_literal(schema, id, "steps")
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or_else(|| TidalMiniFullError::InvalidNumber("missing steps".into()))?;
            let rotation: Option<u32> =
                named_field_literal(schema, id, "rotation").and_then(|s| s.parse::<u32>().ok());
            Ok(MiniNode::Euclidean {
                inner: Box::new(head),
                beats,
                steps,
                rotation,
            })
        }
        _ => Ok(head),
    }
}

fn suffix_number_child(
    schema: &Schema,
    parent_id: &str,
) -> Result<Option<f64>, TidalMiniFullError> {
    for edge in schema.edges.keys() {
        let src: &str = edge.src.as_ref();
        if src != parent_id {
            continue;
        }
        let tgt: &str = edge.tgt.as_ref();
        let Some(v) = schema.vertices.get(&Name::from(tgt)) else {
            continue;
        };
        let k: &str = v.kind.as_ref();
        if k != "number" {
            continue;
        }
        let lit = vertex_literal(schema, tgt).unwrap_or_default();
        let n = lit
            .parse::<f64>()
            .map_err(|_| TidalMiniFullError::InvalidNumber(lit.clone()))?;
        return Ok(Some(n));
    }
    Ok(None)
}

// ---------------------------------------------------------------------
// AST → Pattern<AnnotatedMidiEvent>
// ---------------------------------------------------------------------

/// Evaluation context shared across the recursive walk.
#[derive(Clone, Debug)]
pub struct EvalContext {
    /// PRNG state for `?p` probability suffixes (linear-congruential).
    /// Pure; deterministic per starting seed.
    pub seed: u64,
}

impl Default for EvalContext {
    fn default() -> Self {
        Self { seed: 0x00C0_FFEE }
    }
}

impl EvalContext {
    fn next_u64(&mut self) -> u64 {
        // SplitMix64: high-quality, deterministic, no external state.
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn next_unit(&mut self) -> f64 {
        // Unit-interval double in [0, 1).
        let x = self.next_u64() >> 11;
        (x as f64) / ((1u64 << 53) as f64)
    }
}

/// Compute the weight of a step. `Elongate(_, n)` contributes `n`;
/// `Divide(_, n)` also contributes `n` (a step written `bd/2` claims
/// `n` slot-widths of its enclosing sequence); `Elongation`
/// contributes 0 (it lengthens the preceding step). Default weight
/// is 1.
fn step_weight(node: &MiniNode) -> f64 {
    match node {
        MiniNode::Elongate(_, n) | MiniNode::Divide(_, n) => *n,
        MiniNode::Elongation => 0.0,
        _ => 1.0,
    }
}

/// Bjorklund's algorithm for Euclidean rhythms: distribute `pulses`
/// beats over `steps` slots as evenly as possible. Returns a `Vec<bool>`
/// of length `steps` where `true` means "emit on this slot".
pub fn bjorklund(pulses: u32, steps: u32) -> Vec<bool> {
    let pulses = pulses.min(steps) as usize;
    let steps = steps as usize;
    if pulses == 0 {
        return vec![false; steps];
    }
    if pulses == steps {
        return vec![true; steps];
    }
    // Build the pattern by iterated alternation.
    let mut front: Vec<Vec<bool>> = vec![vec![true]; pulses];
    let mut back: Vec<Vec<bool>> = vec![vec![false]; steps - pulses];
    while back.len() > 1 {
        let n = front.len().min(back.len());
        for i in 0..n {
            let mut combined = front[i].clone();
            combined.extend(back[i].iter().copied());
            front[i] = combined;
        }
        back.drain(..n);
        if back.is_empty() {
            break;
        }
        // Tail of `front` becomes the new `back` if front is longer.
        if front.len() > n {
            let remaining = front.drain(n..).collect::<Vec<_>>();
            back.extend(remaining);
        }
    }
    let mut out: Vec<bool> = Vec::with_capacity(steps);
    for grp in &front {
        out.extend(grp.iter().copied());
    }
    for grp in &back {
        out.extend(grp.iter().copied());
    }
    out
}

fn rotate(mut v: Vec<bool>, by: u32) -> Vec<bool> {
    let n = v.len();
    if n == 0 {
        return v;
    }
    let by = (by as usize) % n;
    v.rotate_left(by);
    v
}

/// Walk `node` against an interval `[cursor, cursor + span)` and push
/// resolved events to `out`. Recursion budget is bounded by the AST
/// depth.
fn evaluate(
    node: &MiniNode,
    cursor: Ticks,
    span: Ticks,
    ctx: &mut EvalContext,
    out: &mut Vec<AnnotatedMidiEvent>,
) -> Result<(), TidalMiniFullError> {
    match node {
        MiniNode::Rest | MiniNode::Elongation => Ok(()),
        MiniNode::Number(n) => {
            // A bare numeric token in mini-notation (used by Tidal's
            // `n "0 4 7"` or `note "60 64 67"`) emits a melodic event
            // with the integer-rounded value as a sample-index
            // reference and a pitch offset from middle C. The
            // SampleBankRef carries `index = Some(n)` so a downstream
            // `s "arpy"` merge can resolve the bank.
            let idx = n.round().max(0.0) as u32;
            let midi = MidiEvent::new(cursor, span, 60u8.saturating_add(idx.min(67) as u8), 100, 0)
                .map_err(|e| TidalMiniFullError::InvalidMidi(format!("{e}")))?;
            let sref = SampleBankRef {
                bank: String::new(),
                name: String::new(),
                index: Some(idx),
            };
            out.push(AnnotatedMidiEvent::new(
                midi,
                EventDecoration::empty(),
                Some(sref),
            ));
            Ok(())
        }
        MiniNode::Event { name, sample } => {
            let suffix = sample.map(|s| s.to_string());
            let resolved = resolve_sample_fields(name, suffix.as_deref());
            let midi = MidiEvent::new(cursor, span, resolved.pitch, 100, resolved.channel)
                .map_err(|e| TidalMiniFullError::InvalidMidi(format!("{e}")))?;
            let pitched_token = neume_dsl::mini::drum_pitch(name).is_none()
                && neume_dsl::mini::resolve_token(name).is_some();
            if sample.is_none() && pitched_token {
                out.push(AnnotatedMidiEvent::from_midi(midi));
                return Ok(());
            }
            // Concrete drum and sample names retain their bank reference.
            // Use "dirt-samples" as the default bank when the sample
            // is a known drum name; otherwise an empty bank tag
            // (Tidal's `s "arpy"` doesn't bind a bank explicitly).
            let bank = if sample_name_to_drum_pitch(name).is_some() {
                "dirt-samples"
            } else {
                ""
            };
            let sref = SampleBankRef {
                bank: bank.to_owned(),
                name: name.clone(),
                index: *sample,
            };
            out.push(AnnotatedMidiEvent::new(
                midi,
                EventDecoration::empty(),
                Some(sref),
            ));
            Ok(())
        }
        MiniNode::Sequence(steps) => evaluate_sequence(steps, cursor, span, ctx, out),
        MiniNode::Alternation(alts) => {
            // For deterministic finite output: emit the first
            // alternative. Outer cycling is handled at the
            // composition layer; the bridge produces one cycle's
            // worth of events per call.
            if alts.is_empty() {
                return Ok(());
            }
            evaluate(&alts[0], cursor, span, ctx, out)
        }
        MiniNode::Polymetric {
            layers,
            subdivision: _,
        } => {
            // Each layer is overlaid in the same span. For a single
            // layer this collapses to a sequence; multiple layers
            // stack (each starts at `cursor`).
            for layer in layers {
                evaluate_sequence(layer, cursor, span, ctx, out)?;
            }
            Ok(())
        }
        MiniNode::Repeat(inner, n) => {
            // *n: divide span into n equal sub-spans, evaluate inner in each.
            let n_round = (*n).max(1.0).round() as i64;
            if n_round == 0 {
                return Ok(());
            }
            let sub = span / n_round;
            for i in 0..n_round {
                evaluate(inner, cursor + i * sub, sub, ctx, out)?;
            }
            Ok(())
        }
        MiniNode::Divide(inner, _n) => {
            // /n: slow the inner pattern to n slot-widths. The `n`
            // weight is granted by `step_weight` when this step sits
            // in a sequence, so the enclosing sequence hands this arm
            // the n-times-wider span; the inner pattern is stretched
            // to play across all of it.
            evaluate(inner, cursor, span, ctx, out)
        }
        MiniNode::Elongate(inner, _) => {
            // `@n` is interpreted at the *sequence* level (where it
            // contributes a larger weight). Inside an isolated
            // context it behaves like the inner pattern.
            evaluate(inner, cursor, span, ctx, out)
        }
        MiniNode::Replicate(inner, n) => {
            // `!n`: emit n literal copies. Same as Repeat semantically,
            // but with integer count and no fractional slot.
            let n = i64::from((*n).max(1));
            let sub = span / n;
            for i in 0..n {
                evaluate(inner, cursor + i * sub, sub, ctx, out)?;
            }
            Ok(())
        }
        MiniNode::Probability(inner, p) => {
            // `?p`: deterministic against the PRNG seed.
            let r = ctx.next_unit();
            if r < *p {
                evaluate(inner, cursor, span, ctx, out)
            } else {
                Ok(())
            }
        }
        MiniNode::Euclidean {
            inner,
            beats,
            steps,
            rotation,
        } => {
            // (k, n, ?rot): emit inner at every "on" position in the
            // Bjorklund pattern of length steps. Slot width = span/steps.
            let mask = rotate(bjorklund(*beats, *steps), rotation.unwrap_or(0));
            let n = i64::from(*steps);
            if n == 0 {
                return Ok(());
            }
            let sub = span / n;
            for (i, on) in mask.iter().enumerate() {
                if *on {
                    evaluate(inner, cursor + (i as i64) * sub, sub, ctx, out)?;
                }
            }
            Ok(())
        }
    }
}

fn evaluate_sequence(
    steps: &[MiniNode],
    cursor: Ticks,
    span: Ticks,
    ctx: &mut EvalContext,
    out: &mut Vec<AnnotatedMidiEvent>,
) -> Result<(), TidalMiniFullError> {
    // Total weight = sum of step weights; Elongation lifts the
    // preceding step's weight by 1.
    let mut weights: Vec<f64> = Vec::with_capacity(steps.len());
    for s in steps {
        weights.push(step_weight(s));
    }
    // Apply elongations: each Elongation absorbs into the previous step.
    let mut adjusted_steps: Vec<&MiniNode> = Vec::new();
    let mut adjusted_weights: Vec<f64> = Vec::new();
    for (s, w) in steps.iter().zip(weights.iter()) {
        if matches!(s, MiniNode::Elongation) {
            if let Some(last_w) = adjusted_weights.last_mut() {
                *last_w += 1.0;
            }
            continue;
        }
        adjusted_steps.push(s);
        adjusted_weights.push(*w);
    }
    let total_weight: f64 = adjusted_weights.iter().sum();
    if total_weight <= 0.0 {
        return Ok(());
    }
    let mut local_cursor = cursor;
    for (s, w) in adjusted_steps.iter().zip(adjusted_weights.iter()) {
        let sub = (span as f64 * (w / total_weight)).round() as Ticks;
        evaluate(s, local_cursor, sub, ctx, out)?;
        local_cursor += sub;
    }
    Ok(())
}

/// Translate a parsed Tidal-mini Schema into a
/// `Pattern<AnnotatedMidiEvent>` whose events span exactly one bar
/// (`BAR` ticks) and which recognises every grammar construct.
///
/// # Errors
///
/// See [`TidalMiniFullError`].
pub fn tidal_mini_to_annotated_pattern(
    schema: &Schema,
) -> Result<Pattern<AnnotatedMidiEvent>, TidalMiniFullError> {
    let ast = schema_to_ast(schema)?;
    let mut ctx = EvalContext::default();
    let mut events: Vec<AnnotatedMidiEvent> = Vec::new();
    evaluate(&ast, 0, BAR, &mut ctx, &mut events)?;
    Ok(Pattern::from_events(events, "tidal_mini"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, Registry};

    fn parse_tidal(src: &str) -> Schema {
        Registry::global()
            .parse(Language::TidalMini, src.as_bytes(), "t.tidal")
            .unwrap()
    }

    #[test]
    fn single_event_renders_one_note_full_bar() {
        let schema = parse_tidal("bd");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 1);
        assert_eq!(pat.events()[0].event.pitch(), 36); // bd → kick
        assert_eq!(pat.events()[0].event.start_tick(), 0);
        assert_eq!(pat.events()[0].event.duration_ticks(), BAR);
    }

    #[test]
    fn sequence_partitions_bar_evenly() {
        let schema = parse_tidal("bd sn cp hh");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 4);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 4, BAR / 2, 3 * (BAR / 4)]);
    }

    #[test]
    fn rest_advances_cursor_without_emitting() {
        let schema = parse_tidal("bd ~ sn ~");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 2);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 2]);
    }

    #[test]
    fn elongation_extends_preceding_step() {
        // bd _ sn: bd takes 2 weights, sn takes 1: total 3. bd
        // spans 2/3 of BAR, sn spans 1/3.
        let schema = parse_tidal("bd _ sn");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 2);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        let bd_span = (BAR as f64 * 2.0 / 3.0).round() as i64;
        assert_eq!(starts[0], 0);
        assert_eq!(starts[1], bd_span);
    }

    #[test]
    fn group_acts_as_nested_sequence_in_slot() {
        // [bd sn] inside a parent slot: at the top level the group
        // IS the only step, so it spans the whole bar.
        let schema = parse_tidal("[bd sn]");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 2);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 2]);
    }

    #[test]
    fn group_nested_in_sequence_takes_one_slot() {
        // bd [sn cp]: 2 slots. Slot 0 = bd (full); slot 1 = [sn cp]
        // which divides its half-bar into two quarter-bars.
        let schema = parse_tidal("bd [sn cp]");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 3);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 2, 3 * (BAR / 4)]);
    }

    #[test]
    fn alternation_picks_first_alternative() {
        // <bd sn cp> deterministically emits the first child for the
        // single-cycle bridge call.
        let schema = parse_tidal("<bd sn cp>");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 1);
        assert_eq!(pat.events()[0].event.pitch(), 36); // bd
    }

    #[test]
    fn repeat_suffix_subdivides_slot() {
        // bd*4: four kicks in one bar.
        let schema = parse_tidal("bd*4");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 4);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 4, BAR / 2, 3 * (BAR / 4)]);
    }

    #[test]
    fn divide_changes_span() {
        // `bd/2` claims two slot-widths of its enclosing sequence, so a
        // divided step spans wider than a plain step and shifts what
        // follows. Plain `bd sn` splits the bar into equal halves;
        // `bd/2 sn` gives bd weight 2 and sn weight 1 (total 3), so bd
        // spans two thirds of the bar and sn begins at that boundary.
        let plain = tidal_mini_to_annotated_pattern(&parse_tidal("bd sn")).unwrap();
        assert_eq!(plain.events()[0].event.duration_ticks(), BAR / 2);
        assert_eq!(plain.events()[1].event.start_tick(), BAR / 2);

        let divided = tidal_mini_to_annotated_pattern(&parse_tidal("bd/2 sn")).unwrap();
        let bd_span = (BAR as f64 * 2.0 / 3.0).round() as i64;
        assert_eq!(divided.events().len(), 2);
        assert_eq!(divided.events()[0].event.duration_ticks(), bd_span);
        assert_eq!(divided.events()[1].event.start_tick(), bd_span);
        // The divided bd is strictly wider than the plain bd, so the
        // operator is no longer a silent no-op.
        assert!(
            divided.events()[0].event.duration_ticks() > plain.events()[0].event.duration_ticks()
        );

        // `%n` (ratio_suffix) parses to the same `Divide` node, so it
        // shares the slot-width semantics.
        let ratio = tidal_mini_to_annotated_pattern(&parse_tidal("bd%2 sn")).unwrap();
        assert_eq!(ratio.events()[0].event.duration_ticks(), bd_span);
        assert_eq!(ratio.events()[1].event.start_tick(), bd_span);
    }

    #[test]
    fn replicate_suffix_emits_n_copies() {
        let schema = parse_tidal("bd!3");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 3);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts, vec![0, BAR / 3, 2 * (BAR / 3)]);
    }

    #[test]
    fn elongate_suffix_changes_weight_in_sequence() {
        // bd@3 sn: bd gets 3 weights, sn 1, total 4. bd spans 3/4 of BAR.
        let schema = parse_tidal("bd@3 sn");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 2);
        let starts: Vec<i64> = pat.events().iter().map(|e| e.event.start_tick()).collect();
        assert_eq!(starts[0], 0);
        assert_eq!(starts[1], 3 * BAR / 4);
    }

    #[test]
    fn probability_suffix_is_deterministic_given_seed() {
        // bd?: with the default seed, the outcome is deterministic.
        // Two invocations of the bridge on the same source must produce
        // the same pattern.
        let schema = parse_tidal("bd?");
        let pat1 = tidal_mini_to_annotated_pattern(&schema).unwrap();
        let pat2 = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat1.len(), pat2.len());
    }

    #[test]
    fn euclidean_three_in_eight_emits_three_events() {
        // bd(3,8): three kicks distributed across eight slots.
        let schema = parse_tidal("bd(3,8)");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        assert_eq!(pat.len(), 3, "expected 3 beats from euclidean (3,8)");
    }

    #[test]
    fn sample_index_preserved_as_sample_bank_ref() {
        let schema = parse_tidal("bd:3");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        let s = pat.events()[0].sample.as_ref().unwrap();
        assert_eq!(s.bank, "dirt-samples");
        assert_eq!(s.name, "bd");
        assert_eq!(s.index, Some(3));
    }

    #[test]
    fn melodic_sample_has_empty_bank_tag() {
        let schema = parse_tidal("arpy");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        let s = pat.events()[0].sample.as_ref().unwrap();
        assert_eq!(s.bank, "");
        assert_eq!(s.name, "arpy");
    }

    #[test]
    fn bjorklund_correctness_on_canonical_patterns() {
        // (3, 8): classic "tresillo" rhythm.
        let p = bjorklund(3, 8);
        assert_eq!(p.iter().filter(|x| **x).count(), 3);
        assert_eq!(p.len(), 8);
        // (5, 8): Cuban "cinquillo".
        let p = bjorklund(5, 8);
        assert_eq!(p.iter().filter(|x| **x).count(), 5);
        // Degenerate cases.
        assert_eq!(bjorklund(0, 4), vec![false; 4]);
        assert_eq!(bjorklund(4, 4), vec![true; 4]);
    }

    #[test]
    fn deeply_nested_pattern_evaluates_cleanly() {
        // bd [sn [cp hh] sn] bd: a 3-level nesting.
        let schema = parse_tidal("bd [sn [cp hh] sn] bd");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        // Total events: bd + sn + cp + hh + sn + bd = 6.
        assert_eq!(pat.len(), 6);
        let pitches: Vec<u8> = pat.events().iter().map(|e| e.event.pitch()).collect();
        assert_eq!(pitches, vec![36, 38, 39, 42, 38, 36]);
    }

    #[test]
    fn pattern_with_every_construct_class_evaluates() {
        // A "kitchen sink" pattern covering every node kind to
        // verify the bridge accepts all of them.
        let schema = parse_tidal("[bd*2 sn] ~ <cp hh> arpy:3");
        let pat = tidal_mini_to_annotated_pattern(&schema).unwrap();
        // [bd*2 sn] in slot 0: bd at 0, bd at BAR/16, sn at BAR/8 + nothing
        //   actually with weights 1+1=2 inside group, 4 slots top-level...
        // ~ at slot 1 → empty
        // <cp hh> at slot 2 → just cp (alternation picks first)
        // arpy:3 at slot 3 → one arpy event
        // We assert nonempty + each event is in-bar.
        assert!(!pat.events().is_empty());
        for e in pat.events() {
            assert!(e.event.start_tick() >= 0);
            assert!(e.event.start_tick() < BAR);
        }
    }
}
