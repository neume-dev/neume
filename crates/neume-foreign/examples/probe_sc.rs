use neume_foreign::{ForeignLanguage, ForeignRegistry};
fn main() {
    let reg = ForeignRegistry::new();
    let src = "SynthDef(\\test, { |freq=440| Out.ar(0, SinOsc.ar(freq, 0, 0.1)) }).add;\n";
    let schema = reg.parse(ForeignLanguage::SuperCollider, src.as_bytes(), "x.scd").unwrap();
    println!("{} vertices", schema.vertices.len());
    let mut v: Vec<_> = schema.vertices.values().collect();
    v.sort_by_key(|v| v.id.as_ref().to_owned());
    for v in v.iter().take(15) {
        let id: &str = v.id.as_ref();
        let kind: &str = v.kind.as_ref();
        let lit = schema.constraints.get(&v.id).and_then(|cs| cs.iter().find(|c| {
            let s: &str = c.sort.as_ref(); s == "literal-value"
        }).map(|c| c.value.clone()));
        println!("  v id={id:?} kind={kind:?} literal={lit:?}");
    }
}
