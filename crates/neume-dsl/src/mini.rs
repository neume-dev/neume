//! Tidal/Strudel-style mini-notation parser.
//!
//! Surface syntax (the subset shared between Tidal and Strudel):
//!
//! - `bd`, `cp`, `sn`, ... drum sample names; resolved through a
//!   General-MIDI subset table (see [`drum_pitch`]).
//! - `c4`, `ds5`, `a#3`, `db5` pitched notes (case-insensitive).
//! - `~` explicit rest.
//! - `a b c` sequential; tokens share the bar by their weights.
//! - `[a b c]` nested subdivision; children share the parent's slot.
//! - `a*N` repeat token N times, all squeezed into the parent slot.
//! - `a/N` slowdown syntax; finite mini-patterns give it the assigned slot.
//! - `a@N` assign N units of weight to the token or group (default one).
//!
//! Parsing is hand-rolled (no tree-sitter dependency) and pure: a
//! tokeniser feeds a recursive-descent parser into a small AST,
//! which a walker materialises into a [`neume_core::Pattern<MidiEvent>`].

use neume_core::ticks::{BAR, Ticks};
use neume_core::{MidiEvent, Pattern, TickRange};
use neume_hierarchy::{TimeTree, allocate_weighted_spans};
use thiserror::Error;

const TIDAL_DRUMS: &[(&str, u8)] = &[
    ("bd", 36),
    ("kick", 36),
    ("sd", 38),
    ("sn", 38),
    ("snare", 38),
    ("rim", 37),
    ("sidestick", 37),
    ("cp", 39),
    ("clap", 39),
    ("lt", 41),
    ("tom", 41),
    ("hh", 42),
    ("hat", 42),
    ("ph", 44),
    ("pedal", 44),
    ("mt", 47),
    ("oh", 46),
    ("ohh", 46),
    ("ht", 50),
    ("cr", 49),
    ("cymbal", 49),
    ("crash", 49),
    ("rd", 51),
    ("ride", 51),
    ("ch", 52),
    ("china", 52),
    ("tb", 54),
    ("tambourine", 54),
    ("sh", 70),
    ("shaker", 70),
    ("sk", 70),
    ("cb", 56),
    ("cowbell", 56),
];

const PITCH_OFFSETS: [(char, i32); 7] = [
    ('c', 0),
    ('d', 2),
    ('e', 4),
    ('f', 5),
    ('g', 7),
    ('a', 9),
    ('b', 11),
];

/// Resolve a Tidal drum name to its General-MIDI percussion pitch.
pub fn drum_pitch(name: &str) -> Option<u8> {
    TIDAL_DRUMS
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
}

/// Resolve a single mini-notation token to a MIDI pitch:
/// drum-name lookup, then bare integer, then pitched form
/// `letter [#|s|b] octave`. Returns `None` for rests and unrecognised
/// tokens.
pub fn resolve_token(token: &str) -> Option<u8> {
    if token.is_empty() {
        return None;
    }
    if let Some(p) = drum_pitch(token) {
        return Some(p);
    }
    let (sign, body) = if let Some(stripped) = token.strip_prefix('-') {
        (-1_i64, stripped)
    } else {
        (1, token)
    };
    if !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) {
        let n: i64 = body.parse().ok()?;
        let v = sign * n;
        if (0..=127).contains(&v) {
            return Some(v as u8);
        }
        return None;
    }

    let head = token.as_bytes()[0].to_ascii_lowercase() as char;
    let pitch_class = PITCH_OFFSETS
        .iter()
        .find(|(c, _)| *c == head)
        .map(|(_, v)| *v)?;
    let mut rest = &token[1..];
    let mut accidental = 0;
    if let Some(stripped) = rest.strip_prefix('#').or_else(|| rest.strip_prefix('s')) {
        accidental = 1;
        rest = stripped;
    } else if let Some(stripped) = rest.strip_prefix('b') {
        // A `b` is a flat only when a (possibly negative) octave
        // follows; otherwise it is the pitch letter `b` itself.
        let octave_follows = stripped
            .strip_prefix('-')
            .unwrap_or(stripped)
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_digit());
        if octave_follows {
            accidental = -1;
            rest = stripped;
        }
    }
    if rest.is_empty() {
        return None;
    }
    let (rest_sign, rest_body) = if let Some(stripped) = rest.strip_prefix('-') {
        (-1, stripped)
    } else {
        (1, rest)
    };
    if rest_body.is_empty() || !rest_body.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let octave: i32 = rest_body.parse().ok()?;
    let octave = rest_sign * octave;
    let midi = (octave + 1) * 12 + pitch_class + accidental;
    if (0..=127).contains(&midi) {
        Some(midi as u8)
    } else {
        None
    }
}

