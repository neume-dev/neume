#![allow(missing_docs)]

use std::collections::BTreeMap;

use neume_package::{
    ComponentKind, ComponentRequest, PackageId, PackageRegistry, PackageValue, RegistryId,
    StableKey,
};
use neume_tonal::{
    AlteredDegree, AnalysisSubject, AnalyzedSonority, ArpeggioMotion, BassMotion, ChordExtension,
    ChordSymbol, ContextualAnalysis, DegreeAlteration, DegreeNumber, Doubling, ExtensionLevel,
    HarmonicFunction, KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion,
    SeventhQuality, SpelledPitchClass, Suspension, TONAL_KEYBOARD_PLAN_COMPONENT,
    TONAL_KEYBOARD_VOICING_CAPABILITY, TONAL_PLR_CAPABILITY, TONAL_PLR_COMPONENT,
    TONAL_WALKING_BASS_CAPABILITY, TONAL_WALKING_BASS_PLAN_COMPONENT, TonalChord, TonalContext,
    TonalError, TonalMode, TonalSonority, TopLine, TriadQuality, VoicingInversion, VoicingTexture,
    decode_keyboard_voicing_plan, decode_sonority_value, decode_tonal_figuration_plan,
    encode_keyboard_voicing_plan, encode_sonority_value, tonal_package_definition,
};

fn pitch(value: &str) -> SpelledPitchClass {
    value.parse().expect("test pitch spelling is valid")
}

fn degree(value: u8) -> DegreeNumber {
    DegreeNumber::new(value).expect("test degree is valid")
}

fn altered(value: u8, alteration: DegreeAlteration) -> AlteredDegree {
    AlteredDegree::new(degree(value), alteration)
}

fn key(value: &str) -> StableKey {
    StableKey::new(value).expect("test key is valid")
}

fn chord(value: &str) -> TonalChord {
    match ChordSymbol::parse(value)
        .expect("test chord parses")
        .into_sonority()
    {
        TonalSonority::Chord(chord) => chord,
        TonalSonority::Polychord(_) => panic!("test helper expects one chord"),
    }
}

#[test]
fn enharmonic_structure_remains_distinct_from_pitch_class_realization() {
    let sharp = TonalChord::new(pitch("C#"), TriadQuality::Major);
    let flat = TonalChord::new(pitch("Db"), TriadQuality::Major);

    assert_ne!(sharp, flat);
    assert_eq!(sharp.root().to_string(), "C#");
    assert_eq!(flat.root().to_string(), "Db");
    assert_eq!(sharp.realize(), flat.realize());
}

#[test]
fn strict_builder_retains_every_complex_chord_dimension() {
    let chord = TonalChord::builder(pitch("C#"), TriadQuality::Major)
        .extension(ChordExtension::Stacked {
            level: ExtensionLevel::Thirteenth,
            seventh: SeventhQuality::Major,
        })
        .alter(altered(9, DegreeAlteration::Flat))
        .alter(altered(11, DegreeAlteration::Sharp))
        .omit(degree(5))
        .add_tone(AlteredDegree::natural(6).expect("degree is valid"))
        .bass(pitch("E#"))
        .build()
        .expect("complex chord is structurally valid");

    assert_eq!(chord.root(), pitch("C#"));
    assert_eq!(chord.bass(), Some(pitch("E#")));
    assert_eq!(chord.alterations().count(), 2);
    assert_eq!(chord.omissions().collect::<Vec<_>>(), [degree(5)]);
    assert_eq!(chord.added_tones().count(), 1);
    assert!(
        chord
            .degrees()
            .contains(&altered(11, DegreeAlteration::Sharp))
    );
    assert!(
        !chord
            .degrees()
            .iter()
            .any(|tone| tone.number() == degree(5))
    );
}

