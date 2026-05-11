//! Syntax highlighter for `.neu` source. Produces `Line<'static>`
//! values that mirror the `editors/vscode/syntaxes/neume.tmLanguage.json`
//! TextMate grammar, so VSCode and the TUI render the same tokens
//! the same colour.
//!
//! The implementation uses regex-based tokenisation rather than the
//! tree-sitter parser. The regex approach is appropriate here because
//! the highlighter does not need to enforce grammatical structure;
//! it just needs to colour tokens. Using the regexes lets us match
//! the VSCode extension scope-for-scope without forking the
//! tree-sitter highlights.scm output.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use regex::Regex;

use crate::theme::{Role, Theme};

/// Top-level highlighter: given a slice of source lines, produce a
/// `Vec<Line<'static>>` ready to feed into a `Paragraph`.
#[must_use]
pub fn highlight_source(lines: &[String], theme: &Theme) -> Vec<Line<'static>> {
    let tokenizer = Tokenizer::new();
    let mut in_block_comment = false;
    lines
        .iter()
        .map(|src| tokenizer.tokenize_line(src.as_str(), theme, &mut in_block_comment))
        .collect()
}

/// Token category. Each maps to a `Role` from the TUI theme, which
/// the theme then resolves to a `Style`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Token {
    Comment,
    Directive,
    DeclarationKeyword,
    ControlKeyword,
    DeviceKeyword,
    BusName,
    VoiceName,
    SectionName,
    LensName,
    KernelName,
    ModuleName,
    LetName,
    CompositionOperator,
    ArithmeticOperator,
    ComparisonOperator,
    StructuralOperator,
    PitchAtom,
    Symbol,
    String,
    MiniString,
    Number,
    Identifier,
}

impl Token {
    fn style(self, theme: &Theme) -> Style {
        match self {
            Token::Comment => theme
                .style(Role::ForegroundDim)
                .add_modifier(Modifier::ITALIC),
            Token::Directive => theme.style(Role::Clock).add_modifier(Modifier::BOLD),
            Token::DeclarationKeyword | Token::ControlKeyword => {
                theme.style(Role::Motif).add_modifier(Modifier::BOLD)
            }
            Token::DeviceKeyword | Token::BusName | Token::ModuleName => {
                theme.style(Role::Device)
            }
            Token::VoiceName | Token::LetName => theme.style(Role::Voice),
            Token::SectionName | Token::String | Token::MiniString => {
                theme.style(Role::Section)
            }
            Token::LensName | Token::CompositionOperator => theme.style(Role::Lens),
            Token::KernelName | Token::PitchAtom => theme.style(Role::Kernel),
            Token::Symbol | Token::Number => theme.style(Role::Clock),
            Token::ArithmeticOperator | Token::ComparisonOperator | Token::Identifier => {
                theme.style(Role::Foreground)
            }
            Token::StructuralOperator => theme.style(Role::ForegroundDim),
        }
    }
}

struct Tokenizer {
    block_open: Regex,
    block_close: Regex,
    line_comment: Regex,
    directive: Regex,
    bus_decl: Regex,
    voice_decl: Regex,
    section_decl: Regex,
    loop_decl: Regex,
    let_decl: Regex,
    lens_decl: Regex,
    improv_decl: Regex,
    module_decl: Regex,
    on_cue_decl: Regex,
    cue_decl: Regex,
    import_decl: Regex,
    declaration_keyword: Regex,
    control_keyword: Regex,
    device_keyword: Regex,
    composition_operator: Regex,
    comparison_operator: Regex,
    arithmetic_operator: Regex,
    structural_operator: Regex,
    pitch_atom: Regex,
    symbol: Regex,
    mini_string: Regex,
    string: Regex,
    number: Regex,
    identifier: Regex,
    whitespace: Regex,
}