/// Active modal-degree mapping for `^1`, `^2`, ... mini-notation tokens.
///
/// Degree numbers are one-based and continue across octaves (`^8` in a
/// seven-note frame is the tonic one octave above `^1`). A trailing `+` or
/// `-` applies a chromatic semitone alteration after resolving the degree.
#[derive(Copy, Clone, Debug)]
pub struct MiniDegrees<'a> {
    /// Ascending tuning-degree coordinates of the active modal frame.
    pub coordinates: &'a [u32],
    /// Number of equal divisions in the frame's tuning period.
    pub degree_count: u32,
    /// MIDI tonic used for degree one.
    pub root: u8,
}

fn resolve_degree_token(token: &str, degrees: MiniDegrees<'_>) -> Option<u8> {
    let body = token.strip_prefix('^')?;
    let alteration = body
        .chars()
        .rev()
        .take_while(|character| matches!(character, '+' | '-'))
        .fold(0_i32, |sum, character| {
            sum + if character == '+' { 1 } else { -1 }
        });
    let number_len = body.len().saturating_sub(
        body.chars()
            .rev()
            .take_while(|c| matches!(c, '+' | '-'))
            .count(),
    );
    let degree: i32 = body.get(..number_len)?.parse().ok()?;
    if degree == 0 || degrees.coordinates.is_empty() || degrees.degree_count == 0 {
        return None;
    }
    let zero_based = degree - 1;
    let frame_len = i32::try_from(degrees.coordinates.len()).ok()?;
    let octave = zero_based.div_euclid(frame_len);
    let index = usize::try_from(zero_based.rem_euclid(frame_len)).ok()?;
    let coordinate = i32::try_from(*degrees.coordinates.get(index)?).ok()?;
    let semitones = (coordinate * 12 + i32::try_from(degrees.degree_count).ok()? / 2)
        / i32::try_from(degrees.degree_count).ok()?;
    let midi = i32::from(degrees.root) + octave * 12 + semitones + alteration;
    u8::try_from(midi).ok().filter(|pitch| *pitch <= 127)
}

/// The Tidal drum-name aliases that [`resolve_token`] recognises,
/// exposed for did-you-mean diagnostics on unknown tokens.
#[must_use]
pub fn tidal_drum_names() -> Vec<&'static str> {
    TIDAL_DRUMS.iter().map(|(k, _)| *k).collect()
}

/// One node of the mini-notation AST.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MiniNode {
    /// Bare token: drum / pitched / numeric literal, carrying its
    /// source byte offset for diagnostics.
    Token {
        /// The token text.
        text: String,
        /// Byte offset of the token within the mini-notation source.
        byte: usize,
    },
    /// Typed finite-domain hole, accepted by template-aware consumers.
    Hole {
        /// Harmonic-field degree hole for `?d`, concrete pitch hole for `?`.
        degree: bool,
        /// Byte offset of the hole within the mini-notation source.
        byte: usize,
    },
    /// Explicit rest (`~`).
    Rest,
    /// Nested group `[...]` of children.
    Group(Vec<MiniNode>),
    /// `child * count` repeat (count >= 1).
    Repeat(Box<MiniNode>, u32),
    /// `child / divisor` slowdown (divisor >= 1).
    Slow(Box<MiniNode>, u32),
    /// `child @ weight` consumes this many shares of its enclosing sequence.
    Elongate(Box<MiniNode>, u32),
}

