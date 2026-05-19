//! Lilypond view: emit/parse against a Lilypond-shaped shell that
//! wraps the canonical neume mini-notation strings.
//!
//! Canonical shape (per voice):
//!
//! ```text
//! \new Voice = "kick" \neumePattern #"drums" #"bd ~ bd ~"
//! ```
//!
//! Lilypond's `\new` form is real Lilypond syntax; `\neumePattern` is
//! a Lilypond identifier the user could bind to a real music
//! function. The choice keeps the surface Lilypond-shaped while
//! preserving the canonical bus + pattern strings verbatim.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

const HEADER: &str = "\\version \"2.24.0\"";
const COMPLEMENT_PREFIX: &str = "% NEUME-COMPLEMENT ";

/// Emit a `ProgramView` as a Lilypond-shaped document.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    out.push_str(HEADER);
    out.push('\n');
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("\\tempo 4 = {bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "\\new Voice = \"{name}\" \\neumePattern #\"{bus}\" #\"{pattern}\"\n",
            name = v.name,
            bus = v.bus,
            pattern = v.pattern,
        ));
    }
    for line in &pv.complement {
        out.push_str(COMPLEMENT_PREFIX);
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn tempo_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*\\tempo\s+4\s*=\s*(\d+)\s*$").unwrap())
}

fn voice_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r#"^\s*\\new\s+Voice\s*=\s*"([^"]+)"\s+\\neumePattern\s+#"([^"]*)"\s+#"([^"]*)"\s*$"#,
        )
        .unwrap()
    })
}

/// Parse Lilypond source into a `ProgramView`.
#[must_use]
pub fn parse(src: &str) -> ProgramView {
    let mut pv = ProgramView::default();
    for line in src.lines() {
        if let Some(stripped) = line.trim_start().strip_prefix(COMPLEMENT_PREFIX) {
            pv.complement.push(stripped.to_owned());
            continue;
        }
        if let Some(caps) = tempo_re().captures(line) {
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
        let t = line.trim();
        if t.is_empty() || t == HEADER || t.starts_with('%') {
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
        assert_eq!(parse(&emit(&p)), p);
    }

    #[test]
    fn complement_round_trips() {
        let mut p = pv();
        p.complement.push("section 'A' bars 0..4 voices [kick]".into());
        assert_eq!(parse(&emit(&p)), p);
    }
}
