#![no_main]

use libfuzzer_sys::fuzz_target;
use neume_rt::{OscDecodeLimits, decode_osc_datagram};

fuzz_target!(|bytes: &[u8]| {
    let _ = decode_osc_datagram(bytes, OscDecodeLimits::default());
});
