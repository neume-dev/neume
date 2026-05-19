//! Csound → instrument-definition list bridge.
//!
//! Like SuperCollider, Csound source declares *instruments* (each
//! `instr N ... endin` block within `<CsInstruments>`), not note
//! sequences. The score section (`<CsScore>`) carries note triggers
//! as `i N start dur ...` lines; slice-1 extracts instrument
//! definitions only.
//!
//! Requires Csound source in CSD (Csound Document) form with the
//! `<CsoundSynthesizer>` wrapper. Bare `.orc` files parse as a single
//! opaque `cs_legacy_file` vertex — the tree-sitter Csound grammar
//! shipped in panproto-grammars only structures the CSD format.

use panproto_gat::Name;
use panproto_schema::{Schema, Vertex};
use thiserror::Error;

/// Errors raised by the Csound bridge.
#[derive(Debug, Error)]
pub enum CsoundBridgeError {
    /// The parsed Schema has no `source_file` root.
    #[error("csound schema has no source_file")]
    NoSourceFile,
    /// An instrument definition has no number-typed child.
    #[error("csound: instrument definition {0:?} has no number")]
    NoInstrNumber(String),
}

/// A Csound instrument definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CsoundInstr {
    /// Instrument number (e.g. `1` from `instr 1 ... endin`).
    pub number: u32,
}

fn vertex_start_byte(schema: &Schema, vid: &str) -> Option<i64> {
    let cs = schema.constraints.get(&Name::from(vid))?;
    cs.iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == "start-byte"
        })?
        .value
        .parse::<i64>()
        .ok()
}

fn vertex_literal(schema: &Schema, vid: &str) -> Option<String> {
    let cs = schema.constraints.get(&Name::from(vid))?;
    cs.iter()
        .find(|c| {
            let s: &str = c.sort.as_ref();
            s == "literal-value"
        })
        .map(|c| c.value.clone())
}

/// Translate a parsed Csound Schema (CSD format) into a list of
/// [`CsoundInstr`] definitions.
///
/// Walks every `instrument_definition` vertex, reads its `number` child's
/// literal-value as the instrument number.
///
/// # Errors
///
/// Returns [`CsoundBridgeError::NoSourceFile`] if the parsed Schema has
/// no `source_file` vertex; [`CsoundBridgeError::NoInstrNumber`] if an
/// `instrument_definition` lacks a number child.
pub fn csound_to_instruments(schema: &Schema) -> Result<Vec<CsoundInstr>, CsoundBridgeError> {
    let _root = schema
        .vertices
        .values()
        .find(|v| {
            let k: &str = v.kind.as_ref();
            k == "source_file"
        })
        .ok_or(CsoundBridgeError::NoSourceFile)?;

    let mut instrs: Vec<(CsoundInstr, i64)> = Vec::new();
    for v in schema.vertices.values() {
        let kind: &str = v.kind.as_ref();
        if kind != "instrument_definition" {
            continue;
        }
        let def_id: &str = v.id.as_ref();
        // The instrument number is reached via a *named* edge (`name`),
        // not via `child_of`.
        let mut num_v: Option<&Vertex> = None;
        for edge in schema.edges.keys() {
            let kind: &str = edge.kind.as_ref();
            let src: &str = edge.src.as_ref();
            if kind != "name" || src != def_id {
                continue;
            }
            let tgt: &str = edge.tgt.as_ref();
            if let Some(target_v) = schema.vertices.get(&Name::from(tgt)) {
                num_v = Some(target_v);
                break;
            }
        }
        let Some(num) = num_v else {
            return Err(CsoundBridgeError::NoInstrNumber(def_id.to_owned()));
        };
        let lit = vertex_literal(schema, num.id.as_ref()).ok_or_else(|| {
            CsoundBridgeError::NoInstrNumber(def_id.to_owned())
        })?;
        let n = lit.parse::<u32>().map_err(|_| {
            CsoundBridgeError::NoInstrNumber(def_id.to_owned())
        })?;
        let start = vertex_start_byte(schema, def_id).unwrap_or(i64::MAX);
        instrs.push((CsoundInstr { number: n }, start));
    }
    instrs.sort_by_key(|(_, b)| *b);
    Ok(instrs.into_iter().map(|(i, _)| i).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ForeignLanguage, ForeignRegistry};

    fn parse_csd(src: &str) -> Schema {
        ForeignRegistry::new()
            .parse(ForeignLanguage::Csound, src.as_bytes(), "x.csd")
            .unwrap()
    }

    const SINGLE_INSTR: &str = "\
<CsoundSynthesizer>
<CsInstruments>
instr 1
  a1 oscili 0.1, 440, 1
  out a1
endin
</CsInstruments>
</CsoundSynthesizer>
";

    const TWO_INSTRS: &str = "\
<CsoundSynthesizer>
<CsInstruments>
instr 1
  a1 oscili 0.1, 440, 1
  out a1
endin

instr 2
  a2 oscili 0.1, 880, 1
  out a2
endin
</CsInstruments>
</CsoundSynthesizer>
";

    #[test]
    fn single_instrument_extracts_number_one() {
        let schema = parse_csd(SINGLE_INSTR);
        let instrs = csound_to_instruments(&schema).unwrap();
        assert_eq!(instrs.len(), 1);
        assert_eq!(instrs[0].number, 1);
    }

    #[test]
    fn two_instruments_extract_in_source_order() {
        let schema = parse_csd(TWO_INSTRS);
        let instrs = csound_to_instruments(&schema).unwrap();
        assert_eq!(instrs.len(), 2);
        assert_eq!(instrs[0].number, 1);
        assert_eq!(instrs[1].number, 2);
    }

    #[test]
    fn empty_csd_yields_zero_instruments() {
        let schema =
            parse_csd("<CsoundSynthesizer>\n<CsInstruments>\n</CsInstruments>\n</CsoundSynthesizer>\n");
        let instrs = csound_to_instruments(&schema).unwrap();
        assert!(instrs.is_empty());
    }
}