#[test]
fn strict_builder_rejects_semantically_conflicting_modifiers() {
    let error = TonalChord::builder(pitch("D"), TriadQuality::Major)
        .suspend(Suspension::Fourth)
        .add_tone(AlteredDegree::natural(3).expect("degree is valid"))
        .build()
        .expect_err("a suspension cannot coexist with an explicit third");
    assert_eq!(error, TonalError::SuspensionThirdConflict);

    let error = TonalChord::builder(pitch("G"), TriadQuality::Power)
        .extension(ChordExtension::Stacked {
            level: ExtensionLevel::Seventh,
            seventh: SeventhQuality::Minor,
        })
        .build()
        .expect_err("a power chord cannot imply tertian extensions");
    assert!(matches!(error, TonalError::IncompatibleExtension { .. }));
}

#[test]
fn complex_notation_round_trips_through_one_canonical_form() {
    let cases = [
        "C#maj13(b9,#11,no5,add6)/E#",
        "BbminMaj9(add13,no5)/Db",
        "F7sus4(b9,#9,add13)/A",
        "Ghdim11(b9,no5)/Bb",
        "Cmaj7|Dmin7",
    ];

    for source in cases {
        let parsed = ChordSymbol::parse(source).expect("accepted source symbol parses");
        let canonical = parsed.emit();
        let reparsed =
            ChordSymbol::parse(&canonical).expect("canonical emitted symbol parses again");
        assert_eq!(parsed, reparsed, "{source} emitted as {canonical}");
        assert_eq!(reparsed.emit(), canonical);
    }

    assert_eq!(
        ChordSymbol::parse("Cmaj7|Dmin7")
            .expect("polychord parses")
            .emit(),
        "Cmaj7|Dm7"
    );
}

#[test]
fn polychord_realization_preserves_layer_identity() {
    let symbol = ChordSymbol::parse("Cmaj7|Dmin7/F").expect("polychord parses");
    let realization = symbol.sonority().realize();

    assert_eq!(realization.layers.len(), 2);
    assert_eq!(realization.layers[0].root, 0);
    assert_eq!(realization.layers[1].root, 2);
    assert_eq!(realization.bass, Some(5));
    assert!(
        realization
            .pitch_classes()
            .is_superset(&[0, 2, 4, 5, 7, 9, 11].into())
    );
}

#[test]
fn one_sonority_can_retain_multiple_contextual_analyses() {
    let sonority = TonalChord::new(pitch("C"), TriadQuality::Major).into();
    let tonic = ContextualAnalysis::new(
        AnalysisSubject::Whole,
        TonalContext::new(pitch("C"), TonalMode::Major),
        AlteredDegree::natural(1).expect("degree is valid"),
        HarmonicFunction::Tonic,
    )
    .expect("tonic analysis is valid");
    let dominant = ContextualAnalysis::new(
        AnalysisSubject::Whole,
        TonalContext::new(pitch("F"), TonalMode::Major),
        AlteredDegree::natural(5).expect("degree is valid"),
        HarmonicFunction::Dominant,
    )
    .expect("dominant analysis is valid");

    let analyzed = AnalyzedSonority::new(sonority, vec![tonic, dominant])
        .expect("both contextual readings are retained");
    assert_eq!(analyzed.analyses().len(), 2);
    assert_eq!(
        analyzed
            .analyses()
            .iter()
            .map(ContextualAnalysis::function)
            .collect::<Vec<_>>(),
        [HarmonicFunction::Tonic, HarmonicFunction::Dominant]
    );
}

#[test]
fn theory_neutral_package_values_round_trip_structural_sonorities() {
    let sonority = ChordSymbol::parse("F7sus4(b9,#9,add13)/A")
        .expect("symbol parses")
        .into_sonority();
    let encoded = encode_sonority_value(&sonority);
    let decoded = decode_sonority_value(&encoded).expect("structural package value decodes");

    assert_eq!(decoded, sonority);
    assert!(decode_sonority_value(&PackageValue::Unit).is_err());
}

