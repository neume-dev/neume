//! Native neume view: emit/parse against the canonical `@bpm` +
//! `voice NAME on BUS = "PATTERN"` shape.
//!
//! Round-trip is exact for canonical lines; every other line lands in
//! [`ProgramView::complement`] and is re-emitted verbatim.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

/// Emit a `ProgramView` as canonical neume source.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("@bpm {bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "voice {name} on {bus} = \"{pattern}\"\n",
            name = v.name,
            bus = v.bus,
            pattern = v.pattern,
        ));
    }
    for line in &pv.complement {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn bpm_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*@bpm\s+(\d+)\s*$").unwrap())
}

fn voice_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r#"^\s*voice\s+([A-Za-z_][A-Za-z0-9_]*)\s+on\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*"([^"]*)"\s*$"#).unwrap()
    })
}

/// Parse neume source into a `ProgramView`.
#[must_use]
pub fn parse(src: &str) -> ProgramView {
    let mut pv = ProgramView::default();
    for line in src.lines() {
        if let Some(caps) = bpm_re().captures(line) {
            pv.bpm = caps[1].parse().ok();
            continue;
        }
        if let Some(caps) = voice_re().captures(line) {
            pv.voices.push(VoiceView {
                name: caps[1].to_owned(),
                bus: caps[2].to_owned(),
                pattern: caps[3].to_owned(),
            });
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        pv.complement.push(line.to_owned());
    }
    pv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pv() -> ProgramView {
        ProgramView {
            bpm: Some(120),
            voices: vec![
                VoiceView {
                    name: "kick".into(),
                    bus: "drums".into(),
                    pattern: "bd ~ bd ~".into(),
                },
                VoiceView {
                    name: "snare".into(),
                    bus: "drums".into(),
                    pattern: "~ sn ~ sn".into(),
                },
            ],
            complement: vec![],
        }
    }

    #[test]
    fn emit_then_parse_is_identity() {
        let p = pv();
        let text = emit(&p);
        assert_eq!(parse(&text), p);
    }

    #[test]
    fn parse_then_emit_normalises_whitespace() {
        let src = "  @bpm   120  \n\nvoice kick on drums = \"bd ~ bd ~\"\n";
        let parsed = parse(src);
        let re_emitted = emit(&parsed);
        let again = parse(&re_emitted);
        assert_eq!(parsed, again);
    }

    #[test]
    fn complement_lines_round_trip_verbatim() {
        let src = "@bpm 96\nsection 'A' bars 0..4 voices [kick]\nvoice kick on drums = \"bd\"\n";
        let parsed = parse(src);
        assert_eq!(parsed.complement, vec!["section 'A' bars 0..4 voices [kick]".to_owned()]);
        let re_emitted = emit(&parsed);
        assert!(re_emitted.contains("section 'A' bars 0..4"));
    }
}
