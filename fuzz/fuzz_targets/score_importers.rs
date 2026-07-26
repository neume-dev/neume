#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&selector, source)) = data.split_first() else {
        return;
    };
    match selector % 3 {
        0 => {
            let _ = neume_foreign::parse_musicxml(source);
        }
        1 => {
            let _ = neume_foreign::parse_smf(source);
        }
        _ => {
            let _ = neume_foreign::parse_scl(source);
        }
    }
});
