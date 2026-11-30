#![allow(missing_docs)]

use neume_tonal::{
    AlteredDegree, ChordExtension, ChordSymbol, ChromaticInterval, ContextualAnalysis,
    DegreeNumber, Direction, DiscoveryPolicy, EnharmonicPreference, ExtensionLevel, ModulationPath,
    ModulationStep, PlrGenerator, RankingPolicy, SeventhQuality, SpelledPitchClass, TonalChord,
    TonalContext, TonalMode, TonalMorphism, TonalTransformError, TonalTransformPath, TriadQuality,
    apply_tonal_transform, discover_transformations, tonal_transform_descriptors,
};

fn pitch(value: &str) -> SpelledPitchClass {
    value.parse().expect("test pitch is valid")
}

fn degree(value: u8) -> DegreeNumber {
    DegreeNumber::new(value).expect("test degree is valid")
}

fn chord(value: &str) -> TonalChord {
    match ChordSymbol::parse(value)
        .expect("test chord parses")
        .into_sonority()
    {
        neume_tonal::TonalSonority::Chord(chord) => chord,
        neume_tonal::TonalSonority::Polychord(_) => panic!("test helper expects one chord"),
    }
}

#[test]
fn inversion_uses_the_structural_degree_spelling() {
    let source = chord("Cmaj7");
    let step = apply_tonal_transform(
        &source,
        TonalMorphism::Inversion {
            bass_degree: AlteredDegree::natural(3).expect("degree is valid"),
        },
    )
    .expect("third inversion applies");

    assert_eq!(step.target.bass(), Some(pitch("E")));
    assert_eq!(ChordSymbol::from(step.target).emit(), "Cmaj7/E");
    assert_eq!(step.morphism.key(), "neume.tonal.transform.inversion");
    assert!(step.explanation.contains("degree 3"));
}

