//! Executable contract for the concise spectral DSL tutorial.

use std::path::{Path, PathBuf};

use neume_core::{MidiEvent, Pattern};
use neume_dsl::{denote::denote, elaborate, parse, unparse};
use neume_output::write_midi;
use neume_structure::{ExtensionKey, ExtensionValue};

const SOURCE: &str = include_str!("../../../examples/book/spectral/inharmonic-breath.neu");

fn scheduled_study() -> neume_dsl::Schedule {
    let program = parse(SOURCE).expect("spectral tutorial source parses");
    let root = neume_standard::standard().expect("bundled composition root builds");
    let expanded =
        elaborate(&program, root.packages()).expect("spectral tutorial source elaborates");
    assert!(
        expanded
            .canonical()
            .contains("neume.spectral.transform.with_retuning")
    );
    assert!(
        expanded
            .canonical()
            .contains("neume.spectral.realizer.midi_approximation")
    );
    assert!(
        !denote(&program)
            .expect("spectral tutorial denotes")
            .vertices
            .is_empty()
    );
    let formatted = unparse(&program);
    assert_eq!(
        formatted,
        unparse(&parse(&formatted).expect("canonical spectral source reparses"))
    );
    root.schedule(&program)
        .expect("spectral approximation realizes and schedules")
}

fn collect_markdown(root: &Path, output: &mut String) {
    let mut paths = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_markdown(&path, output);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("md") {
            output.push_str(&std::fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn spectral_tutorial_source_runs_through_every_public_surface() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut markdown = String::new();
    collect_markdown(
        &workspace.join("book/src/tutorials/14-spectral"),
        &mut markdown,
    );
    for reference in [
        "examples/book/spectral/01-two-partials.neu",
        "examples/book/spectral/02-retune-one-partial.neu",
        "examples/book/spectral/03-fixed-midi.neu",
        "examples/book/spectral/inharmonic-breath.neu",
    ] {
        assert!(
            markdown.contains(reference),
            "tutorial does not reference `{reference}`"
        );
    }

    let schedule = scheduled_study();
    assert_eq!(schedule.materializations.len(), 1);
    assert_eq!(
        schedule.voices["inharmonic_breath"]
            .events()
            .iter()
            .map(MidiEvent::pitch)
            .collect::<Vec<_>>(),
        [45, 47, 49, 51, 52, 55]
    );
    let result = schedule.materializations["rendered"].segments()[0]
        .plan()
        .realization();
    assert_eq!(result.traces().len(), 6);
    assert_eq!(result.correspondence().branches().len(), 6);
    let inspection = neume_cli::inspect::render_provenance(
        result,
        None,
        neume_cli::inspect::InspectDetail::Expanded,
    )
    .expect("spectral provenance inspects");
    for evidence in [
        "frequency_ratio",
        "amplitude_ratio",
        "midi_12edo_approximation",
        "nearest_twelve_edo_semitone",
        "signed_error_millicents",
    ] {
        assert!(
            inspection.contains(evidence),
            "spectral inspection omitted `{evidence}`:\n{inspection}"
        );
    }

    let ratio_key = ExtensionKey::new("frequency_ratio").unwrap();
    let voice_key = ExtensionKey::new("voice").unwrap();
    let numerator_key = ExtensionKey::new("numerator").unwrap();
    let denominator_key = ExtensionKey::new("denominator").unwrap();
    let mut exact_ratios = result
        .concrete()
        .entities()
        .map(|entity| {
            let ExtensionValue::Count(voice) =
                entity.payload().get(&voice_key).expect("voice exists")
            else {
                panic!("voice must remain an exact count");
            };
            let ExtensionValue::Record(ratio) =
                entity.payload().get(&ratio_key).expect("ratio exists")
            else {
                panic!("frequency ratio must remain an exact record");
            };
            let ExtensionValue::Count(numerator) = ratio.get(&numerator_key).unwrap() else {
                panic!("numerator must remain exact");
            };
            let ExtensionValue::Count(denominator) = ratio.get(&denominator_key).unwrap() else {
                panic!("denominator must remain exact");
            };
            (*voice, (*numerator, *denominator))
        })
        .collect::<Vec<_>>();
    exact_ratios.sort_by_key(|(voice, _)| *voice);
    let exact_ratios = exact_ratios
        .into_iter()
        .map(|(_, ratio)| ratio)
        .collect::<Vec<_>>();
    assert_eq!(
        exact_ratios,
        [(1, 1), (9, 8), (5, 4), (11, 8), (3, 2), (7, 4)]
    );

    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "inharmonic-breath",
    );
    let directory = tempfile::tempdir().unwrap();
    let midi = directory.path().join("inharmonic-breath.mid");
    write_midi(
        &pattern,
        &midi,
        60.0,
        480,
        "inharmonic-breath",
        &[],
        Some(5_760),
    )
    .unwrap();
    assert!(midi.metadata().unwrap().len() > 80);
}

#[test]
#[ignore = "writes the tutorial MIDI artifact on explicit request"]
fn write_spectral_tutorial_midi() {
    let schedule = scheduled_study();
    let pattern = Pattern::from_events(
        schedule
            .voices
            .values()
            .flat_map(|voice| voice.events().iter().copied()),
        "inharmonic-breath",
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/book/inharmonic-breath.mid");
    std::fs::create_dir_all(output.parent().unwrap()).unwrap();
    write_midi(
        &pattern,
        &output,
        60.0,
        480,
        "inharmonic-breath",
        &[],
        Some(5_760),
    )
    .unwrap();
    println!("{}", output.display());
}
