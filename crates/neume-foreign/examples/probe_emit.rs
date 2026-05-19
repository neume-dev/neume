use neume_foreign::{ForeignLanguage, ForeignRegistry};
use panproto_parse::ParserRegistry;

fn main() {
    let reg = ForeignRegistry::new();
    let inner = panproto_parse::ParserRegistry::new();
    let src = "{ c'4 d'4 e'4 f'4 }";
    println!("input  ({:>3} bytes): {src:?}", src.len());
    let schema = reg.parse(ForeignLanguage::Lilypond, src.as_bytes(), "x.ly").unwrap();
    match inner.emit_with_protocol("lilypond", &schema) {
        Ok(bytes) => {
            let s = String::from_utf8_lossy(&bytes);
            println!("output ({:>3} bytes): {s:?}", bytes.len());
            println!("byte-exact equal: {}", src.as_bytes() == bytes);
        }
        Err(e) => println!("emit error: {e}"),
    }
}
