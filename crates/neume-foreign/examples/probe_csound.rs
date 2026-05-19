use neume_foreign::{ForeignLanguage, ForeignRegistry};
fn main() {
    let reg = ForeignRegistry::new();
    let src = "<CsoundSynthesizer>\n<CsInstruments>\ninstr 1\n  a1 oscili 0.1, 440, 1\n  out a1\nendin\n</CsInstruments>\n</CsoundSynthesizer>\n";
    let schema = reg.parse(ForeignLanguage::Csound, src.as_bytes(), "x.csd").unwrap();
    println!("Edges from $7 (instrument_definition):");
    for e in schema.edges.keys() {
        let s: &str = e.src.as_ref();
        if s != "x.csd::$7" { continue; }
        let t: &str = e.tgt.as_ref();
        let k: &str = e.kind.as_ref();
        println!("  {s:?} -> {t:?} ({k:?})");
    }
}
