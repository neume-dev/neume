//! Syntax highlighting for every foreign DSL exposed through the
//! language-view picker.
//!
//! Each authoring DSL is described by a [`LanguageSpec`] that lists
//! its comment syntax, string delimiters, number pattern, and keyword
//! sets. Imported interchange formats without an editor grammar use
//! explicit plain-text rendering. A small regex-driven tokeniser walks
//! authoring-language lines top-to-bottom and emits `Token`-tagged
//! spans that share the same theme roles as the native
//! [`crate::highlight`] tokeniser, so the TUI palette stays consistent
//! across views.
//!
//! Rationale: tree-sitter highlighting through panproto-grammars is
//! the strategic endpoint, but the editor pane needs *some*
//! highlighting today for every supported language so the user can
//! visually distinguish keywords, comments, strings, and numbers
//! while authoring in any view. The regex tokeniser here mirrors the
//! native highlighter's approach so the two stay structurally
//! parallel; switching to tree-sitter later is a pure replacement of
//! [`highlight_lines`] without touching call-sites.

use std::sync::OnceLock;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use regex::Regex;

use neume_foreign::Language;

use crate::theme::{Role, Theme};

/// Token category. Maps 1:1 onto theme roles so the foreign
/// highlighter shares the native palette.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Token {
    Comment,
    Keyword,
    String,
    Number,
    Operator,
    Identifier,
}

impl Token {
    fn style(self, theme: &Theme) -> Style {
        match self {
            Token::Comment => theme
                .style(Role::ForegroundDim)
                .add_modifier(Modifier::ITALIC),
            Token::Keyword => theme.style(Role::Motif).add_modifier(Modifier::BOLD),
            Token::String => theme.style(Role::Section),
            Token::Number => theme.style(Role::Clock),
            Token::Operator => theme.style(Role::ForegroundDim),
            Token::Identifier => theme.style(Role::Foreground),
        }
    }
}

/// Declarative description of a foreign DSL's lexical structure.
struct LanguageSpec {
    /// Line-comment lead string (e.g. `%`, `//`, `--`).
    line_comment: Option<&'static str>,
    /// Block-comment open / close pair if any.
    block_comment: Option<(&'static str, &'static str)>,
    /// String-literal delimiter characters. Every entry is a single
    /// `char` that opens and closes a string.
    string_delims: &'static [char],
    /// Reserved-word set; matched on word boundaries.
    keywords: &'static [&'static str],
    /// Operator characters that should render as
    /// [`Token::Operator`].
    operator_chars: &'static [char],
    /// Prefix characters that introduce an identifier-shaped keyword
    /// (e.g. `\foo` in Lilypond, `\sine` in SuperCollider). The
    /// tokeniser eats `prefix + identifier` as a single Keyword
    /// span.
    keyword_prefix: &'static [char],
}

const LILYPOND: LanguageSpec = LanguageSpec {
    line_comment: Some("%"),
    block_comment: Some(("%{", "%}")),
    string_delims: &['"'],
    keywords: &[
        "Staff",
        "Voice",
        "Score",
        "PianoStaff",
        "ChoirStaff",
        "RhythmicStaff",
        "DrumStaff",
        "GrandStaff",
        "TabStaff",
        "Lyrics",
        "ChordNames",
        "FiguredBass",
    ],
    operator_chars: &['{', '}', '[', ']', '<', '>', '=', '\''],
    // Lilypond's primary syntax: every `\foo` token is a keyword.
    keyword_prefix: &['\\'],
};

const ABC: LanguageSpec = LanguageSpec {
    line_comment: Some("%"),
    block_comment: None,
    string_delims: &['"'],
    keywords: &[
        "X", "T", "C", "O", "A", "M", "L", "Q", "P", "Z", "N", "G", "H", "R", "B", "D", "F", "S",
        "I", "K", "W", "w", "V", "bus", "pattern",
    ],
    operator_chars: &['|', ':', '[', ']', '(', ')', '<', '>', '/', '=', ','],
    keyword_prefix: &[],
};