#[test]
fn keyboard_plan_codec_round_trips_every_nondefault_decision_exactly() {
    let spec = KeyboardVoicingSpec {
        texture: VoicingTexture::Drop3,
        range: MidiRange::new(37, 101).expect("range is valid"),
        voices: 5,
        inversion: VoicingInversion::Degree(degree(3)),
        doubling: Doubling::Top,
        hold_common_tones: false,
        top_line: Some(TopLine::PitchClass(pitch("F#"))),
        bass_motion: BassMotion::Fifth,
        arpeggio: ArpeggioMotion::OutsideIn,
        phrase: PhraseMotion::Strum { step_ticks: 41 },
        voice_leading_weight: u64::MAX,
        common_tone_weight: 17,
    };
    let plan = KeyboardVoicingPlan::new(vec![chord("Dm9"), chord("G13"), chord("Cmaj9")], spec)
        .expect("plan is valid")
        .with_maximum_candidates(37)
        .expect("candidate bound is valid");

    let encoded = encode_keyboard_voicing_plan(&plan);
    let decoded = decode_keyboard_voicing_plan(&encoded).expect("encoded plan decodes");

    assert_eq!(decoded, plan);
    assert_eq!(encode_keyboard_voicing_plan(&decoded), encoded);
}

#[test]
fn keyboard_plan_codec_rejects_missing_fields_and_invalid_payloads() {
    let plan = KeyboardVoicingPlan::new(
        vec![chord("C")],
        KeyboardVoicingSpec::close(MidiRange::new(48, 84).expect("range is valid")),
    )
    .expect("plan is valid");
    let PackageValue::Record(mut missing) = encode_keyboard_voicing_plan(&plan) else {
        panic!("plan encoding is a record");
    };
    missing.remove(&key("phrase"));
    assert!(decode_keyboard_voicing_plan(&PackageValue::Record(missing)).is_err());

    let PackageValue::Record(mut invalid) = encode_keyboard_voicing_plan(&plan) else {
        panic!("plan encoding is a record");
    };
    invalid.insert(key("voices"), PackageValue::Integer(1));
    assert!(decode_keyboard_voicing_plan(&PackageValue::Record(invalid)).is_err());
    assert!(decode_keyboard_voicing_plan(&PackageValue::Unit).is_err());
}

