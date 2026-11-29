//! Compile the tree-sitter parser source into the crate's static library.
//!
//! The parser was produced ahead of time by `tree-sitter generate` from
//! `grammar.js`; the generated `src/parser.c` ships in the crate so the
//! consumer does not need a working `tree-sitter` CLI to build us.

fn main() {
    let src = std::path::Path::new("src");
    println!("cargo:rerun-if-changed=src/parser.c");
    println!("cargo:rerun-if-changed=src/scanner.c");
    println!("cargo:rerun-if-changed=src/tree_sitter/parser.h");

    let mut build = cc::Build::new();
    let wasm = std::env::var("CARGO_CFG_TARGET_FAMILY")
        .is_ok_and(|families| families.split(',').any(|family| family == "wasm"));
    let freestanding = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "unknown");
    if wasm && freestanding {
        let headers = std::env::var_os("DEP_TREE_SITTER_LANGUAGE_WASM_HEADERS")
            .expect("tree-sitter-language must provide its WebAssembly C headers");
        build.include(headers);
    }
    build
        .include(src)
        .file(src.join("parser.c"))
        .file(src.join("scanner.c"))
        .flag_if_supported("-std=c11")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-unused-but-set-variable")
        .flag_if_supported("-Wno-trigraphs");
    build.compile("tree-sitter-neume");
}
