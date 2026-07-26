//! Syntax highlighter for `.neu` source, driven by the tree-sitter
//! grammar and its `queries/highlights.scm` capture set.
//!
//! Every styled run comes from a real tree-sitter capture against the
//! grammar in [`neume_grammar`]. There is no hand-rolled keyword
//! list: when the grammar gains a new construct, adding it to
//! `highlights.scm` makes the TUI highlighter pick it up
//! automatically. The highlighter therefore cannot drift away from
//! the grammar.
//!
//! ## Pipeline
//!
//! 1. Concatenate the buffer's lines with `\n` separators.
//! 2. Parse the source with [`neume_grammar::LANGUAGE`].
//! 3. Run the canonical [`neume_grammar::HIGHLIGHTS_QUERY`] against
//!    the parse tree. Every match carries a byte range and a capture
//!    name (`@comment`, `@keyword`, `@function`, ...).
//! 4. Materialise the byte ranges into a flat `byte -> Style` table.
//! 5. Partition each source line into maximal runs of identical
//!    style and emit one `Span<'static>` per run.

use std::sync::OnceLock;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use tree_sitter::{ParseOptions, Parser, Query, QueryCursor, StreamingIterator};

use crate::theme::{Role, Theme};

/// Top-level highlighter: given a slice of source lines, produce a
/// `Vec<Line<'static>>` ready to feed into a `Paragraph`.
#[must_use]
pub fn highlight_source(lines: &[String], theme: &Theme) -> Vec<Line<'static>> {
    if lines.is_empty() {
        return Vec::new();
    }
    // Re-build the source string with explicit `\n` joins so byte
    // offsets line up with what tree-sitter sees.
    let source = lines.join("\n");
    let bytes = source.as_bytes();

    let Some(tree) = parse_neume(bytes) else {
        return lines
            .iter()
            .map(|l| Line::from(Span::styled(l.clone(), theme.style(Role::Foreground))))
            .collect();
    };

    let query = neume_query();
    let capture_names = query.capture_names();

    // Two passes:
    //   (a) flat byte->Style table seeded with the default fg, then
    //       overwritten by every capture span (later wins to handle
    //       nested captures: tree-sitter sorts matches root-first so
    //       inner ranges layer on top of outer ones).
    //   (b) per-line walk emitting Spans for maximal style runs.
    let mut byte_style: Vec<Style> = vec![theme.style(Role::Foreground); bytes.len()];
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(query, tree.root_node(), bytes);
    while let Some(m) = matches.next() {
        for cap in m.captures {
            let name = capture_names.get(cap.index as usize).copied().unwrap_or("");
            let style = capture_to_style(name, theme);
            let node = cap.node;
            let start = node.start_byte();
            let end = node.end_byte().min(byte_style.len());
            for slot in &mut byte_style[start..end] {
                *slot = style;
            }
        }
    }

    let mut out = Vec::with_capacity(lines.len());
    let mut byte_idx = 0usize;
    for line in lines {
        let bs = line.as_bytes();
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut i = 0usize;
        while i < bs.len() {
            let style_i = byte_style
                .get(byte_idx + i)
                .copied()
                .unwrap_or_else(|| theme.style(Role::Foreground));
            let mut j = next_char_boundary(line, i);
            while j < bs.len() {
                let style_j = byte_style
                    .get(byte_idx + j)
                    .copied()
                    .unwrap_or_else(|| theme.style(Role::Foreground));
                if style_j != style_i {
                    break;
                }
                j = next_char_boundary(line, j);
            }
            let chunk = line[i..j].to_owned();
            spans.push(Span::styled(chunk, style_i));
            i = j;
        }
        out.push(Line::from(spans));
        // `+ 1` for the `\n` separator. The final line has no
        // separator; the saturating arithmetic below tolerates that.
        byte_idx = byte_idx.saturating_add(bs.len() + 1);
    }
    out
}

fn next_char_boundary(s: &str, i: usize) -> usize {
    let mut j = i + 1;
    while !s.is_char_boundary(j) && j < s.len() {
        j += 1;
    }
    j.min(s.len())
}

fn parse_neume(bytes: &[u8]) -> Option<tree_sitter::Tree> {
    // A fresh parser per call: when the watchdog cancels a parse the
    // C scanner can leave shared state in a non-reusable shape that
    // causes the next parse to SIGSEGV / SIGABRT. The cost of
    // constructing a parser is on the order of microseconds, well
    // below the render budget.
    let mut parser = Parser::new();
    if parser
        .set_language(&neume_grammar::LANGUAGE.into())
        .is_err()
    {
        return None;
    }
    // Cap tree-sitter exploration with a wall-clock deadline. Error
    // recovery on certain inputs can otherwise fan out across
    // hundreds of alternatives per byte and leak gigabytes before
    // terminating. Well-formed source highlights in microseconds.
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let mut watchdog = move |_state: &tree_sitter::ParseState| -> std::ops::ControlFlow<()> {
        if std::time::Instant::now() >= deadline {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    };
    let opts = ParseOptions::new().progress_callback(&mut watchdog);
    parser.parse_with_options(&mut |off, _pos| &bytes[off..], None, Some(opts))
}

fn neume_query() -> &'static Query {
    static Q: OnceLock<Query> = OnceLock::new();
    Q.get_or_init(|| {
        Query::new(
            &neume_grammar::LANGUAGE.into(),
            neume_grammar::HIGHLIGHTS_QUERY,
        )
        .expect("neume highlights query is well-formed")
    })
}

