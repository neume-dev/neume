#![no_main]

use libfuzzer_sys::fuzz_target;
use neume_live::project::Project;

fuzz_target!(|data: &[u8]| {
    let _ = serde_json::from_slice::<Project>(data);
});
