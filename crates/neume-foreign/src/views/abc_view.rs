//! ABC notation view: ABC-shaped header fields wrapping the
//! canonical neume mini-notation strings.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

const COMPLEMENT_PREFIX: &str = "% NEUME-COMPLEMENT ";

/// Emit a `ProgramView` as an ABC-shaped document.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    out.push_str("X:1\n");
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("Q:{bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "V:{name} bus={bus} pattern=\"{pattern}\"\n",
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

fn bpm_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*Q:\s*(\d+)\s*$").unwrap())
}

fn voice_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r#"^\s*V:\s*([A-Za-z_][A-Za-z0-9_]*)\s+bus=([A-Za-z_][A-Za-z0-9_]*)\s+pattern="([^"]*)"\s*$"#,
        )
        .unwrap()
    })
}

/// Parse ABC source into a `ProgramView`.
#[must_use]
pub fn parse(src: &str) -> ProgramView {
    let mut pv = ProgramView::default();
    for line in src.lines() {
        if let Some(rest) = line.trim_start().strip_prefix(COMPLEMENT_PREFIX) {
            pv.complement.push(rest.to_owned());
            continue;
        }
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
        let t = line.trim();
        if t.is_empty() || t.starts_with('X') || t.starts_with('%') {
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
            bpm: Some(96),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                pattern: "bd bd".into(),
            }],
            complement: vec!["section 'A'".into()],
        }
    }

    #[test]
    fn emit_then_parse_is_identity() {
        let p = pv();
        assert_eq!(parse(&emit(&p)), p);
    }
}
