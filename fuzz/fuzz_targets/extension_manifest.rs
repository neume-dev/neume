#![no_main]

use libfuzzer_sys::fuzz_target;
use neume_ext_contract::Manifest;

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let _ = Manifest::from_toml(source);
});