const SUPERCOLLIDER: LanguageSpec = LanguageSpec {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    string_delims: &['"', '\''],
    keywords: &[
        "var",
        "arg",
        "if",
        "else",
        "while",
        "do",
        "for",
        "case",
        "switch",
        "true",
        "false",
        "nil",
        "inf",
        "this",
        "thisProcess",
        "thisFunction",
        "thisMethod",
        "thisThread",
        "currentEnvironment",
        "topEnvironment",
        "SynthDef",
        "Synth",
        "Group",
        "Bus",
        "Buffer",
        "Server",
        "Pdef",
        "Pbind",
        "Pseq",
        "Pwhite",
        "Pser",
        "Prand",
        "Pn",
        "Pmono",
        "Ppar",
        "Ptpar",
        "Routine",
        "Task",
        "TempoClock",
        "Env",
        "EnvGen",
        "SinOsc",
        "Saw",
        "Pulse",
        "LFNoise0",
        "LFNoise1",
        "LFNoise2",
        "WhiteNoise",
        "Out",
        "In",
        "Mix",
        "Pan2",
        "Splay",
        "DelayN",
        "DelayL",
        "DelayC",
        "FreeVerb",
        "BPF",
        "LPF",
        "HPF",
        "RLPF",
        "RHPF",
        "MIDIIn",
        "MIDIOut",
        "OSCdef",
        "OSCFunc",
        "play",
        "free",
        "fork",
        "yield",
        "default",
        "tempo",
    ],
    operator_chars: &['{', '}', '[', ']', '(', ')', '|', '=', ',', ';', '.'],
    // SC symbols like `\sine`, `\bus` are highlighted as keywords.
    keyword_prefix: &['\\'],
};

const CSOUND: LanguageSpec = LanguageSpec {
    line_comment: Some(";"),
    block_comment: Some(("/*", "*/")),
    string_delims: &['"'],
    keywords: &[
        "instr",
        "endin",
        "opcode",
        "endop",
        "if",
        "then",
        "else",
        "elseif",
        "endif",
        "while",
        "until",
        "od",
        "do",
        "goto",
        "kgoto",
        "igoto",
        "return",
        "rireturn",
        "timout",
        "reinit",
        "tigoto",
        "CsInstruments",
        "CsScore",
        "CsOptions",
        "CsoundSynthesizer",
        "ftgen",
        "ftgentmp",
        "oscil",
        "oscili",
        "poscil",
        "vco",
        "vco2",
        "buzz",
        "expon",
        "line",
        "linseg",
        "expseg",
        "linsegr",
        "expsegr",
        "linen",
        "linenr",
        "adsr",
        "madsr",
        "out",
        "outs",
        "in",
        "ins",
        "diskin",
        "soundin",
        "fout",
        "fin",
        "ftload",
        "ftsave",
        "ftlen",
        "ftlptim",
        "tablexkt",
        "table",
        "tablei",
        "tablexseg",
        "bus",
        "pattern",
    ],
    operator_chars: &['=', '+', '-', '*', '/', '(', ')', ',', '<', '>'],
    keyword_prefix: &[],
};

const TIDAL_MINI: LanguageSpec = LanguageSpec {
    // The view module emits `-- voice ... on ...` and `-- bpm ...`
    // headers as comment lines; recognising `--` keeps them dim.
    line_comment: Some("--"),
    block_comment: None,
    string_delims: &[],
    keywords: &["~", "voice", "on", "bus", "bpm"],
    operator_chars: &[
        '[', ']', '<', '>', '{', '}', '(', ')', '*', '/', ',', '|', '?', '@', '!', '.', ':',
    ],
    keyword_prefix: &[],
};