impl Tokenizer {
    fn new() -> Self {
        // Patterns mirror editors/vscode/syntaxes/neume.tmLanguage.json
        // for token-by-token consistency.
        Self {
            block_open: Regex::new(r"^/\*").unwrap(),
            block_close: Regex::new(r"^[^*]*(\*+[^/*][^*]*)*\*+/").unwrap(),
            line_comment: Regex::new(r"^#[^\n]*").unwrap(),
            directive: Regex::new(
                r"^@(bpm|ppq|bars|key|scale|meter|swing|root|title|composer|album|on_load|on_save|on_export|on_compile)\b",
            )
            .unwrap(),
            bus_decl: Regex::new(r"^(bus)(\s+)([A-Za-z_][A-Za-z0-9_]*)").unwrap(),
            voice_decl: Regex::new(
                r"^(voice)(\s+)([A-Za-z_][A-Za-z0-9_]*)(\s+)(on)(\s+)([A-Za-z_][A-Za-z0-9_]*)",
            )
            .unwrap(),
            section_decl: Regex::new(r"^(section)(\s+)('[^']*')").unwrap(),
            loop_decl: Regex::new(r"^(loop)(\s+)('[^']*')").unwrap(),
            let_decl: Regex::new(r"^(let)(\s+)([A-Za-z_][A-Za-z0-9_]*)").unwrap(),
            lens_decl: Regex::new(r"^(lens)(\s+)([A-Za-z_][A-Za-z0-9_]*)").unwrap(),
            improv_decl: Regex::new(
                r"^(improv)(\s+)(kernel)(\s+)([A-Za-z_][A-Za-z0-9_]*)",
            )
            .unwrap(),
            module_decl: Regex::new(r"^(module)(\s+)([A-Za-z_][A-Za-z0-9_]*)").unwrap(),
            on_cue_decl: Regex::new(r"^(on)(\s+)(cue)(\s+)('[^']*')").unwrap(),
            cue_decl: Regex::new(r"^(cue)(\s+)('[^']*')").unwrap(),
            import_decl: Regex::new(
                r"^(import)(\s+)('[^']*')(?:(\s+)(as)(\s+)([A-Za-z_][A-Za-z0-9_]*))?",
            )
            .unwrap(),
            declaration_keyword: Regex::new(
                r"^(theory|macro|mod|send|scene|device|surface|mapping|constraint|zoom|hook|album|record|export)\b",
            )
            .unwrap(),
            control_keyword: Regex::new(
                r"^(if|then|else|match|with|do|end|yield|perform|branch|commit|quote|arc|automate|cycle|forever|weighted_choice|where|as|at|free|all|mute|unmute|in|bars|cycles|gongans|voices|strategy|seed|intensity|on)\b",
            )
            .unwrap(),
            device_keyword: Regex::new(
                r"^(lfo|env|follow|cc|trigger|osc|cv|midi|synth|preset|press|release|hold)\b",
            )
            .unwrap(),
            composition_operator: Regex::new(r"^(\|>|>>|\|\|)").unwrap(),
            comparison_operator: Regex::new(r"^(==|!=|<=|>=|<|>)").unwrap(),
            arithmetic_operator: Regex::new(r"^[+\-*/]").unwrap(),
            structural_operator: Regex::new(r"^(\.\.|->|↦|:=|=|:|\.|@|,|\[|\]|\(|\)|\{|\})")
                .unwrap(),
            pitch_atom: Regex::new(r"^[A-Ga-g][#bs]?-?[0-9]+\b").unwrap(),
            symbol: Regex::new(r"^:[A-Za-z_][A-Za-z0-9_]*").unwrap(),
            mini_string: Regex::new(r#"^"[^"]*""#).unwrap(),
            string: Regex::new(r"^'[^']*'").unwrap(),
            number: Regex::new(r"^[0-9]+(\.[0-9]+([eE][+\-]?[0-9]+)?|/[0-9]+)?").unwrap(),
            identifier: Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*").unwrap(),
            whitespace: Regex::new(r"^[ \t]+").unwrap(),
        }
    }

    fn tokenize_line(
        &self,
        line: &str,
        theme: &Theme,
        in_block_comment: &mut bool,
    ) -> Line<'static> {
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut rest = line;

        while !rest.is_empty() {
            // Multi-line block comment continuation.
            if *in_block_comment {
                if let Some(m) = self.block_close.find(rest) {
                    let head = &rest[..m.end()];
                    spans.push(Span::styled(
                        head.to_owned(),
                        Token::Comment.style(theme),
                    ));
                    rest = &rest[m.end()..];
                    *in_block_comment = false;
                } else {
                    spans.push(Span::styled(rest.to_owned(), Token::Comment.style(theme)));
                    rest = "";
                }
                continue;
            }
            if self.block_open.is_match(rest) {
                *in_block_comment = true;
                // Consume the block-open and let the loop handle the
                // rest as if we are inside the comment.
                spans.push(Span::styled("/*".to_owned(), Token::Comment.style(theme)));
                rest = &rest[2..];
                continue;
            }

            // Compound forms first (multi-token patterns).
            if let Some((len, captured)) = self.match_voice_decl(rest, theme) {
                spans.extend(captured);
                rest = &rest[len..];
                continue;
            }
            if let Some((len, captured)) = self.match_improv_decl(rest, theme) {
                spans.extend(captured);
                rest = &rest[len..];
                continue;
            }
            if let Some((len, captured)) = self.match_on_cue_decl(rest, theme) {
                spans.extend(captured);
                rest = &rest[len..];
                continue;
            }
            if let Some((len, captured)) = self.match_import_decl(rest, theme) {
                spans.extend(captured);
                rest = &rest[len..];
                continue;
            }
            let simple_decls: [(&Regex, Token); 7] = [
                (&self.bus_decl, Token::BusName),
                (&self.section_decl, Token::SectionName),
                (&self.loop_decl, Token::SectionName),
                (&self.let_decl, Token::LetName),
                (&self.lens_decl, Token::LensName),
                (&self.module_decl, Token::ModuleName),
                (&self.cue_decl, Token::SectionName),
            ];
            let mut matched_decl = false;
            for (regex, name_tok) in &simple_decls {
                if let Some(caps) = regex.captures(rest) {
                    let kw_match = caps.get(1).unwrap();
                    let ws = caps.get(2).unwrap();
                    let name = caps.get(3).unwrap();
                    spans.push(Span::styled(
                        kw_match.as_str().to_owned(),
                        Token::DeclarationKeyword.style(theme),
                    ));
                    spans.push(Span::raw(ws.as_str().to_owned()));
                    spans.push(Span::styled(name.as_str().to_owned(), name_tok.style(theme)));
                    rest = &rest[name.end()..];
                    matched_decl = true;
                    break;
                }
            }
            if matched_decl {
                continue;
            }

            if let Some(m) = self.line_comment.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::Comment.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.directive.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::Directive.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.declaration_keyword.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::DeclarationKeyword.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.control_keyword.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::ControlKeyword.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.device_keyword.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::DeviceKeyword.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.composition_operator.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::CompositionOperator.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.comparison_operator.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::ComparisonOperator.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.arithmetic_operator.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::ArithmeticOperator.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.structural_operator.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::StructuralOperator.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.pitch_atom.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::PitchAtom.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.symbol.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::Symbol.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.mini_string.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::MiniString.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.string.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::String.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.number.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::Number.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.identifier.find(rest) {
                spans.push(Span::styled(
                    m.as_str().to_owned(),
                    Token::Identifier.style(theme),
                ));
                rest = &rest[m.end()..];
                continue;
            }
            if let Some(m) = self.whitespace.find(rest) {
                spans.push(Span::raw(m.as_str().to_owned()));
                rest = &rest[m.end()..];
                continue;
            }
            // Fallback: consume one byte so we never loop forever.
            let mut bytes = rest.bytes();
            let _ = bytes.next();
            let advance = rest
                .char_indices()
                .nth(1)
                .map_or(rest.len(), |(i, _)| i);
            spans.push(Span::raw(rest[..advance].to_owned()));
            rest = &rest[advance..];
        }

        Line::from(spans)
    }

