use panproto_parse::ParserRegistry;
use panproto_schema::{Protocol, SchemaBuilder};

fn main() {
    // Mimic the protocol the lilypond parser registers under.
    let protocol = Protocol {
        name: "lilypond".into(),
        schema_theory: "ThLilypond".into(),
        instance_theory: "ThLilypondInstance".into(),
        ..Protocol::default()
    };
    // Try to build a minimal schema and emit it.
    let schema = SchemaBuilder::new(&protocol)
        .vertex("root", "lilypond_program", None).unwrap()
        .vertex("blk", "expression_block", None).unwrap()
        .vertex("sym_c", "symbol", None).unwrap()
        .vertex("dur_4", "unsigned_integer", None).unwrap()
        .edge("root", "blk", "child_of", None).unwrap()
        .edge("blk", "sym_c", "child_of", None).unwrap()
        .edge("blk", "dur_4", "child_of", None).unwrap()
        .constraint("sym_c", "literal-value", "c")
        .constraint("dur_4", "literal-value", "4")
        .build().unwrap();
    let inner = ParserRegistry::new();
    match inner.emit_pretty_with_protocol("lilypond", &schema) {
        Ok(bytes) => {
            println!("OK: {:?}", String::from_utf8_lossy(&bytes));
        }
        Err(e) => println!("ERR: {e}"),
    }
}
