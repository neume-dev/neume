#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let _ = neume_dsl::parse(source);
    let _ = neume_dsl::parse_mini_ast(source);
});