impl MiniNode {
    fn slot_weight(&self) -> u32 {
        match self {
            Self::Elongate(_, weight) => *weight,
            Self::Repeat(child, _) | Self::Slow(child, _) => child.slot_weight(),
            _ => 1,
        }
    }
}

/// Errors raised while parsing mini-notation.
#[derive(Debug, Error)]
pub enum MiniError {
    /// Unmatched closing bracket.
    #[error("unmatched `]` at byte {byte}")]
    UnmatchedClose {
        /// Source byte offset.
        byte: usize,
    },
    /// Unmatched opening bracket.
    #[error("unclosed `[`")]
    UnmatchedOpen,
    /// `*`, `/`, or `@` lacked a following count.
    #[error("`{op}` missing count at byte {byte}")]
    MissingCount {
        /// The offending operator (`*`, `/`, or `@`).
        op: char,
        /// Source byte offset.
        byte: usize,
    },
    /// `*`, `/`, or `@` count couldn't be parsed or validated.
    #[error("invalid count `{token}` after `{op}`")]
    InvalidCount {
        /// Operator.
        op: char,
        /// The text that failed to parse.
        token: String,
    },
    /// A token resolved to neither a drum name, a pitched note, nor a
    /// numeric literal.
    #[error("unknown token `{token}` at byte {byte}")]
    UnknownToken {
        /// The unrecognised token text.
        token: String,
        /// Byte offset of the token within the mini-notation source.
        byte: usize,
    },
    /// A typed hole reached ordinary mini materialization without a solver.
    #[error("unresolved mini-notation hole `{hole}` at byte {byte}")]
    UnresolvedHole {
        /// Source spelling (`?` or `?d`).
        hole: &'static str,
        /// Byte offset within the mini-notation source.
        byte: usize,
    },
    /// Degree interpretation was selected without an explicit pitch origin.
    #[error("modal degree notation requires `@root`, `@key`, or an explicit generator start")]
    MissingDegreeRoot,
    /// A resolved token failed MIDI-event construction.
    #[error("token `{token}` at byte {byte} could not build a MIDI event: {detail}")]
    EventConstruction {
        /// The offending token text.
        token: String,
        /// Byte offset of the token within the mini-notation source.
        byte: usize,
        /// The underlying construction error.
        detail: String,
    },
}

/// Parse mini-notation source into the [`MiniNode`] AST.
pub fn parse_mini_ast(source: &str) -> Result<MiniNode, MiniError> {
    let tokens = tokenise(source);
    let mut cursor = 0;
    let nodes = parse_sequence(&tokens, &mut cursor)?;
    if cursor < tokens.len() {
        return Err(MiniError::UnmatchedClose {
            byte: tokens[cursor].byte,
        });
    }
    Ok(MiniNode::Group(nodes))
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    text: String,
    byte: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum TokenKind {
    Word,
    Tilde,
    OpenBracket,
    CloseBracket,
    Star,
    Slash,
    At,
}

fn tokenise(source: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'~' => {
                out.push(Token {
                    kind: TokenKind::Tilde,
                    text: "~".into(),
                    byte: i,
                });
                i += 1;
            }
            b'[' => {
                out.push(Token {
                    kind: TokenKind::OpenBracket,
                    text: "[".into(),
                    byte: i,
                });
                i += 1;
            }
            b']' => {
                out.push(Token {
                    kind: TokenKind::CloseBracket,
                    text: "]".into(),
                    byte: i,
                });
                i += 1;
            }
            b'*' => {
                out.push(Token {
                    kind: TokenKind::Star,
                    text: "*".into(),
                    byte: i,
                });
                i += 1;
            }
            b'/' => {
                out.push(Token {
                    kind: TokenKind::Slash,
                    text: "/".into(),
                    byte: i,
                });
                i += 1;
            }
            b'@' => {
                out.push(Token {
                    kind: TokenKind::At,
                    text: "@".into(),
                    byte: i,
                });
                i += 1;
            }
            _ => {
                let start = i;
                while i < bytes.len() {
                    let c = bytes[i];
                    if matches!(
                        c,
                        b' ' | b'\t' | b'\n' | b'\r' | b'~' | b'[' | b']' | b'*' | b'/' | b'@'
                    ) {
                        break;
                    }
                    i += 1;
                }
                let text = std::str::from_utf8(&bytes[start..i])
                    .unwrap_or_default()
                    .to_owned();
                out.push(Token {
                    kind: TokenKind::Word,
                    text,
                    byte: start,
                });
            }
        }
    }
    out
}

