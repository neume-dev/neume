//! Tidal mini-notation view: comment-headed mini-notation lines, one
//! per voice, with the canonical pattern as the line content. Mini
//! notation IS the canonical pattern language, so this view is the
//! most direct mapping.

use std::sync::OnceLock;

use regex::Regex;

use super::{ProgramView, VoiceView};

const COMPLEMENT_PREFIX: &str = "-- NEUME-COMPLEMENT ";

/// Emit a `ProgramView` as a Tidal mini-notation document.
#[must_use]
pub fn emit(pv: &ProgramView) -> String {
    let mut out = String::new();
    if let Some(bpm) = pv.bpm {
        out.push_str(&format!("-- bpm {bpm}\n"));
    }
    for v in &pv.voices {
        out.push_str(&format!(
            "-- voice {name} on {bus}\n{pattern}\n",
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
    R.get_or_init(|| Regex::new(r"^\s*--\s*bpm\s+(\d+)\s*$").unwrap())
}

fn header_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"^\s*--\s*voice\s+([A-Za-z_][A-Za-z0-9_]*)\s+on\s+([A-Za-z_][A-Za-z0-9_]*)\s*$")
            .unwrap()
    })
}

/// Parse Tidal mini-notation source into a `ProgramView`. The
/// parser is a tiny line-pair automaton: a `-- voice NAME on BUS`
/// comment binds the next non-empty, non-complement line as that
/// voice's pattern.
#[must_use]
pub fn parse(src: &str) -> ProgramView {
    let mut pv = ProgramView::default();
    let mut pending: Option<(String, String)> = None;
    for line in src.lines() {
        if let Some(rest) = line.trim_start().strip_prefix(COMPLEMENT_PREFIX) {
            pv.complement.push(rest.to_owned());
            continue;
        }
        if let Some(caps) = bpm_re().captures(line) {
            pv.bpm = caps[1].parse().ok();
            continue;
        }
        if let Some(caps) = header_re().captures(line) {
            pending = Some((caps[1].to_owned(), caps[2].to_owned()));
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with("--") {
            // unrecognised comment: ignored.
            continue;
        }
        if let Some((name, bus)) = pending.take() {
            pv.voices.push(VoiceView {
                name,
                bus,
                pattern: t.to_owned(),
            });
        } else {
            pv.complement.push(line.to_owned());
        }
    }
    pv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let p = ProgramView {
            bpm: Some(135),
            voices: vec![
                VoiceView {
                    name: "kick".into(),
                    bus: "drums".into(),
                    pattern: "bd ~ bd ~".into(),
                },
                VoiceView {
                    name: "hat".into(),
                    bus: "drums".into(),
                    pattern: "hh hh hh hh".into(),
                },
            ],
            complement: vec!["section 'A'".into()],
        };
        assert_eq!(parse(&emit(&p)), p);
    }
}