    fn match_voice_decl(&self, rest: &str, theme: &Theme) -> Option<(usize, Vec<Span<'static>>)> {
        let caps = self.voice_decl.captures(rest)?;
        let total = caps.get(0).unwrap().end();
        let spans = vec![
            Span::styled(caps[1].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[2].to_owned()),
            Span::styled(caps[3].to_owned(), Token::VoiceName.style(theme)),
            Span::raw(caps[4].to_owned()),
            Span::styled(caps[5].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[6].to_owned()),
            Span::styled(caps[7].to_owned(), Token::BusName.style(theme)),
        ];
        Some((total, spans))
    }

    fn match_improv_decl(&self, rest: &str, theme: &Theme) -> Option<(usize, Vec<Span<'static>>)> {
        let caps = self.improv_decl.captures(rest)?;
        let total = caps.get(0).unwrap().end();
        let spans = vec![
            Span::styled(caps[1].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[2].to_owned()),
            Span::styled(caps[3].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[4].to_owned()),
            Span::styled(caps[5].to_owned(), Token::KernelName.style(theme)),
        ];
        Some((total, spans))
    }

    fn match_on_cue_decl(&self, rest: &str, theme: &Theme) -> Option<(usize, Vec<Span<'static>>)> {
        let caps = self.on_cue_decl.captures(rest)?;
        let total = caps.get(0).unwrap().end();
        let spans = vec![
            Span::styled(caps[1].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[2].to_owned()),
            Span::styled(caps[3].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[4].to_owned()),
            Span::styled(caps[5].to_owned(), Token::SectionName.style(theme)),
        ];
        Some((total, spans))
    }

