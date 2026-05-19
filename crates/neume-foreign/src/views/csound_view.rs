//! Csound view: Csound-shaped `instr ... endin` blocks wrapping the
//! canonical neume mini-notation strings.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

const COMPLEMENT_PREFIX: &str = "; NEUME-COMPLEMENT ";

/// Emit a `ProgramView` as a Csound-shaped document.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("; bpm {bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "instr {name} ; bus={bus} pattern=\"{pattern}\"\nendin\n",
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
    R.get_or_init(|| Regex::new(r"^\s*;\s*bpm\s+(\d+)\s*$").unwrap())
}

fn voice_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r#"^\s*instr\s+([A-Za-z_][A-Za-z0-9_]*)\s*;\s*bus=([A-Za-z_][A-Za-z0-9_]*)\s+pattern="([^"]*)"\s*$"#,
        )
        .unwrap()
    })
}

/// Parse Csound source into a `ProgramView`.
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
        if t.is_empty() || t == "endin" || t.starts_with(';') {
            continue;
        }
        pv.complement.push(line.to_owned());
    }
    pv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let p = ProgramView {
            bpm: Some(110),
            voices: vec![VoiceView {
                name: "kick".into(),
                bus: "drums".into(),
                pattern: "bd ~ bd ~".into(),
            }],
            complement: vec!["section 'A'".into()],
        };
        assert_eq!(parse(&emit(&p)), p);
    }
}
