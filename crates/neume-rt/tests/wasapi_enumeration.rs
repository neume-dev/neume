//! WASAPI enumeration must remain available after an earlier caller exits.

#![cfg(windows)]

#[test]
fn audio_catalog_can_be_enumerated_after_the_first_caller_exits() {
    for _ in 0..2 {
        let catalog = std::thread::spawn(neume_rt::enumerate_audio_devices)
            .join()
            .expect("audio device enumeration should return a catalog");
        assert!(catalog.schema_version > 0);
    }
}
