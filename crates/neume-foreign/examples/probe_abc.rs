use neume_foreign::{ForeignLanguage, ForeignRegistry};
fn main() {
    let reg = ForeignRegistry::new();
    let src = "X:1\nT:T\nM:4/4\nK:C\nCDEF GABc|\n";
    let schema = reg.parse(ForeignLanguage::Abc, src.as_bytes(), "t.abc").unwrap();
    println!("{} vertices, {} edges", schema.vertices.len(), schema.edges.len());
    let mut by_id: Vec<_> = schema.vertices.values().collect();
    by_id.sort_by_key(|v| {
        let id: &str = v.id.as_ref();
        id.to_owned()
    });
    for v in &by_id {
        let id: &str = v.id.as_ref();
        let kind: &str = v.kind.as_ref();
        let lit = schema.constraints.get(&v.id).and_then(|cs| {
            cs.iter().find(|c| {
                let s: &str = c.sort.as_ref();
                s == "literal-value"
            }).map(|c| c.value.clone())
        });
        println!("  vertex id={id:?} kind={kind:?} literal={lit:?}");
    }
}
