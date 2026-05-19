use neume_foreign::{ForeignLanguage, ForeignRegistry};
fn main() {
    let reg = ForeignRegistry::new();
    for src in &["arpy", "arpy:7"] {
        println!("=== source: {src:?} ===");
        let schema = reg.parse(ForeignLanguage::TidalMini, src.as_bytes(), "x.tidal").unwrap();
        for v in schema.vertices.values() {
            let id: &str = v.id.as_ref();
            let kind: &str = v.kind.as_ref();
            println!("  vertex id={id:?} kind={kind:?}");
        }
        for e in schema.edges.keys() {
            let s: &str = e.src.as_ref();
            let t: &str = e.tgt.as_ref();
            let k: &str = e.kind.as_ref();
            println!("  edge {s:?} -> {t:?} ({k:?})");
        }
        for (vid, cs) in &schema.constraints {
            let id: &str = vid.as_ref();
            for c in cs {
                let cs_kind: &str = c.sort.as_ref();
                if cs_kind == "literal-value" {
                    println!("  literal {id:?} = {:?}", c.value);
                }
            }
        }
        println!();
    }
}