const TIDAL: LanguageSpec = LanguageSpec {
    // Haskell-style line comments.
    line_comment: Some("--"),
    block_comment: Some(("{-", "-}")),
    string_delims: &['"'],
    keywords: &[
        "do",
        "let",
        "in",
        "where",
        "case",
        "of",
        "if",
        "then",
        "else",
        "data",
        "type",
        "newtype",
        "class",
        "instance",
        "module",
        "import",
        "as",
        "qualified",
        "hiding",
        "deriving",
        "True",
        "False",
        "d1",
        "d2",
        "d3",
        "d4",
        "d5",
        "d6",
        "d7",
        "d8",
        "d9",
        "s",
        "n",
        "note",
        "sound",
        "every",
        "fast",
        "slow",
        "rev",
        "iter",
        "stack",
        "cat",
        "fastcat",
        "slowcat",
        "jux",
        "off",
        "weave",
        "struct",
        "euclid",
        "euclidRot",
        "rotL",
        "rotR",
        "ply",
        "trunc",
        "chunk",
        "linger",
        "swingBy",
        "swing",
        "hurry",
        "press",
        "pressBy",
        "shuffle",
        "scramble",
        "binary",
        "binaryN",
        "ascii",
        "discretise",
        "fix",
        "unfix",
        "contrast",
        "when",
        "whenmod",
        "within",
        "inside",
        "outside",
        "loopFirst",
        "stutter",
        "stut",
        "wedge",
        "spread",
        "spreadr",
        "spreadChoose",
        "choose",
        "wchoose",
        "irand",
        "rand",
        "perlin",
        "sine",
        "cosine",
        "tri",
        "square",
        "saw",
        "isaw",
        "speed",
        "pan",
        "gain",
        "vowel",
        "shape",
        "delay",
        "delaytime",
        "delayfb",
        "room",
        "size",
        "lpf",
        "hpf",
        "bpf",
        "cutoff",
        "resonance",
        "attack",
        "release",
        "decay",
        "sustain",
        "begin",
        "end",
        "loop",
        "crush",
        "coarse",
        "hresonance",
        "bandq",
        "djf",
        "phaserrate",
        "phaserdepth",
        "setcps",
        "bus",
    ],
    operator_chars: &[
        '$', '#', '<', '>', '|', '.', '+', '-', '*', '/', '=', ',', '@',
    ],
    keyword_prefix: &[],
};

fn spec_for(lang: Language) -> Option<&'static LanguageSpec> {
    match lang {
        Language::Neume => Some(&NEUME),
        Language::Lilypond => Some(&LILYPOND),
        Language::Abc => Some(&ABC),
        Language::SuperCollider => Some(&SUPERCOLLIDER),
        Language::Csound => Some(&CSOUND),
        Language::TidalMini => Some(&TIDAL_MINI),
        Language::Tidal => Some(&TIDAL),
        Language::MusicXml | Language::Smf | Language::Scl => None,
    }
}

const NEUME: LanguageSpec = LanguageSpec {
    line_comment: Some("#"),
    block_comment: None,
    string_delims: &['"', '\''],
    keywords: &[
        "voice",
        "section",
        "composition",
        "album",
        "let",
        "in",
        "on",
        "do",
        "end",
        "if",
        "then",
        "else",
        "match",
        "with",
        "bus",
        "send",
        "group",
        "true",
        "false",
    ],
    operator_chars: &[
        '|', '>', '<', '=', ',', '(', ')', '[', ']', '{', '}', '@', ':', '.',
    ],
    keyword_prefix: &['@'],
};

/// Highlighted source for a foreign language. Mirrors
/// [`crate::highlight::highlight_source`].
#[must_use]
pub fn highlight_foreign(lang: Language, lines: &[String], theme: &Theme) -> Vec<Line<'static>> {
    let Some(spec) = spec_for(lang) else {
        return lines
            .iter()
            .map(|line| Line::from(Span::styled(line.clone(), theme.style(Role::Foreground))))
            .collect();
    };
    let mut in_block = false;
    lines
        .iter()
        .map(|line| highlight_line(line, spec, theme, &mut in_block))
        .collect()
}

/// Cached identifier + number regexes, shared across every language
/// (they are language-agnostic by construction).
fn number_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^-?[0-9]+(\.[0-9]+([eE][+\-]?[0-9]+)?|/[0-9]+)?").unwrap())
}