#[test]
fn package_registers_and_dispatches_without_a_central_match() {
    let mut registry =
        PackageRegistry::new(RegistryId::new("test.neume.tonal").expect("registry id is valid"));
    let snapshot = registry
        .register(tonal_package_definition().expect("definition builds"))
        .expect("tonal package registers");

    let package_id = PackageId::new("org.neume.tonal.western").expect("package id is valid");
    let contract = snapshot
        .package(&package_id)
        .expect("contract is installed");
    assert_eq!(contract.provenance.sources.len(), 8);
    assert_eq!(contract.modeling_limits.len(), 8);
    let plr_contract = contract
        .typed_transforms
        .iter()
        .find(|component| component.key.as_str() == TONAL_PLR_COMPONENT)
        .expect("typed PLR contract is installed");
    assert_eq!(plr_contract.kind, ComponentKind::TypedTransform);
    assert!(
        plr_contract
            .provides
            .iter()
            .any(|capability| capability.as_str() == TONAL_PLR_CAPABILITY)
    );
    let keyboard_contract = contract
        .constructors
        .iter()
        .find(|component| component.key.as_str() == TONAL_KEYBOARD_PLAN_COMPONENT)
        .expect("keyboard plan constructor is installed");
    assert_eq!(keyboard_contract.kind, ComponentKind::Constructor);
    assert!(
        keyboard_contract
            .provides
            .iter()
            .any(|capability| capability.as_str() == TONAL_KEYBOARD_VOICING_CAPABILITY)
    );
    let walking_contract = contract
        .constructors
        .iter()
        .find(|component| component.key.as_str() == TONAL_WALKING_BASS_PLAN_COMPONENT)
        .expect("walking-bass plan constructor is installed");
    assert_eq!(walking_contract.kind, ComponentKind::Constructor);
    assert!(
        walking_contract
            .provides
            .iter()
            .any(|capability| capability.as_str() == TONAL_WALKING_BASS_CAPABILITY)
    );

    let parsed = snapshot
        .invoke(
            &key("neume.tonal.notation.parse"),
            &ComponentRequest::new(PackageValue::Text("C#maj13(b9,#11,no5,add6)/E#".to_owned())),
        )
        .expect("notation component parses");
    let emitted = snapshot
        .invoke(
            &key("neume.tonal.notation.emit"),
            &ComponentRequest::new(parsed.clone()),
        )
        .expect("notation component emits");
    assert_eq!(
        emitted,
        PackageValue::Text("C#maj13(b9,#11,no5,add6)/E#".to_owned())
    );
    assert!(matches!(
        snapshot
            .invoke(
                &key("neume.tonal.realizer.pitch_classes"),
                &ComponentRequest::new(parsed.clone()),
            )
            .expect("realizer runs"),
        PackageValue::Record(_)
    ));

    let c_major = snapshot
        .invoke(
            &key("neume.tonal.notation.parse"),
            &ComponentRequest::new(PackageValue::Text("C".to_owned())),
        )
        .expect("C major parses");
    let plr_parameters = BTreeMap::from([
        (key("generator"), PackageValue::Text("parallel".to_owned())),
        (key("spelling"), PackageValue::Text("flats".to_owned())),
    ]);
    let c_minor = snapshot
        .invoke(
            &key(TONAL_PLR_COMPONENT),
            &ComponentRequest::new(c_major.clone()).with_parameters(plr_parameters.clone()),
        )
        .expect("registered PLR transform invokes");
    assert_eq!(
        ChordSymbol::new(decode_sonority_value(&c_minor).expect("PLR result decodes")).emit(),
        "Cm"
    );
    let c_major_again = snapshot
        .invoke(
            &key(TONAL_PLR_COMPONENT),
            &ComponentRequest::new(c_minor).with_parameters(plr_parameters),
        )
        .expect("P is invokable twice");
    assert_eq!(
        c_major_again, c_major,
        "the package adapter preserves the PLR P involution law"
    );

    let progression = ["Dm7", "G7", "Cmaj7"]
        .into_iter()
        .map(|symbol| {
            snapshot
                .invoke(
                    &key("neume.tonal.notation.parse"),
                    &ComponentRequest::new(PackageValue::Text(symbol.to_owned())),
                )
                .expect("progression symbol parses")
        })
        .collect();
    let keyboard_parameters = BTreeMap::from([
        (key("low"), PackageValue::Integer(48)),
        (key("high"), PackageValue::Integer(84)),
        (key("texture"), PackageValue::Text("drop2".to_owned())),
        (key("voices"), PackageValue::Integer(4)),
        (key("hold_common_tones"), PackageValue::Bool(true)),
        (key("maximum_candidates"), PackageValue::Integer(24)),
    ]);
    let encoded_plan = snapshot
        .invoke(
            &key(TONAL_KEYBOARD_PLAN_COMPONENT),
            &ComponentRequest::new(PackageValue::List(progression))
                .with_parameters(keyboard_parameters),
        )
        .expect("keyboard plan constructor invokes");
    let plan = decode_keyboard_voicing_plan(&encoded_plan).expect("constructed plan decodes");
    assert_eq!(plan.progression().len(), 3);
    assert_eq!(plan.spec().texture, VoicingTexture::Drop2);
    assert_eq!(plan.maximum_candidates(), 24);
    let walking_parameters = BTreeMap::from([
        (key("low"), PackageValue::Integer(36)),
        (key("high"), PackageValue::Integer(60)),
        (key("accent"), PackageValue::Integer(101)),
        (key("main"), PackageValue::Integer(89)),
        (key("ghost"), PackageValue::Integer(61)),
    ]);
    let walking_progression = ["Dm7", "G7", "Cmaj7"]
        .into_iter()
        .map(|symbol| {
            snapshot
                .invoke(
                    &key("neume.tonal.notation.parse"),
                    &ComponentRequest::new(PackageValue::Text(symbol.to_owned())),
                )
                .expect("walking progression symbol parses")
        })
        .collect();
    let walking_value = snapshot
        .invoke(
            &key(TONAL_WALKING_BASS_PLAN_COMPONENT),
            &ComponentRequest::new(PackageValue::List(walking_progression))
                .with_parameters(walking_parameters),
        )
        .expect("walking-bass plan constructor invokes");
    let walking = decode_tonal_figuration_plan(&walking_value).expect("walking-bass plan decodes");
    assert_eq!(walking.harmony().progression().len(), 3);
    assert_eq!(
        walking.harmony().spec().range,
        MidiRange::new(36, 60).unwrap()
    );
    assert_eq!(walking.cell_name(), "walking_4");
    assert_eq!(walking.cell().grid, 16);
    assert_eq!(walking.cell().steps.len(), 4);
    assert_eq!(walking.velocities().accent, 101);
    assert_eq!(walking.velocities().main, 89);
    assert_eq!(walking.velocities().ghost, 61);
    assert!(
        snapshot
            .invoke(
                &key(TONAL_KEYBOARD_PLAN_COMPONENT),
                &ComponentRequest::new(PackageValue::List(Vec::new())),
            )
            .is_err(),
        "empty progressions fail at the package invocation boundary"
    );
    assert!(
        snapshot
            .invoke(
                &key(TONAL_PLR_COMPONENT),
                &ComponentRequest::new(c_major).with_parameters(BTreeMap::from([(
                    key("generator"),
                    PackageValue::Text("parallel".to_owned()),
                )])),
            )
            .is_err(),
        "PLR invocation requires an explicit enharmonic policy"
    );

    let parameters = BTreeMap::from([
        (key("tonic"), PackageValue::Text("C#".to_owned())),
        (key("mode"), PackageValue::Text("major".to_owned())),
        (key("degree"), PackageValue::Integer(1)),
        (key("function"), PackageValue::Text("tonic".to_owned())),
    ]);
    assert!(matches!(
        snapshot
            .invoke(
                &key("neume.tonal.analysis.contextual"),
                &ComponentRequest::new(parsed).with_parameters(parameters),
            )
            .expect("explicit contextual analysis runs"),
        PackageValue::Record(_)
    ));

    assert_eq!(
        snapshot
            .invoke(
                &key("neume.tonal.diagnostic.diagnose_chord_symbol"),
                &ComponentRequest::new(PackageValue::Text("H13".to_owned())),
            )
            .expect("diagnostic component handles malformed notation"),
        {
            let result = snapshot
                .invoke(
                    &key("neume.tonal.diagnostic.diagnose_chord_symbol"),
                    &ComponentRequest::new(PackageValue::Text("H13".to_owned())),
                )
                .expect("diagnostic is deterministic");
            assert!(matches!(result, PackageValue::Record(_)));
            result
        }
    );

    let projection = snapshot.projection();
    assert_eq!(projection.packages.len(), 1);
    assert_eq!(projection.packages[0].id, "org.neume.tonal.western");
    assert_eq!(projection.packages[0].components.len(), 9);
}

#[test]
fn analysis_rejects_a_root_that_does_not_fit_the_declared_context() {
    let sonority: TonalSonority = TonalChord::new(pitch("C#"), TriadQuality::Major).into();
    let wrong = ContextualAnalysis::new(
        AnalysisSubject::Whole,
        TonalContext::new(pitch("C"), TonalMode::Major),
        AlteredDegree::natural(1).expect("degree is valid"),
        HarmonicFunction::Tonic,
    )
    .expect("analysis structure itself is valid");

    assert_eq!(
        AnalyzedSonority::new(sonority, vec![wrong]),
        Err(TonalError::AnalysisRootMismatch)
    );
}