/// Per-event byte ranges (relative to the mini-notation source) for
/// the *linear-sequence* subset of mini-notation: a top-level
/// sequence of `Word` and `Tilde` tokens, no brackets, no
/// multipliers, slowdowns, or custom weights.
///
/// Returns `None` when the source contains any of those non-linear
/// constructs (`[`, `]`, `*`, `/`, `@`). The caller falls back to a
/// coarser highlight in that case.
///
/// Returns a [`Vec`] whose i-th entry is the `(start, end)` byte
/// range of the i-th *event-emitting* token within `source`. `~`
/// rests do not contribute entries: they advance the playback time
/// cursor but emit no event, so they map to no highlight.
///
/// ## Why a separate entry point
///
/// The materialising parser in [`parse_mini`] returns a
/// [`Pattern<MidiEvent>`] whose events are sorted by `start_tick`
/// For a linear sequence the order matches the order of Word
/// tokens in `source`. Callers can therefore zip the
/// [`Pattern`]'s events with this function's output 1-to-1 and
/// know the byte range each event came from. The fine-grained
/// strudel-style highlight in the TUI uses exactly that pairing.
///
/// Non-linear mini-notation (`[bd sn]*4`, `bd/2`, etc.) emits
/// events whose count and order are derived non-trivially from the
/// source tokens; the mapping to source bytes is many-to-one or
/// many-to-many. Until the AST carries per-event provenance,
/// [`linear_event_token_offsets`] declines to compute the mapping
/// and the caller falls back to the voice-level highlight.
#[must_use]
pub fn linear_event_token_offsets(source: &str) -> Option<Vec<(usize, usize)>> {
    let toks = tokenise(source);
    let mut out: Vec<(usize, usize)> = Vec::new();
    for t in &toks {
        match t.kind {
            TokenKind::Word => {
                let len = t.text.len();
                out.push((t.byte, t.byte + len));
            }
            TokenKind::Tilde => {
                // Rest: no event emitted, no entry contributed.
            }
            TokenKind::OpenBracket
            | TokenKind::CloseBracket
            | TokenKind::Star
            | TokenKind::Slash
            | TokenKind::At => {
                // Non-linear construct → decline.
                return None;
            }
        }
    }
    Some(out)
}

fn parse_sequence(tokens: &[Token], cursor: &mut usize) -> Result<Vec<MiniNode>, MiniError> {
    let mut out = Vec::new();
    while *cursor < tokens.len() {
        if tokens[*cursor].kind == TokenKind::CloseBracket {
            break;
        }
        let node = parse_atom(tokens, cursor)?;
        let with_suffix = parse_suffixes(tokens, cursor, node)?;
        out.push(with_suffix);
    }
    Ok(out)
}

fn parse_atom(tokens: &[Token], cursor: &mut usize) -> Result<MiniNode, MiniError> {
    let tok = &tokens[*cursor];
    match tok.kind {
        TokenKind::Tilde => {
            *cursor += 1;
            Ok(MiniNode::Rest)
        }
        TokenKind::Word => {
            *cursor += 1;
            match tok.text.as_str() {
                "?" => Ok(MiniNode::Hole {
                    degree: false,
                    byte: tok.byte,
                }),
                "?d" => Ok(MiniNode::Hole {
                    degree: true,
                    byte: tok.byte,
                }),
                _ => Ok(MiniNode::Token {
                    text: tok.text.clone(),
                    byte: tok.byte,
                }),
            }
        }
        TokenKind::OpenBracket => {
            *cursor += 1;
            let inner = parse_sequence(tokens, cursor)?;
            if *cursor >= tokens.len() || tokens[*cursor].kind != TokenKind::CloseBracket {
                return Err(MiniError::UnmatchedOpen);
            }
            *cursor += 1;
            Ok(MiniNode::Group(inner))
        }
        TokenKind::CloseBracket => Err(MiniError::UnmatchedClose { byte: tok.byte }),
        TokenKind::Star | TokenKind::Slash | TokenKind::At => Err(MiniError::MissingCount {
            op: match tok.kind {
                TokenKind::Star => '*',
                TokenKind::Slash => '/',
                _ => '@',
            },
            byte: tok.byte,
        }),
    }
}

