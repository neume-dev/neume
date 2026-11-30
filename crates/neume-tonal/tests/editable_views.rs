//! Law certification for editable tonal projections.

use std::sync::Arc;

use neume_tonal::{
    AlteredDegree, ChordSymbol, ChordSymbolOptic, ChordSymbolProjection, DegreeAlteration,
    DegreeNumber, EnharmonicPreference, KeyboardVoicingSpec, MidiRange, NashvilleNumberOptic,
    NashvilleNumberProjection, ProjectionFidelity, RomanNumeralOptic, RomanNumeralProjection,
    SpelledPitchClass, TonalChord, TonalChordShape, TonalContext, TonalMode, TonalMorphism,
    TonalSonority, TonalTransformPath, TonalViewComplement, TonalViewDocument, TonalViewError,
    TriadQuality,
};
use neume_transform::FocusRegistry;

fn chord(symbol: &str, quality: TriadQuality) -> TonalChord {
    TonalChord::new(
        symbol
            .parse::<SpelledPitchClass>()
            .expect("test spelling is valid"),
        quality,
    )
}

fn parsed_chord(symbol: &str) -> TonalChord {
    match ChordSymbol::parse(symbol)
        .expect("test chord symbol is valid")
        .into_sonority()
    {
        TonalSonority::Chord(chord) => chord,
        TonalSonority::Polychord(_) => panic!("test symbol is one chord"),
    }
}

fn degree(number: u8, alteration: DegreeAlteration) -> AlteredDegree {
    AlteredDegree::new(
        DegreeNumber::new(number).expect("test degree is valid"),
        alteration,
    )
}

fn document(
    chord: TonalChord,
    context: TonalContext,
    spelling: EnharmonicPreference,
    derivation: Option<TonalTransformPath>,
) -> TonalViewDocument {
    TonalViewDocument::new(
        chord,
        TonalViewComplement::new(
            context,
            spelling,
            KeyboardVoicingSpec::close(MidiRange::new(43, 88).expect("range is valid")),
            derivation,
        ),
    )
}

fn relative_subjects() -> [TonalViewDocument; 2] {
    [
        document(
            parsed_chord("Dm7(add9)/A"),
            TonalContext::new(
                "C".parse::<SpelledPitchClass>().expect("spelling is valid"),
                TonalMode::Major,
            ),
            EnharmonicPreference::Sharps,
            None,
        ),
        document(
            parsed_chord("Eb7(b9,no5)/Bb"),
            TonalContext::new(
                "Db".parse::<SpelledPitchClass>()
                    .expect("spelling is valid"),
                TonalMode::Major,
            ),
            EnharmonicPreference::Flats,
            None,
        ),
    ]
}

fn relative_shapes() -> [TonalChordShape; 2] {
    [
        TonalChordShape::from_chord(&parsed_chord("G7(b9)")),
        TonalChordShape::from_chord(&parsed_chord("Dbmaj7(add9)")),
    ]
}

#[test]
fn chord_symbol_view_is_bounded_law_certified_and_preserves_all_complements() {
    let c_major = chord("C", TriadQuality::Major);
    let derivation = TonalTransformPath::evaluate(
        c_major.clone(),
        [TonalMorphism::Inversion {
            bass_degree: AlteredDegree::natural(3).expect("degree is valid"),
        }],
    )
    .expect("inversion path is valid");
    let subjects = [
        document(
            c_major,
            TonalContext::new(
                "C".parse::<SpelledPitchClass>().expect("spelling is valid"),
                TonalMode::Major,
            ),
            EnharmonicPreference::Sharps,
            Some(derivation),
        ),
        document(
            chord("Eb", TriadQuality::Minor),
            TonalContext::new(
                "Bb".parse::<SpelledPitchClass>()
                    .expect("spelling is valid"),
                TonalMode::Dorian,
            ),
            EnharmonicPreference::Flats,
            None,
        ),
    ];
    let replacements = [
        ChordSymbolProjection::new(chord("F#", TriadQuality::Major)),
        ChordSymbolProjection::new(chord("Ab", TriadQuality::Minor)),
        ChordSymbolProjection::new(chord("B", TriadQuality::Diminished)),
    ];

    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(Arc::new(ChordSymbolOptic::new()), &subjects, &replacements)
        .expect("bounded GetPut, PutGet, PutPut, and complement laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 3);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("supported symbol edit succeeds");
            assert_eq!(edited.complement(), subject.complement());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("edited focus remains readable"),
                *replacement
            );
        }
    }
}

