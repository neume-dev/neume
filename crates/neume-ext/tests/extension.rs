//! End-to-end extension host, sandbox, registry, and determinism tests.

use std::sync::Arc;

use neume_core::ticks::{BAR, Meter, PPQ};
use neume_core::{MidiEvent, Pattern};
use neume_ext::{
    ExtensionHost, Manifest, PatternTransform, PatternTransformArg, PatternTransformContext,
    PatternTransformError, PatternTransformRegistry,
};
use neume_stoch::SeedPath;
use proptest::prelude::*;

const TRANSPOSE: &[u8] = include_bytes!("fixtures/transpose.wat");
const LOOP: &[u8] = include_bytes!("fixtures/loop.wat");
const GENERATOR: &[u8] = include_bytes!("fixtures/generator.wat");

fn manifest() -> Manifest {
    Manifest::from_toml(include_str!("fixtures/manifest.toml")).unwrap()
}

fn context(seed: u64) -> PatternTransformContext {
    PatternTransformContext {
        span: BAR,
        cycle: Meter::standard().to_cycle(),
        ppq: PPQ as u32,
        channel: 0,
        voice_name: "fixture".to_owned(),
        seed_path: SeedPath::root(seed),
        seed_occurrence: 0,
        seed_override: None,
        harmonic_context: None,
    }
}

fn pattern(pitches: &[u8]) -> Pattern<MidiEvent> {
    Pattern::from_events(
        pitches.iter().enumerate().map(|(index, pitch)| {
            MidiEvent::new(i64::try_from(index).unwrap() * 240, 120, *pitch, 100, 0).unwrap()
        }),
        "fixture",
    )
}

#[test]
fn wasm_transpose_matches_native_through_existing_registry() {
    let loaded = ExtensionHost::new(1_000_000)
        .load(TRANSPOSE, &manifest())
        .unwrap();
    let mut registry = PatternTransformRegistry::new();
    loaded.register_into(&mut registry).unwrap();
    let input = pattern(&[0, 60, 125]);
    let (actual, span) = registry
        .apply(
            "wasm-transpose",
            &input,
            &[PatternTransformArg::Int(5)],
            &context(7),
        )
        .unwrap();
    assert_eq!(actual, input.transpose(5));
    assert_eq!(span, BAR);
}

#[test]
fn separate_hosts_are_byte_deterministic() {
    let first = ExtensionHost::new(1_000_000)
        .load(TRANSPOSE, &manifest())
        .unwrap();
    let second = ExtensionHost::new(1_000_000)
        .load(TRANSPOSE, &manifest())
        .unwrap();
    let input = pattern(&[40, 60, 80]);
    let args = [PatternTransformArg::Int(-7)];
    let a = first.transforms()[0]
        .apply(&input, &args, &context(99))
        .unwrap();
    let b = second.transforms()[0]
        .apply(&input, &args, &context(99))
        .unwrap();
    assert_eq!(a, b);
}

proptest! {
    #[test]
    fn determinism_over_patterns_and_args(
        pitches in prop::collection::vec(0_u8..=127, 0..32),
        semitones in -24_i32..=24,
        seed in any::<u64>(),
    ) {
        let loaded = ExtensionHost::new(1_000_000)
            .load(TRANSPOSE, &manifest())
            .unwrap();
        let transform = &loaded.transforms()[0];
        let input = pattern(&pitches);
        let args = [PatternTransformArg::Int(semitones)];
        let first = transform.apply(&input, &args, &context(seed)).unwrap();
        let second = transform.apply(&input, &args, &context(seed)).unwrap();
        prop_assert_eq!(&first, &second);
        prop_assert_eq!(first.0, input.transpose(semitones));
    }
}

#[test]
fn fuel_exhaustion_is_an_inapplicable_transform_error() {
    let loaded = ExtensionHost::new(2_000).load(LOOP, &manifest()).unwrap();
    let error = loaded.transforms()[0]
        .apply(&pattern(&[60]), &[PatternTransformArg::Int(1)], &context(0))
        .unwrap_err();
    assert!(matches!(error, PatternTransformError::Inapplicable { .. }));
    assert!(error.to_string().contains("fuel"));
}

#[test]
fn components_with_ambient_imports_are_rejected() {
    let importing = br#"
        (component
          (type $clock (func (result u64)))
          (import "wasi:clocks/wall-clock@0.2.0" (func $clock-import (type $clock))))
    "#;
    let error = ExtensionHost::new(1_000_000)
        .load(importing, &manifest())
        .err()
        .expect("ambient import must fail");
    assert!(error.to_string().contains("imports are not permitted"));
}

#[test]
fn manifest_validation_rejects_duplicates_and_unknown_fields() {
    let duplicate = r#"
        schema_version = 1
        [[transforms]]
        name = "same"
        [[transforms]]
        name = "same"
    "#;
    assert!(Manifest::from_toml(duplicate).is_err());
    assert!(Manifest::from_toml("schema_version = 1\nunknown = true").is_err());
}

#[test]
fn loaded_transform_is_an_arc_of_the_existing_trait() {
    let loaded = ExtensionHost::new(1_000_000)
        .load(TRANSPOSE, &manifest())
        .unwrap();
    let transform: Arc<dyn PatternTransform> = loaded.transforms()[0].clone();
    assert_eq!(transform.name(), "wasm-transpose");
}

#[test]
fn generator_drives_the_existing_time_pattern_stream() {
    let manifest = Manifest::from_toml(
        r#"
            schema_version = 1
            [[transforms]]
            name = "echo"
            [generator]
            name = "pulse"
        "#,
    )
    .unwrap();
    let loaded = ExtensionHost::new(1_000_000)
        .load(GENERATOR, &manifest)
        .unwrap();
    let generator = loaded.generator().unwrap();
    let first = generator.unfold(&[0], 0, 120).unwrap();
    assert_eq!(first.next_state, [1]);
    assert_eq!(first.events[0].pitch(), 60);

    let stream = generator.stream(vec![0], 120).unwrap();
    let events = stream.take(360);
    assert_eq!(
        events.iter().map(MidiEvent::pitch).collect::<Vec<_>>(),
        [60, 61, 62]
    );
    assert_eq!(
        events.iter().map(MidiEvent::start_tick).collect::<Vec<_>>(),
        [0, 120, 240]
    );
}
