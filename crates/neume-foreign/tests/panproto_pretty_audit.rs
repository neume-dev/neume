//! Audit: for every music grammar registered in our workspace, parse
//! a representative valid source through the grammar and call BOTH
//! `emit_with_protocol` (layout-enriched reconstruct) and
//! `emit_pretty_with_protocol` (bare emit) on the resulting Schema.
//! Report which top-level node kinds drop in each path.

use neume_foreign::{Language, Registry};

struct Case {
    lang: Language,
    label: &'static str,
    source: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            lang: Language::Lilypond,
            label: "lilypond",
            source: "\\version \"2.24.0\"\n\\tempo 4 = 120\n\\new Voice = \"kick\" { c,4 r4 c,4 r4 }\n",
        },
        Case {
            lang: Language::Abc,
            label: "abc",
            source: "X:1\nT:Test\nM:4/4\nL:1/8\nK:C\nCDEF GABc|\n",
        },
        Case {
            lang: Language::SuperCollider,
            label: "supercollider",
            source: "// hello\nPdef(\\kick, Pbind(\\bus, \\drums, \\dur, 0.25));\n",
        },
        Case {
            lang: Language::Csound,
            label: "csound",
            source: "<CsoundSynthesizer>\n<CsInstruments>\ninstr 1\nout 0.5 * oscili(0.5, 440, 1)\nendin\n</CsInstruments>\n</CsoundSynthesizer>\n",
        },
        Case {
            lang: Language::TidalMini,
            label: "tidal_mini",
            source: "bd ~ sn ~",
        },
        Case {
            lang: Language::Tidal,
            label: "haskell (Tidal)",
            source: "d1 $ s \"bd ~ bd ~\" # gain \"0.8\"\n",
        },
        Case {
            lang: Language::Neume,
            label: "neume",
            source: "@bpm 120\nvoice kick on drums = \"bd ~ bd ~\"\n",
        },
    ]
}

#[test]
fn audit_both_emit_paths() {
    let reg = Registry::global();
    eprintln!("\n========= panproto emit audit =========");
    for c in cases() {
        eprintln!("\n--- {}", c.label);
        eprintln!("INPUT ({} bytes):\n{}", c.source.len(), c.source);
        let schema = match reg.parse(c.lang, c.source.as_bytes(), "audit") {
            Ok(s) => s,
            Err(e) => {
                eprintln!("PARSE: {e}");
                continue;
            }
        };

        let r1 = reg
            .inner()
            .emit_with_protocol(c.lang.protocol_name(), &schema);
        match r1 {
            Ok(b) => eprintln!(
                "emit_with_protocol ({} bytes):\n{}",
                b.len(),
                String::from_utf8_lossy(&b)
            ),
            Err(e) => eprintln!("emit_with_protocol: {e}"),
        }
        let r2 = reg
            .inner()
            .emit_pretty_with_protocol(c.lang.protocol_name(), &schema);
        match r2 {
            Ok(b) => eprintln!(
                "emit_pretty_with_protocol ({} bytes):\n{}",
                b.len(),
                String::from_utf8_lossy(&b)
            ),
            Err(e) => eprintln!("emit_pretty_with_protocol: {e}"),
        }
    }
    eprintln!("\n========= end audit =========\n");
}