#[test]
fn functional_and_chromatic_transforms_are_deterministic() {
    let tritone = apply_tonal_transform(
        &chord("G7"),
        TonalMorphism::TritoneSubstitution {
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect("dominant seventh accepts tritone substitution");
    assert_eq!(ChordSymbol::from(tritone.target).emit(), "Db7");

    let secondary = apply_tonal_transform(
        &chord("C"),
        TonalMorphism::SecondaryDominant {
            context: TonalContext::new(pitch("C"), TonalMode::Major),
            target: AlteredDegree::natural(2).expect("degree is valid"),
        },
    )
    .expect("secondary dominant applies");
    assert_eq!(ChordSymbol::from(secondary.target).emit(), "A7");

    let borrowed = apply_tonal_transform(
        &chord("C"),
        TonalMorphism::ModalInterchange {
            tonic: pitch("C"),
            primary_mode: TonalMode::Major,
            borrowed_mode: TonalMode::NaturalMinor,
            degree: degree(4),
            quality: TriadQuality::Minor,
        },
    )
    .expect("modal interchange applies");
    assert_eq!(ChordSymbol::from(borrowed.target).emit(), "Fm");

    let borrowed_mediant = apply_tonal_transform(
        &chord("C"),
        TonalMorphism::ModalInterchange {
            tonic: pitch("C"),
            primary_mode: TonalMode::Major,
            borrowed_mode: TonalMode::NaturalMinor,
            degree: degree(3),
            quality: TriadQuality::Major,
        },
    )
    .expect("borrowed mediant applies");
    assert_eq!(ChordSymbol::from(borrowed_mediant.target).emit(), "Eb");

    let mediant = apply_tonal_transform(
        &chord("C"),
        TonalMorphism::ChromaticMediant {
            direction: Direction::Up,
            interval: ChromaticInterval::MajorThird,
            quality: TriadQuality::Major,
        },
    )
    .expect("chromatic mediant applies");
    assert_eq!(ChordSymbol::from(mediant.target).emit(), "E");
}

#[test]
fn tritone_substitution_rejects_non_dominants() {
    assert_eq!(
        apply_tonal_transform(
            &chord("Gmaj7"),
            TonalMorphism::TritoneSubstitution {
                spelling: EnharmonicPreference::Flats,
            },
        ),
        Err(TonalTransformError::TritoneSubstitutionRequiresDominant)
    );
}

#[test]
fn plr_path_retains_each_exact_groupoid_arrow() {
    let path = TonalTransformPath::evaluate(
        chord("C"),
        [
            TonalMorphism::Plr {
                generator: PlrGenerator::Parallel,
                spelling: EnharmonicPreference::Flats,
            },
            TonalMorphism::Plr {
                generator: PlrGenerator::Relative,
                spelling: EnharmonicPreference::Flats,
            },
        ],
    )
    .expect("composable PLR path evaluates");

    assert_eq!(path.steps().len(), 2);
    assert_eq!(ChordSymbol::from(path.result().clone()).emit(), "Eb");
    for step in path.steps() {
        let arrow = step.plr_arrow.expect("PLR step retains its arrow");
        assert_eq!(
            arrow.src.root,
            step.source.root().pitch_class().value() as u8
        );
        assert_eq!(
            arrow.tgt.root,
            step.target.root().pitch_class().value() as u8
        );
        assert!(step.explanation.contains("law-checked PLR"));
    }
}

#[test]
fn axis_reflection_retains_a_theoretically_specified_operation() {
    let source = chord("C");
    let reflected = apply_tonal_transform(
        &source,
        TonalMorphism::AxisReflection {
            axis_sum: 0,
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect("axis reflection applies to a consonant triad");

    assert_eq!(ChordSymbol::from(reflected.target.clone()).emit(), "Fm");
    let expected = source
        .realize()
        .pitch_classes()
        .into_iter()
        .map(|pitch_class| (12 - pitch_class) % 12)
        .collect();
    assert_eq!(reflected.target.realize().pitch_classes(), expected);
}

#[test]
fn modulation_path_validates_common_chord_pivots() {
    let c_major = TonalContext::new(pitch("C"), TonalMode::Major);
    let g_major = TonalContext::new(pitch("G"), TonalMode::Major);
    let route = ModulationPath::new(
        vec![c_major, g_major],
        vec![ModulationStep {
            from: c_major,
            to: g_major,
            pivot: Some(chord("G")),
            explanation: "reinterpret G as V in C and I in G".to_owned(),
        }],
    )
    .expect("G major is diatonic in both collections");
    assert_eq!(route.contexts(), [c_major, g_major]);
    assert_eq!(route.steps().len(), 1);

    assert_eq!(
        ModulationPath::new(
            vec![c_major, g_major],
            vec![ModulationStep {
                from: c_major,
                to: g_major,
                pivot: Some(chord("Db")),
                explanation: "not a common chord".to_owned(),
            }],
        ),
        Err(TonalTransformError::InvalidPivotChord)
    );
}

#[test]
fn discovery_is_ranked_contextual_relation_output() {
    let source = chord("C");
    let context = TonalContext::new(pitch("C"), TonalMode::Major);
    let compatible = discover_transformations(&source, context, DiscoveryPolicy::Compatible);
    let adventurous = discover_transformations(&source, context, DiscoveryPolicy::Adventurous);

    assert!(!compatible.is_empty());
    assert!(adventurous.len() > compatible.len());
    assert!(compatible.iter().all(|candidate| {
        candidate.context == context
            && candidate.discovery_policy == DiscoveryPolicy::Compatible
            && candidate.ranking_policy == RankingPolicy::CommonTonesThenRootMotion
    }));
    assert!(compatible.windows(2).all(|pair| {
        pair[0].common_tones > pair[1].common_tones
            || pair[0].common_tones == pair[1].common_tones
                && pair[0].root_motion <= pair[1].root_motion
    }));
    assert!(adventurous.iter().any(|candidate| matches!(
        candidate.step.morphism,
        TonalMorphism::AxisReflection { .. }
    )));
}

#[test]
fn extended_chords_are_not_silently_coerced_into_plr_triads() {
    let source = TonalChord::builder(pitch("C"), TriadQuality::Major)
        .extension(ChordExtension::Stacked {
            level: ExtensionLevel::Seventh,
            seventh: SeventhQuality::Major,
        })
        .build()
        .expect("major seventh builds");
    let error = apply_tonal_transform(
        &source,
        TonalMorphism::Plr {
            generator: PlrGenerator::Parallel,
            spelling: EnharmonicPreference::Flats,
        },
    )
    .expect_err("PLR stays scoped to consonant triads");
    assert!(matches!(
        error,
        TonalTransformError::RequiresConsonantTriad { operation: "PLR" }
    ));
}

#[test]
fn analysis_type_remains_separate_from_transform_identity() {
    let analysis = ContextualAnalysis::new(
        neume_tonal::AnalysisSubject::Whole,
        TonalContext::new(pitch("C"), TonalMode::Major),
        AlteredDegree::natural(1).expect("degree is valid"),
        neume_tonal::HarmonicFunction::Tonic,
    )
    .expect("analysis is valid");
    let transform = TonalMorphism::ChromaticMediant {
        direction: Direction::Up,
        interval: ChromaticInterval::MinorThird,
        quality: TriadQuality::Minor,
    };

    assert_eq!(analysis.context().tonic(), pitch("C"));
    assert_eq!(transform.key(), "neume.tonal.transform.chromatic_mediant");
}

#[test]
fn transform_metadata_distinguishes_functions_from_discovery() {
    let descriptors = tonal_transform_descriptors();
    assert_eq!(descriptors.len(), 8);
    assert_eq!(
        descriptors
            .iter()
            .filter(|descriptor| descriptor.kind == neume_tonal::TonalTransformKind::Relational)
            .map(|descriptor| descriptor.key)
            .collect::<Vec<_>>(),
        ["neume.tonal.discovery.related_chords"]
    );
}