/// Map a tree-sitter capture name (the `@foo.bar` token in
/// `highlights.scm`) onto a concrete [`Style`].
///
/// The mapping follows the standard tree-sitter capture vocabulary
/// (the same names every editor with tree-sitter integration reads)
/// so adding a new capture in the grammar's `highlights.scm` is
/// enough to give it a sensible default colour here.
fn capture_to_style(name: &str, theme: &Theme) -> Style {
    // Walk dotted capture names from most-specific to least-specific
    // (`string.special` then `string`) so a generic match always wins
    // when a specialised match isn't recognised.
    let mut buf = name;
    loop {
        if let Some(style) = capture_to_style_exact(buf, theme) {
            return style;
        }
        match buf.rfind('.') {
            Some(i) => buf = &buf[..i],
            None => return theme.style(Role::Foreground),
        }
    }
}

fn capture_to_style_exact(name: &str, theme: &Theme) -> Option<Style> {
    // Modifier-rich variants so token categories visually pop even
    // on low-contrast displays: keywords bold, types bold-italic,
    // strings italic, comments italic dim. Each modifier change is
    // additionally visible to monochrome terminals that ignore RGB.
    let style = match name {
        "comment" => theme
            .style(Role::ForegroundDim)
            .add_modifier(Modifier::ITALIC),
        "keyword" => theme.style(Role::Motif).add_modifier(Modifier::BOLD),
        "string" => theme.style(Role::Section).add_modifier(Modifier::ITALIC),
        "number" => theme.style(Role::Clock).add_modifier(Modifier::BOLD),
        "operator" | "punctuation" => theme.style(Role::ForegroundDim),
        "attribute" => theme.style(Role::Clock).add_modifier(Modifier::BOLD),
        "function" => theme.style(Role::Voice).add_modifier(Modifier::BOLD),
        "type" => theme
            .style(Role::Device)
            .add_modifier(Modifier::BOLD | Modifier::ITALIC),
        "property" => theme.style(Role::Transform),
        "variable" => theme.style(Role::Foreground),
        "constant" => theme.style(Role::Kernel).add_modifier(Modifier::BOLD),
        _ => return None,
    };
    Some(style)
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
    fn highlighter_preserves_source_text() {
        let src = "@bpm 92\nvoice kick on drums = \"bd ~ bd ~\"\n";
        let lines: Vec<String> = src.lines().map(str::to_owned).collect();
        let highlighted = highlight_source(&lines, &theme());
        assert_eq!(line_text(&highlighted[0]), "@bpm 92");
        assert_eq!(
            line_text(&highlighted[1]),
            "voice kick on drums = \"bd ~ bd ~\""
        );
    }

    #[test]
    fn highlighter_produces_multiple_distinct_styles() {
        let src = "# a comment\n\
@bpm 110\n\
bus drums : synth 'kick'\n\
voice kick on drums = \"bd ~ bd ~\"\n\
section 'A' bars 0..4 voices [kick]\n";
        let lines: Vec<String> = src.lines().map(str::to_owned).collect();
        let highlighted = highlight_source(&lines, &theme());
        let mut styles: std::collections::BTreeSet<String> = Default::default();
        for line in &highlighted {
            for span in &line.spans {
                styles.insert(format!("{:?}", span.style));
            }
        }
        assert!(
            styles.len() >= 4,
            "expected the grammar to produce >=4 distinct styles; got {styles:?}",
        );
    }

    #[test]
    fn highlighter_tolerates_partial_source() {
        // tree-sitter is error-recovering: a half-typed voice
        // declaration must still produce a non-empty highlight
        // without panicking.
        let lines = vec!["voice kick on".to_owned()];
        let highlighted = highlight_source(&lines, &theme());
        assert_eq!(highlighted.len(), 1);
        assert_eq!(line_text(&highlighted[0]), "voice kick on");
    }

    #[test]
    fn highlighter_handles_empty_buffer() {
        let highlighted = highlight_source(&[], &theme());
        assert!(highlighted.is_empty());
    }

    #[test]
    fn highlighter_preserves_multibyte_characters() {
        let lines = vec!["# comment with snowman \u{2603}".to_owned()];
        let highlighted = highlight_source(&lines, &theme());
        assert_eq!(line_text(&highlighted[0]), lines[0]);
    }
}
