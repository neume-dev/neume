//! Law certification for editable tonal projections.

use std::sync::Arc;

use neume_tonal::{
    AlteredDegree, ChordSymbolOptic, ChordSymbolProjection, EnharmonicPreference,
    KeyboardVoicingSpec, MidiRange, SpelledPitchClass, TonalChord, TonalContext, TonalMode,
    TonalMorphism, TonalTransformPath, TonalViewComplement, TonalViewDocument, TriadQuality,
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