    fn match_import_decl(&self, rest: &str, theme: &Theme) -> Option<(usize, Vec<Span<'static>>)> {
        let caps = self.import_decl.captures(rest)?;
        let total = caps.get(0).unwrap().end();
        let mut spans = vec![
            Span::styled(caps[1].to_owned(), Token::DeclarationKeyword.style(theme)),
            Span::raw(caps[2].to_owned()),
            Span::styled(caps[3].to_owned(), Token::String.style(theme)),
        ];
        if let Some(ws) = caps.get(4) {
            spans.push(Span::raw(ws.as_str().to_owned()));
        }
        if let Some(kw) = caps.get(5) {
            spans.push(Span::styled(
                kw.as_str().to_owned(),
                Token::DeclarationKeyword.style(theme),
            ));
        }
        if let Some(ws) = caps.get(6) {
            spans.push(Span::raw(ws.as_str().to_owned()));
        }
        if let Some(name) = caps.get(7) {
            spans.push(Span::styled(
                name.as_str().to_owned(),
                Token::ModuleName.style(theme),
            ));
        }
        Some((total, spans))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme() -> Theme {
        Theme::default()
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn round_trips_directive_and_keywords() {
        let src = "@bpm 92\nvoice kick on drums = \"bd ~ bd ~\"\n";
        let lines: Vec<String> = src.lines().map(str::to_owned).collect();
        let highlighted = highlight_source(&lines, &theme());
        assert_eq!(line_text(&highlighted[0]), "@bpm 92");
        assert_eq!(line_text(&highlighted[1]), "voice kick on drums = \"bd ~ bd ~\"");
    }

    #[test]
    fn block_comment_spans_multiple_lines() {
        let lines: Vec<String> = vec![
            "/* opening".to_owned(),
            "still inside".to_owned(),
            "closing */ after".to_owned(),
        ];
        let highlighted = highlight_source(&lines, &theme());
        assert!(line_text(&highlighted[0]).starts_with("/* opening"));
        assert_eq!(line_text(&highlighted[1]), "still inside");
        assert!(line_text(&highlighted[2]).ends_with(" after"));
    }
}
