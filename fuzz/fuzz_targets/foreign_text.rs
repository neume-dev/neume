#![no_main]

use libfuzzer_sys::fuzz_target;
use neume_foreign::{Language, Registry};

thread_local! {
    static REGISTRY: Registry = Registry::new();
}

const LANGUAGES: [Language; 7] = [
    Language::Neume,
    Language::Lilypond,
    Language::Abc,
    Language::SuperCollider,
    Language::Csound,
    Language::TidalMini,
    Language::Tidal,
];

fuzz_target!(|data: &[u8]| {
    let Some((&selector, source)) = data.split_first() else {
        return;
    };
    let language = LANGUAGES[usize::from(selector) % LANGUAGES.len()];
    REGISTRY.with(|registry| {
        let _ = registry.parse(language, source, "fuzz-input");
    });
});