fn parse_suffixes(
    tokens: &[Token],
    cursor: &mut usize,
    mut node: MiniNode,
) -> Result<MiniNode, MiniError> {
    while let Some(operator) = tokens.get(*cursor) {
        let op = match operator.kind {
            TokenKind::Star => '*',
            TokenKind::Slash => '/',
            TokenKind::At => '@',
            _ => break,
        };
        *cursor += 1;
        let token = tokens
            .get(*cursor)
            .filter(|token| token.kind == TokenKind::Word)
            .ok_or(MiniError::MissingCount {
                op,
                byte: operator.byte,
            })?;
        let count = token
            .text
            .parse::<u32>()
            .ok()
            .filter(|&count| op != '@' || count != 0)
            .ok_or_else(|| MiniError::InvalidCount {
                op,
                token: token.text.clone(),
            })?;
        *cursor += 1;
        node = match operator.kind {
            TokenKind::Star => MiniNode::Repeat(Box::new(node), count.max(1)),
            TokenKind::Slash => MiniNode::Slow(Box::new(node), count.max(1)),
            _ => MiniNode::Elongate(Box::new(node), count),
        };
    }
    Ok(node)
}

/// Settings for [`parse_mini`].
#[derive(Copy, Clone, Debug)]
pub struct MiniOptions<'a> {
    /// Number of bars the source spans (default 1).
    pub duration_bars: u32,
    /// Ticks in one bar under the active meter and PPQ (default
    /// [`neume_core::ticks::BAR`], i.e. 4/4 at 480 PPQ). The source
    /// spans `duration_bars * bar_ticks` ticks in total.
    pub bar_ticks: Ticks,
    /// MIDI velocity emitted on every event (default 100).
    pub velocity: u8,
    /// MIDI channel (default 9 for General-MIDI percussion).
    pub channel: u8,
    /// `Pattern<MidiEvent>` name.
    pub name: &'a str,
}

impl Default for MiniOptions<'_> {
    fn default() -> Self {
        Self {
            duration_bars: 1,
            bar_ticks: BAR,
            velocity: 100,
            channel: 9,
            name: "",
        }
    }
}

/// Parse mini-notation source into a [`Pattern<MidiEvent>`].
pub fn parse_mini(source: &str, opts: &MiniOptions<'_>) -> Result<Pattern<MidiEvent>, MiniError> {
    parse_mini_inner(source, opts, None)
}

/// Parse mini notation with one-based modal-degree tokens resolved against an
/// active frame.
pub fn parse_mini_with_degrees(
    source: &str,
    opts: &MiniOptions<'_>,
    degrees: MiniDegrees<'_>,
) -> Result<Pattern<MidiEvent>, MiniError> {
    parse_mini_inner(source, opts, Some(degrees))
}

fn parse_mini_inner(
    source: &str,
    opts: &MiniOptions<'_>,
    degrees: Option<MiniDegrees<'_>>,
) -> Result<Pattern<MidiEvent>, MiniError> {
    let ast = parse_mini_ast(source)?;
    let span = i64::from(opts.duration_bars) * opts.bar_ticks;
    let mut events: Vec<MidiEvent> = Vec::new();
    emit_events(
        &ast,
        0,
        span,
        opts.velocity,
        opts.channel,
        degrees,
        &mut events,
    )?;
    Ok(Pattern::from_events(events, opts.name.to_owned()))
}

