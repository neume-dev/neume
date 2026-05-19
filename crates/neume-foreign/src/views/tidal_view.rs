//! Tidal Cycles view: Haskell-host `d_NAME = s "PATTERN"` lines, one
//! per voice. Tempo is set via `setcps`.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

const COMPLEMENT_PREFIX: &str = "-- NEUME-COMPLEMENT ";

/// Emit a `ProgramView` as a Tidal Cycles document.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    if let Some(bpm) = pv.bpm {
        // `cps = bpm / 60 / 4` for a 4/4 cycle: standard Tidal idiom.
        out.push_str(&format!("setcps ({bpm} / 60 / 4)\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "d_{name} = s \"{pattern}\" -- bus={bus}\n",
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
    R.get_or_init(|| {
        Regex::new(r"^\s*setcps\s*\(\s*(\d+)\s*/\s*60\s*/\s*4\s*\)\s*$").unwrap()
    })
}

fn voice_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(
            r#"^\s*d_([A-Za-z_][A-Za-z0-9_]*)\s*=\s*s\s*"([^"]*)"\s*--\s*bus=([A-Za-z_][A-Za-z0-9_]*)\s*$"#,
        )
        .unwrap()
    })
}

/// Parse Tidal Cycles source into a `ProgramView`.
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
                pattern: caps[2].to_owned(),
                bus: caps[3].to_owned(),
            });
            continue;
        }
        let t = line.trim();
        if t.is_empty() || t.starts_with("--") {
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
            bpm: Some(128),
            voices: vec![
                VoiceView {
                    name: "kick".into(),
                    bus: "drums".into(),
                    pattern: "bd cp bd cp".into(),
                },
                VoiceView {
                    name: "bass".into(),
                    bus: "synth".into(),
                    pattern: "c2 ~ g2 ~".into(),
                },
            ],
            complement: vec!["section 'A' bars 0..4 voices [kick, bass]".into()],
        };
        assert_eq!(parse(&emit(&p)), p);
    }
}
