use neume_foreign::{ForeignLanguage, ForeignRegistry};
fn main() {
    let reg = ForeignRegistry::new();
    let src = "{ c'4 d'4 e'4 f'4 }";
    println!("=== source: {src:?} ===");
    let schema = reg.parse(ForeignLanguage::Lilypond, src.as_bytes(), "x.ly").unwrap();
    println!("{} vertices, {} edges", schema.vertices.len(), schema.edges.len());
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
            if cs_kind == "literal-value" || cs_kind == "start-byte" || cs_kind == "end-byte" {
                println!("  constraint {id:?} {cs_kind:?} = {:?}", c.value);
            }
        }
    }
}
