//! Tidal mini-notation view — fully grammar-driven both directions.
//!
//! Mini-notation has no comment syntax in its grammar (verified by
//! probing the registered `tidal_mini` parser's vertex kinds: only
//! `event`, `identifier`, `rest`, `source_file`). It therefore
//! cannot carry voice / bus / bpm metadata, so this view is a
//! **lossy projection**, not a round-trip lens: emission writes the
//! first voice's body as mini-notation source; parsing validates that
//! source through the real `tidal_mini` grammar and wraps the whole
//! input as a single anonymous voice.
//!
//! Both directions route bytes through the registered grammar — emit
//! parses the body through `tidal_mini` and re-emits via
//! [`panproto_parse::ParserRegistry::pretty_with_protocol`]; parse
//! likewise runs the source through the grammar before forming the
//! [`ProgramView`]. No string concatenation produces output bytes.
//!
//! Multi-voice round-trips through this view drop every voice after
//! the first plus all `bpm` / `bus` / `complement` data. The laws
//! test set excludes [`crate::Language::TidalMini`] from the
//! round-trip-everywhere claim; the self-loop identity (parse ∘ emit
//! on a single-voice ProgramView) still holds.

use crate::registry::{Language, LanguageError, Registry};

use super::{ProgramView, VoiceView};

/// Emit a [`ProgramView`] as Tidal mini-notation source. The first
/// voice's body is parsed through the `tidal_mini` grammar and the
/// resulting Schema re-emitted via `pretty_with_protocol`. The
/// canonical neume body shape is `"<mini>"` (quoted); we strip the
/// surrounding quotes before handing the inner mini-text to the
/// grammar, since `tidal_mini`'s root production is a bare event
/// stream, not a quoted literal.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the first voice's body fails
/// to parse through the `tidal_mini` grammar or the grammar's emit
/// pass fails. A [`ProgramView`] with no voices is a valid empty
/// program and yields `Ok(String::new())`.
pub fn emit(pv: &ProgramView) -> Result<String, LanguageError> {
    let Some(v) = pv.voices.first() else {
        return Ok(String::new());
    };
    let inner = strip_outer_quotes(&v.body);
    let reg = Registry::global();
    let schema = reg.parse(Language::TidalMini, inner.as_bytes(), "view.mini")?;
    let bytes = reg
        .inner()
        .emit_with_protocol("tidal_mini", &schema)
        .map_err(|e| LanguageError::Parse(format!("{e}")))?;
    String::from_utf8(bytes).map_err(|e| LanguageError::Parse(format!("{e}")))
}

/// Parse a Tidal mini-notation source through the real `tidal_mini`
/// grammar and wrap it as a single anonymous voice.
///
/// # Errors
///
/// Returns [`LanguageError::Parse`] when the `tidal_mini` grammar
/// rejects `src`. Empty input yields `Ok(ProgramView::default())`.
pub fn parse(src: &str) -> Result<ProgramView, LanguageError> {
    let reg = Registry::global();
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Ok(ProgramView::default());
    }
    let schema = reg.parse(Language::TidalMini, trimmed.as_bytes(), "view.mini")?;
    // The mini-notation string is the content itself; this view walks
    // no canonical neume markers out of it, so there is nothing to
    // recover past a syntax error. Any recovered `ERROR` vertex is a
    // genuine parse failure. Valid mini-notation recovers no `ERROR`
    // node, so well-formed input still parses.
    super::foreign_common::reject_error_nodes(&schema, Language::TidalMini, false)?;
    let body = if trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed.to_owned()
    } else {
        let mut s = String::with_capacity(trimmed.len() + 2);
        s.push('"');
        s.push_str(trimmed);
        s.push('"');
        s
    };
    Ok(ProgramView {
        bpm: None,
        voices: vec![VoiceView {
            name: "unnamed".into(),
            bus: "drums".into(),
            body,
        }],
        complement: vec![],
    })
}

fn strip_outer_quotes(body: &str) -> String {
    let t = body.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].to_owned()
    } else {
        t.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_voice_round_trips_as_mini_notation() {
        let p = ProgramView {
            bpm: None,
            voices: vec![VoiceView {
                name: "unnamed".into(),
                bus: "drums".into(),
                body: r#""bd ~ bd ~""#.into(),
            }],
            complement: vec![],
        };
        assert_eq!(
            parse(&emit(&p).expect("emit tidal_mini")).expect("parse tidal_mini"),
            p
        );
    }
}