/// Convert a parsed mini-notation node into its weighted hierarchical form.
pub fn mini_to_timetree(node: &MiniNode) -> Result<TimeTree<MidiEvent>, MiniError> {
    mini_to_timetree_with_options(node, &MiniOptions::default())
}

/// Convert a parsed mini-notation node into a weighted time tree using the
/// event attributes from `options`.
pub fn mini_to_timetree_with_options(
    node: &MiniNode,
    options: &MiniOptions<'_>,
) -> Result<TimeTree<MidiEvent>, MiniError> {
    match node {
        MiniNode::Rest => Ok(TimeTree::rest(1)),
        MiniNode::Token { text, byte } => {
            let Some(pitch) = resolve_token(text) else {
                return Err(MiniError::UnknownToken {
                    token: text.clone(),
                    byte: *byte,
                });
            };
            let event = MidiEvent::new(0, 1, pitch, options.velocity, options.channel).map_err(
                |error| MiniError::EventConstruction {
                    token: text.clone(),
                    byte: *byte,
                    detail: error.to_string(),
                },
            )?;
            Ok(TimeTree::event(1, event))
        }
        MiniNode::Hole { degree, byte } => Err(MiniError::UnresolvedHole {
            hole: if *degree { "?d" } else { "?" },
            byte: *byte,
        }),
        MiniNode::Group(children) => Ok(TimeTree::node(
            1,
            children
                .iter()
                .map(|child| mini_to_timetree_with_options(child, options))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        MiniNode::Repeat(inner, count) => {
            let child = mini_to_timetree_with_options(inner, options)?;
            Ok(TimeTree::node(
                node.slot_weight(),
                std::iter::repeat_n(child, (*count).max(1) as usize).collect(),
            ))
        }
        MiniNode::Slow(inner, divisor) => {
            let mut child = mini_to_timetree_with_options(inner, options)?;
            child.weight = child.weight.saturating_mul((*divisor).max(1));
            Ok(TimeTree::node(node.slot_weight(), vec![child]))
        }
        MiniNode::Elongate(inner, weight) => {
            let mut child = mini_to_timetree_with_options(inner, options)?;
            child.weight = *weight;
            Ok(child)
        }
    }
}

fn emit_events(
    node: &MiniNode,
    start_tick: i64,
    span_ticks: i64,
    velocity: u8,
    channel: u8,
    degrees: Option<MiniDegrees<'_>>,
    out: &mut Vec<MidiEvent>,
) -> Result<(), MiniError> {
    match node {
        MiniNode::Rest => {}
        MiniNode::Token { text, byte } => {
            let Some(pitch) = degrees
                .and_then(|mapping| resolve_degree_token(text, mapping))
                .or_else(|| resolve_token(text))
            else {
                return Err(MiniError::UnknownToken {
                    token: text.clone(),
                    byte: *byte,
                });
            };
            match MidiEvent::new(start_tick, span_ticks.max(1), pitch, velocity, channel) {
                Ok(ev) => out.push(ev),
                Err(err) => {
                    return Err(MiniError::EventConstruction {
                        token: text.clone(),
                        byte: *byte,
                        detail: err.to_string(),
                    });
                }
            }
        }
        MiniNode::Hole { degree, byte } => {
            return Err(MiniError::UnresolvedHole {
                hole: if *degree { "?d" } else { "?" },
                byte: *byte,
            });
        }
        MiniNode::Group(children) => {
            if children.is_empty() {
                return Ok(());
            }
            let span = TickRange::new(start_tick, start_tick.saturating_add(span_ticks));
            let weights = children
                .iter()
                .map(MiniNode::slot_weight)
                .collect::<Vec<_>>();
            for (child, child_span) in children.iter().zip(allocate_weighted_spans(span, &weights))
            {
                emit_events(
                    child,
                    child_span.start,
                    child_span.length().max(1),
                    velocity,
                    channel,
                    degrees,
                    out,
                )?;
            }
        }
        MiniNode::Repeat(inner, count) => {
            let count = (*count).max(1) as usize;
            let span = TickRange::new(start_tick, start_tick.saturating_add(span_ticks));
            for inner_span in allocate_weighted_spans(span, &vec![1; count]) {
                emit_events(
                    inner,
                    inner_span.start,
                    inner_span.length().max(1),
                    velocity,
                    channel,
                    degrees,
                    out,
                )?;
            }
        }
        MiniNode::Slow(inner, _) => {
            // Finite mini-notation gives the child the assigned slot.
            emit_events(
                inner, start_tick, span_ticks, velocity, channel, degrees, out,
            )?;
        }
        MiniNode::Elongate(inner, _) => emit_events(
            inner, start_tick, span_ticks, velocity, channel, degrees, out,
        )?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drum_lookup_resolves_bd_to_36() {
        assert_eq!(drum_pitch("bd"), Some(36));
        assert_eq!(drum_pitch("snare"), Some(38));
    }

    #[test]
    fn pitched_token_round_trips_c4() {
        assert_eq!(resolve_token("c4"), Some(60));
        assert_eq!(resolve_token("a#3"), Some(58));
        assert_eq!(resolve_token("db5"), Some(73));
    }

    #[test]
    fn bare_integer_resolves_to_midi() {
        assert_eq!(resolve_token("60"), Some(60));
    }

    #[test]
    fn modal_degree_tokens_are_one_based_octave_aware_and_alterable() {
        let options = MiniOptions::default();
        let frame = MiniDegrees {
            coordinates: &[0, 2, 4, 5, 7, 9, 11],
            degree_count: 12,
            root: 60,
        };
        let pattern =
            parse_mini_with_degrees("^1 ^3 ^8 ^3-", &options, frame).expect("degree pattern");
        let pitches = pattern
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>();
        assert_eq!(pitches, vec![60, 64, 72, 63]);
    }

    #[test]
    fn flat_with_negative_octave_resolves() {
        // Bb-1 is B flat in octave -1: (0)*12 + 11 - 1 = 10.
        assert_eq!(resolve_token("Bb-1"), Some(10));
        // Gb-1 is G flat in octave -1: (0)*12 + 7 - 1 = 6.
        assert_eq!(resolve_token("gb-1"), Some(6));
        // A bare `b` pitch letter still resolves as B natural.
        assert_eq!(resolve_token("b4"), Some(71));
    }

    #[test]
    fn rest_emits_nothing() {
        let p = parse_mini("~", &MiniOptions::default()).unwrap();
        assert!(p.is_empty());
    }

    #[test]
    fn four_token_sequence_lays_out_at_quarter_intervals() {
        let p = parse_mini("bd ~ bd cp", &MiniOptions::default()).unwrap();
        let starts: Vec<i64> = p.events().iter().map(MidiEvent::start_tick).collect();
        assert_eq!(starts, vec![0, 960, 1440]);
    }

    #[test]
    fn group_subdivides_parent_slot_equally() {
        let p = parse_mini("bd [bd cp] sn", &MiniOptions::default()).unwrap();
        let starts: Vec<i64> = p.events().iter().map(MidiEvent::start_tick).collect();
        assert_eq!(starts, vec![0, 640, 960, 1280]);
    }

    #[test]
    fn star_repeat_squeezes_into_slot() {
        let p = parse_mini("bd*4", &MiniOptions::default()).unwrap();
        let starts: Vec<i64> = p.events().iter().map(MidiEvent::start_tick).collect();
        assert_eq!(starts, vec![0, 480, 960, 1440]);
    }

    #[test]
    fn ast_round_trip_for_grouped_input() {
        let ast = parse_mini_ast("bd [bd cp] sn").unwrap();
        let MiniNode::Group(top) = ast else {
            panic!("expected top-level Group");
        };
        assert_eq!(top.len(), 3);
        assert_eq!(
            top[0],
            MiniNode::Token {
                text: "bd".into(),
                byte: 0
            }
        );
        let MiniNode::Group(inner) = &top[1] else {
            panic!("expected nested Group at index 1");
        };
        assert_eq!(inner.len(), 2);
    }

    #[test]
    fn unmatched_close_bracket_errors() {
        assert!(matches!(
            parse_mini("bd ]", &MiniOptions::default()),
            Err(MiniError::UnmatchedClose { .. })
        ));
    }

    #[test]
    fn star_without_count_errors() {
        assert!(matches!(
            parse_mini("bd *", &MiniOptions::default()),
            Err(MiniError::MissingCount { op: '*', .. })
        ));
    }

    #[test]
    fn unknown_token_errors_with_byte() {
        let err = parse_mini("bdd ~ sn", &MiniOptions::default()).unwrap_err();
        match err {
            MiniError::UnknownToken { token, byte } => {
                assert_eq!(token, "bdd");
                assert_eq!(byte, 0);
            }
            other => panic!("expected UnknownToken, got {other:?}"),
        }
    }

    #[test]
    fn unknown_token_byte_points_past_leading_tokens() {
        let err = parse_mini("bd ~ zzz", &MiniOptions::default()).unwrap_err();
        match err {
            MiniError::UnknownToken { token, byte } => {
                assert_eq!(token, "zzz");
                assert_eq!(byte, 5);
            }
            other => panic!("expected UnknownToken, got {other:?}"),
        }
    }

    #[test]
    fn typed_holes_survive_ast_parsing_but_require_a_solver_to_materialize() {
        let ast = parse_mini_ast("? ?d").unwrap();
        assert_eq!(
            ast,
            MiniNode::Group(vec![
                MiniNode::Hole {
                    degree: false,
                    byte: 0,
                },
                MiniNode::Hole {
                    degree: true,
                    byte: 2,
                },
            ])
        );
        assert!(matches!(
            parse_mini("?d", &MiniOptions::default()),
            Err(MiniError::UnresolvedHole {
                hole: "?d",
                byte: 0
            })
        ));
    }

    #[test]
    fn valid_mini_still_schedules_unchanged() {
        let p = parse_mini("bd ~ bd cp", &MiniOptions::default()).unwrap();
        let starts: Vec<i64> = p.events().iter().map(MidiEvent::start_tick).collect();
        assert_eq!(starts, vec![0, 960, 1440]);
    }

    #[test]
    fn hierarchical_realisation_matches_flat_mini_semantics() {
        for source in [
            "bd ~ cp",
            "bd [sn cp] hh",
            "[bd [sn cp]]*2",
            "bd*3",
            "bd/2",
            "bd@2 [sn@3 cp] ~@2 hh",
            "bd@3*2 [sd cp]@2/2 hh",
            "bd*2@3 cp",
        ] {
            let options = MiniOptions::default();
            let flat = parse_mini(source, &options).unwrap();
            let ast = parse_mini_ast(source).unwrap();
            let tree = mini_to_timetree_with_options(&ast, &options).unwrap();
            let hierarchical =
                neume_hierarchy::realise(&tree, TickRange::new(0, options.bar_ticks));
            assert_eq!(
                flat.events(),
                hierarchical.events(),
                "hierarchical semantics drifted for `{source}`"
            );
        }
    }

    #[test]
    fn weight_validation_and_highlight_use_the_weighted_syntax() {
        assert!(matches!(
            parse_mini("c4@", &MiniOptions::default()),
            Err(MiniError::MissingCount { op: '@', byte: 2 })
        ));
        assert!(matches!(
            parse_mini("c4@0", &MiniOptions::default()),
            Err(MiniError::InvalidCount { op: '@', .. })
        ));
        assert_eq!(linear_event_token_offsets("c4@2 e4"), None);
    }

    #[test]
    fn weighted_allocation_preserves_every_tick() {
        let options = MiniOptions {
            bar_ticks: 10,
            ..MiniOptions::default()
        };
        let pattern = parse_mini("60 61 62", &options).unwrap();
        assert_eq!(
            pattern
                .events()
                .iter()
                .map(|event| (event.start_tick(), event.duration_ticks()))
                .collect::<Vec<_>>(),
            [(0, 4), (4, 3), (7, 3)]
        );
    }

    #[test]
    fn tidal_drum_names_exposes_bd_alias() {
        assert!(tidal_drum_names().contains(&"bd"));
    }
}