fn ident_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*").unwrap())
}

fn whitespace_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[ \t]+").unwrap())
}

fn highlight_line(
    line: &str,
    spec: &LanguageSpec,
    theme: &Theme,
    in_block: &mut bool,
) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut rest = line;

    while !rest.is_empty() {
        // Inside a multi-line block comment: look for its terminator.
        if *in_block {
            let Some((_, close)) = spec.block_comment else {
                *in_block = false;
                continue;
            };
            if let Some(idx) = rest.find(close) {
                let end = idx + close.len();
                spans.push(Span::styled(
                    rest[..end].to_owned(),
                    Token::Comment.style(theme),
                ));
                rest = &rest[end..];
                *in_block = false;
                continue;
            }
            spans.push(Span::styled(rest.to_owned(), Token::Comment.style(theme)));
            return Line::from(spans);
        }

        if let Some((open, close)) = spec.block_comment {
            if let Some(stripped) = rest.strip_prefix(open) {
                if let Some(idx) = stripped.find(close) {
                    let total = open.len() + idx + close.len();
                    spans.push(Span::styled(
                        rest[..total].to_owned(),
                        Token::Comment.style(theme),
                    ));
                    rest = &rest[total..];
                } else {
                    spans.push(Span::styled(rest.to_owned(), Token::Comment.style(theme)));
                    *in_block = true;
                    return Line::from(spans);
                }
                continue;
            }
        }

        if let Some(lc) = spec.line_comment {
            if rest.starts_with(lc) {
                spans.push(Span::styled(rest.to_owned(), Token::Comment.style(theme)));
                return Line::from(spans);
            }
        }

        // String literals.
        let mut consumed_string = false;
        for &delim in spec.string_delims {
            if rest.starts_with(delim) {
                let mut end = delim.len_utf8();
                let bytes = rest.as_bytes();
                while end < bytes.len() {
                    if bytes[end] == delim as u8 {
                        end += 1;
                        break;
                    }
                    if bytes[end] == b'\\' && end + 1 < bytes.len() {
                        end += 2;
                    } else {
                        end += 1;
                    }
                }
                spans.push(Span::styled(
                    rest[..end].to_owned(),
                    Token::String.style(theme),
                ));
                rest = &rest[end..];
                consumed_string = true;
                break;
            }
        }
        if consumed_string {
            continue;
        }

        // Keyword-prefixed identifiers: `\foo` in Lilypond / SC, etc.
        // Consume `prefix + identifier` as one Keyword span.
        let mut consumed_prefix = false;
        if let Some(first) = rest.chars().next() {
            if spec.keyword_prefix.contains(&first) {
                let after = &rest[first.len_utf8()..];
                if let Some(m) = ident_re().find(after) {
                    let total = first.len_utf8() + m.end();
                    spans.push(Span::styled(
                        rest[..total].to_owned(),
                        Token::Keyword.style(theme),
                    ));
                    rest = &rest[total..];
                    consumed_prefix = true;
                }
            }
        }
        if consumed_prefix {
            continue;
        }

        if let Some(m) = number_re().find(rest) {
            spans.push(Span::styled(
                m.as_str().to_owned(),
                Token::Number.style(theme),
            ));
            rest = &rest[m.end()..];
            continue;
        }

        if let Some(m) = ident_re().find(rest) {
            let text = m.as_str();
            let tok = if spec.keywords.iter().any(|kw| *kw == text) {
                Token::Keyword
            } else {
                Token::Identifier
            };
            spans.push(Span::styled(text.to_owned(), tok.style(theme)));
            rest = &rest[m.end()..];
            continue;
        }

        let first = rest.chars().next().unwrap();
        if spec.operator_chars.contains(&first) {
            let advance = first.len_utf8();
            spans.push(Span::styled(
                rest[..advance].to_owned(),
                Token::Operator.style(theme),
            ));
            rest = &rest[advance..];
            continue;
        }

        // Tidal-mini's `~` rest atom is in `keywords` but not caught
        // by the identifier regex; match it explicitly.
        if spec.keywords.iter().any(|kw| rest.starts_with(*kw)) {
            let kw = *spec
                .keywords
                .iter()
                .find(|kw| rest.starts_with(**kw))
                .unwrap();
            spans.push(Span::styled(kw.to_owned(), Token::Keyword.style(theme)));
            rest = &rest[kw.len()..];
            continue;
        }

        if let Some(m) = whitespace_re().find(rest) {
            spans.push(Span::raw(m.as_str().to_owned()));
            rest = &rest[m.end()..];
            continue;
        }

        // Last resort: consume one char so we never loop.
        let advance = first.len_utf8();
        spans.push(Span::raw(rest[..advance].to_owned()));
        rest = &rest[advance..];
    }

    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(|l| {
                let mut s: String = l.spans.iter().map(|sp| sp.content.as_ref()).collect();
                s.push('\n');
                s
            })
            .collect()
    }

    #[test]
    fn lilypond_round_trips_input() {
        let src = vec![
            "\\version \"2.24.0\"".to_owned(),
            "\\score { \\new Staff { c'4 d' e' f' } }".to_owned(),
        ];
        let out = highlight_foreign(Language::Lilypond, &src, &Theme::default());
        let text = flat(&out);
        assert!(text.contains("\\version \"2.24.0\""));
        assert!(text.contains("Staff"));
    }

    #[test]
    fn supercollider_recognizes_keywords_and_comments() {
        let src = vec![
            "// boot the server".to_owned(),
            "SynthDef(\\sine, { |freq=440| Out.ar(0, SinOsc.ar(freq)) }).add;".to_owned(),
        ];
        let out = highlight_foreign(Language::SuperCollider, &src, &Theme::default());
        let text = flat(&out);
        assert!(text.contains("// boot the server"));
        assert!(text.contains("SynthDef"));
    }

    #[test]
    fn tidal_mini_renders_with_operator_tokens() {
        let src = vec!["bd [sn cp]*2 ~ <hh ho>".to_owned()];
        let out = highlight_foreign(Language::TidalMini, &src, &Theme::default());
        // No keywords beyond `~`; the test just pins that the
        // tokeniser does not panic and produces non-empty output.
        assert_eq!(out.len(), 1);
        assert!(!out[0].spans.is_empty());
    }

    #[test]
    fn csound_block_comment_spans_lines() {
        let src = vec![
            "/* multi".to_owned(),
            "   line */".to_owned(),
            "instr 1".to_owned(),
        ];
        let out = highlight_foreign(Language::Csound, &src, &Theme::default());
        assert_eq!(out.len(), 3);
        assert!(out[2].spans.iter().any(|s| s.content == "instr"));
    }

    #[test]
    fn abc_line_comment_consumes_rest_of_line() {
        let src = vec!["X:1 % this is a comment".to_owned()];
        let out = highlight_foreign(Language::Abc, &src, &Theme::default());
        assert!(
            out[0]
                .spans
                .iter()
                .any(|s| s.content.contains("% this is a comment"))
        );
    }

    #[test]
    fn tidal_haskell_block_comment_recognised() {
        let src = vec!["{- header -}".to_owned(), "d1 $ s \"bd cp\"".to_owned()];
        let out = highlight_foreign(Language::Tidal, &src, &Theme::default());
        assert!(
            out[0]
                .spans
                .iter()
                .any(|s| s.content.contains("{- header -}"))
        );
        assert!(out[1].spans.iter().any(|s| s.content == "d1"));
    }

    #[test]
    fn imported_formats_render_as_plain_text() {
        let src = vec!["<score-partwise />".to_owned()];
        for lang in [Language::MusicXml, Language::Smf, Language::Scl] {
            assert!(spec_for(lang).is_none());
            let out = highlight_foreign(lang, &src, &Theme::default());
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].spans.len(), 1);
            assert_eq!(out[0].spans[0].content, src[0]);
        }
    }
}
