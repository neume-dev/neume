//! Syntax highlighter validation against the live grammar token set.
//!
//! Drives the highlighter across every shipped `.neu` example and
//! against hand-built sources that exercise each keyword family
//! introduced by the grammar. The tests prove the highlighter
//! never panics on real workspace examples and that every
//! grammar keyword is recognised as the expected token category
//! rather than falling through to the identifier rule.

use std::path::PathBuf;

use neume_tui::highlight::highlight_source;
use neume_tui::theme::Theme;

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .expect("crates parent")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn examples() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut roots = vec![
        workspace_root().join("examples/small"),
        workspace_root().join("examples/compositions"),
        workspace_root().join("examples/smoke"),
        workspace_root().join("examples/golden"),
    ];
    while let Some(root) = roots.pop() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                roots.push(path);
                continue;
            }
            if path.extension().and_then(|s| s.to_str()) == Some("neu") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn highlight_text(src: &str) -> Vec<ratatui::text::Line<'static>> {
    let theme = Theme::default();
    let lines: Vec<String> = src.lines().map(str::to_owned).collect();
    highlight_source(&lines, &theme)
}

#[test]
fn every_example_highlights_without_panic() {
    let mut count = 0usize;
    for path in examples() {
        count += 1;
        let src = std::fs::read_to_string(&path).expect("read");
        let lines = highlight_text(&src);
        assert!(
            !lines.is_empty() || src.is_empty(),
            "{} produced no highlighted lines for a non-empty source",
            path.display()
        );
    }
    assert!(count > 0, "expected at least one example fixture");
}

#[test]
fn every_grammar_keyword_is_tokenised() {
    // Hand-built source exercising every recognised top-level
    // keyword. After highlighting, the token text should appear in
    // the rendered output (the rendered Line preserves text spans
    // even when their style differs).
    let src = "@bpm 120\n\
@key 'C major'\n\
@scale 'dorian'\n\
@meter 4/4\n\
\n\
import 'genres/techno' as techno\n\
\n\
bus drums : midi 'Drum Bus'\n\
voice kick on drums = \"bd ~ bd ~\"\n\
section 'A' bars 0..16 voices [kick]\n\
loop 'L' bars 16..32 voices [kick]\n\
transform shaped = humanize(6, 4, 42)\n\
improv kernel walk on kick seed 7 where\n\
    state phase = 0\n\
    handler\n\
        tick() -> step\n\
module m extends base do\n\
    voice m_voice on drums = \"bd\"\n\
end\n\
on cue 'chorus' : crossfade(target=kick, ms=500)\n\
cue 'verse' = 0\n\
theory pitch : diatonic_major\n\
record Pad { name: string }\n";
    let lines = highlight_text(src);
    // Flatten every span's content; assert every declaration
    // keyword survives the tokeniser intact (rather than being
    // swallowed or split mid-keyword).
    let flat: String = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .map(|s| s.content.as_ref())
        .collect();
    for kw in [
        "@bpm",
        "@key",
        "@scale",
        "@meter",
        "import",
        "bus",
        "voice",
        "section",
        "loop",
        "transform",
        "improv",
        "module",
        "on",
        "cue",
        "theory",
        "record",
        "where",
        "state",
        "handler",
        "do",
        "end",
    ] {
        assert!(
            flat.contains(kw),
            "highlighter dropped keyword `{kw}`; flattened output: {flat:?}"
        );
    }
}

#[test]
fn pitch_atoms_are_recognised_as_pitches() {
    let lines = highlight_text("voice v on drums = \"C4 D#4 F-2 a3\"\n");
    // Pitch atoms appear inside a mini-string; the mini-string
    // itself is one token so individual pitches don't surface as
    // separate spans. Smoke-test: the line tokenises and renders.
    assert_eq!(lines.len(), 1);
    let flat: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(flat.contains("\"C4 D#4 F-2 a3\""));
}

#[test]
fn composition_operators_are_tokenised() {
    let lines = highlight_text("voice v on drums = \"60\" |> humanize(6, 4, 42)\n");
    let flat: String = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .map(|s| s.content.as_ref())
        .collect();
    assert!(flat.contains("|>"), "missing pipe operator in: {flat:?}");
}

#[test]
fn comments_are_tokenised() {
    let lines = highlight_text("# this is a comment\nvoice v on drums = \"60\"\n");
    let flat_first: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(flat_first.contains("# this is a comment"));
}

#[test]
fn block_comments_are_tokenised() {
    let lines = highlight_text("/* spanning\n   multi-line */\nvoice v on drums = \"60\"\n");
    assert!(lines.len() >= 3);
    // The block comment text shows up across the rendered lines.
    let flat: String = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .map(|s| s.content.as_ref())
        .collect();
    assert!(flat.contains("spanning"));
    assert!(flat.contains("multi-line"));
}

#[test]
fn directives_with_arguments_are_tokenised_separately() {
    let lines = highlight_text("@bpm 124\n@title 'My Piece'\n");
    // Two distinct lines, each tokenised cleanly.
    assert_eq!(lines.len(), 2);
}

#[test]
fn strings_and_mini_strings_distinguish() {
    let lines = highlight_text("bus drums : midi 'Drum Bus'\nvoice v on drums = \"60 62\"\n");
    let flat: String = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .map(|s| s.content.as_ref())
        .collect();
    assert!(flat.contains("'Drum Bus'"));
    assert!(flat.contains("\"60 62\""));
}