#[test]
fn roman_numeral_view_certifies_complete_relative_edits() {
    let subjects = relative_subjects();
    let [dominant, major_seventh] = relative_shapes();
    let replacements = [
        RomanNumeralProjection::new(
            degree(5, DegreeAlteration::Natural),
            dominant,
            Some(degree(7, DegreeAlteration::Natural)),
        )
        .expect("relative focus is valid"),
        RomanNumeralProjection::new(degree(2, DegreeAlteration::Flat), major_seventh, None)
            .expect("relative focus is valid"),
    ];
    assert_eq!(replacements[0].emit(), "V7(b9)/7");
    assert_eq!(replacements[1].emit(), "bIImaj7(add9)");

    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(Arc::new(RomanNumeralOptic::new()), &subjects, &replacements)
        .expect("bounded Roman GetPut, PutGet, PutPut, and complement laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 2);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("supported Roman edit succeeds");
            assert_eq!(edited.complement(), subject.complement());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("edited Roman focus remains readable"),
                *replacement
            );
        }
    }
}

#[test]
fn nashville_number_view_certifies_complete_relative_edits() {
    let subjects = relative_subjects();
    let [dominant, major_seventh] = relative_shapes();
    let replacements = [
        NashvilleNumberProjection::new(
            degree(5, DegreeAlteration::Natural),
            dominant,
            Some(degree(7, DegreeAlteration::Natural)),
        )
        .expect("relative focus is valid"),
        NashvilleNumberProjection::new(degree(2, DegreeAlteration::Flat), major_seventh, None)
            .expect("relative focus is valid"),
    ];
    assert_eq!(replacements[0].emit(), "57(b9)/7");
    assert_eq!(replacements[1].emit(), "b2maj7(add9)");

    let mut registry = FocusRegistry::new();
    let registration = registry
        .certify_and_register(
            Arc::new(NashvilleNumberOptic::new()),
            &subjects,
            &replacements,
        )
        .expect("bounded Nashville GetPut, PutGet, PutPut, and complement laws hold");

    assert_eq!(registration.certificate().checked_subjects(), 2);
    assert_eq!(registration.certificate().checked_replacements(), 2);
    for subject in subjects {
        for replacement in &replacements {
            let edited = registry
                .replace(&registration, &subject, replacement.clone())
                .expect("supported Nashville edit succeeds");
            assert_eq!(edited.complement(), subject.complement());
            assert_eq!(
                registry
                    .get(&registration, &edited)
                    .expect("edited Nashville focus remains readable"),
                *replacement
            );
        }
    }
}

#[test]
fn lossy_relative_summaries_are_labeled_and_reject_write_back() {
    let subject = relative_subjects()
        .into_iter()
        .next()
        .expect("subject exists");
    let roman = RomanNumeralOptic::new()
        .lossy_summary(&subject)
        .expect("summary can inspect subject");
    let nashville = NashvilleNumberOptic::new()
        .lossy_summary(&subject)
        .expect("summary can inspect subject");

    assert_eq!(roman.label(), "ii");
    assert_eq!(nashville.label(), "2");
    assert_eq!(roman.fidelity(), ProjectionFidelity::LossyReadOnly);
    assert_eq!(nashville.fidelity(), ProjectionFidelity::LossyReadOnly);
    assert_eq!(roman.complement(), subject.complement());
    assert!(roman.reason().contains("omits"));
    assert!(matches!(
        roman.write_back("IV"),
        Err(TonalViewError::ReadOnlyWriteBack {
            projection: "roman_numeral_summary",
            ..
        })
    ));
    assert!(matches!(
        nashville.write_back("4"),
        Err(TonalViewError::ReadOnlyWriteBack {
            projection: "nashville_number_summary",
            ..
        })
    ));
}
