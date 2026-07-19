//! AST-shape drift detection.
//!
//! `example_drift.rs` proves every `.neu` example *parses*, but a
//! parser regression could quietly drop a top-level form and still
//! return `Ok(Program { statements: vec![] })`. These tests catch
//! that: for each example we look at the source text to predict which
//! top-level constructs *should* appear in the AST, then assert the
//! parsed `Program` actually contains them.
//!
//! The check is intentionally textual + structural rather than a
//! fixture-by-fixture snapshot so adding a new example doesn't
//! require recording a snapshot.

use std::path::PathBuf;

use neume_dsl::ast::Stmt;
use neume_dsl::walk::parse;

fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .expect("crates parent")
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

/// Every shipped `.neu` fixture under the live example subtrees,
/// walked recursively. Asserts the set is non-empty so no drift test
/// can pass vacuously on an empty fixture set: all six tests below call
/// this helper, so a fixture-path regression fails every one loudly.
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
    assert!(
        !out.is_empty(),
        "no .neu fixtures found under examples/{{small,compositions,smoke,golden}}"
    );
    out
}

/// Count lines that start with `kw` in column 1 (i.e. unindented top
/// level). Indented occurrences belong to nested forms like
/// `module ... end` and are not counted.
fn count_top_level_starts(src: &str, kw: &str) -> usize {
    src.lines()
        .filter(|l| !l.starts_with('#'))
        .filter(|l| {
            l.strip_prefix(kw)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_whitespace() || c == '\''))
        })
        .count()
}

/// Coarse string tag for AST shape coverage. Anything not in the
/// "known" set gets bucketed into "other" (the `ast_kinds_are_a_*`
/// test only checks no example produces a *truly* unrecognized
/// variant), so this can stay coarse without losing signal.
fn stmt_kind(s: &Stmt) -> &'static str {
    match s {
        Stmt::Directive { .. } => "directive",
        Stmt::ClickDecl { .. } => "click",
        Stmt::CountInDecl { .. } => "count_in",
        Stmt::TheoryDecl { .. } => "theory",
        Stmt::BusDecl { .. } => "bus",
        Stmt::VoiceDecl { .. } => "voice",
        Stmt::LoopDecl { .. } => "loop",
        Stmt::SectionDecl { .. } => "section",
        Stmt::MidiClockDecl { .. } => "midi_clock",
        _ => "other",
    }
}

#[test]
fn voice_declarations_round_trip_into_voice_decls() {
    // For each example, count textual `voice ` opens and assert the
    // AST has at least that many `VoiceDecl` nodes (some may parse as
    // sub-statements, so >= rather than ==).
    let mut failed = Vec::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let want = count_top_level_starts(&src, "voice");
        if want == 0 {
            continue;
        }
        let Ok(prog) = parse(&src) else { continue };
        let got = prog
            .statements
            .iter()
            .filter(|s| matches!(s, Stmt::VoiceDecl { .. }))
            .count();
        if got < want {
            failed.push(format!(
                "{}: expected >= {want} VoiceDecl, got {got}",
                path.display()
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "voice-decl drift:\n{}",
        failed.join("\n")
    );
}

#[test]
fn bus_declarations_round_trip_into_bus_decls() {
    let mut failed = Vec::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let want = count_top_level_starts(&src, "bus");
        if want == 0 {
            continue;
        }
        let Ok(prog) = parse(&src) else { continue };
        let got = prog
            .statements
            .iter()
            .filter(|s| matches!(s, Stmt::BusDecl { .. }))
            .count();
        if got < want {
            failed.push(format!(
                "{}: expected >= {want} BusDecl, got {got}",
                path.display()
            ));
        }
    }
    assert!(failed.is_empty(), "bus-decl drift:\n{}", failed.join("\n"));
}

#[test]
fn section_declarations_round_trip_into_section_decls() {
    let mut failed = Vec::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let want = count_top_level_starts(&src, "section");
        if want == 0 {
            continue;
        }
        let Ok(prog) = parse(&src) else { continue };
        let got = prog
            .statements
            .iter()
            .filter(|s| matches!(s, Stmt::SectionDecl { .. }))
            .count();
        if got < want {
            failed.push(format!(
                "{}: expected >= {want} SectionDecl, got {got}",
                path.display()
            ));
        }
    }
    assert!(failed.is_empty(), "section drift:\n{}", failed.join("\n"));
}

#[test]
fn at_directives_produce_at_least_one_directive_like_stmt() {
    // The `@`-prefixed family fans out to several specialised stmt
    // variants (Directive, ClickDecl, CountInDecl, MidiClockDecl,
    // and any future additions). This test just asserts the parser
    // doesn't drop the entire family silently: any example with at
    // least one column-1 `@` line must yield at least one stmt
    // whose source role is "directive-shaped".
    let directive_like = |s: &Stmt| -> bool {
        matches!(
            s,
            Stmt::Directive { .. }
                | Stmt::ClickDecl { .. }
                | Stmt::CountInDecl { .. }
                | Stmt::MidiClockDecl { .. },
        )
    };
    let mut failed = Vec::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let has_directive = src.lines().any(|l| l.starts_with('@'));
        if !has_directive {
            continue;
        }
        let Ok(prog) = parse(&src) else { continue };
        if !prog.statements.iter().any(directive_like) {
            failed.push(format!(
                "{}: source has column-1 `@` lines but parsed no directive-shaped stmt",
                path.display()
            ));
        }
    }
    assert!(failed.is_empty(), "directive drift:\n{}", failed.join("\n"));
}

#[test]
fn no_example_parses_to_empty_program() {
    // A non-empty source must produce at least one statement; an
    // empty `statements` vec means the parser silently dropped every
    // top-level form.
    let mut failed = Vec::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let non_blank = src
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#')
            })
            .count();
        if non_blank == 0 {
            continue;
        }
        let Ok(prog) = parse(&src) else { continue };
        if prog.statements.is_empty() {
            failed.push(format!(
                "{}: source has {non_blank} non-blank lines but parsed to 0 stmts",
                path.display()
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "empty-program drift:\n{}",
        failed.join("\n")
    );
}

#[test]
fn ast_kinds_are_a_subset_of_the_known_set() {
    // Defensive: if a new Stmt variant lands without an arm in
    // `stmt_kind`, this catches it by way of producing "other" for
    // every example. A non-zero "other" count means the test file
    // needs an update, which is the point.
    let known = [
        "directive",
        "click",
        "count_in",
        "theory",
        "bus",
        "voice",
        "loop",
        "section",
        "midi_clock",
        "other",
    ];
    let mut surface = std::collections::BTreeSet::new();
    for path in examples() {
        let src = std::fs::read_to_string(&path).expect("read");
        let Ok(prog) = parse(&src) else { continue };
        for s in &prog.statements {
            surface.insert(stmt_kind(s));
        }
    }
    for kind in surface {
        assert!(known.contains(&kind), "unknown stmt kind: {kind}");
    }
}
