//! Registration contract and theory-neutral runtime adapters.

use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CheckerScope,
    CodecValidationInput, ModelDeclaration, RegistrationValueCodec, ScopedCheckerResult,
    ValueCodecDeclaration, ValueCodecError, certify_model,
};
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    Documentation, ModelingLimit, ObjectSort, PackageContract, PackageDefinition, PackageId,
    PackageValue, PackageVersion, Provenance, SourceReference, StableKey, Vocabulary,
    ready_model_requirement,
};

use crate::{
    Accidental, AlteredDegree, AnalysisSubject, AnalyzedSonority, ChordExtension, ChordSymbol,
    ContextualAnalysis, DegreeAlteration, DegreeNumber, DiatonicLetter, ExtensionLevel,
    HarmonicFunction, PitchClassRealization, Polychord, SeventhQuality, SpelledPitchClass,
    Suspension, TonalChord, TonalContext, TonalError, TonalMode, TonalSonority, TriadQuality,
};

/// Canonical Western tonal package id.
pub const TONAL_PACKAGE_ID: &str = "org.neume.tonal.western";
/// Current package-contract version.
pub const TONAL_PACKAGE_VERSION: PackageVersion = PackageVersion::new(1, 0, 0);

const SORT_TEXT: &str = "neume.tonal.sort.chord_symbol_text";
const SORT_PITCH: &str = "neume.tonal.sort.spelled_pitch_class";
const SORT_DEGREE: &str = "neume.tonal.sort.altered_degree";
const SORT_CHORD: &str = "neume.tonal.sort.chord";
const SORT_SONORITY: &str = "neume.tonal.sort.sonority";
const SORT_ANALYSIS: &str = "neume.tonal.sort.contextual_analysis";
const SORT_REALIZATION: &str = "neume.tonal.sort.pitch_class_realization";
const SORT_DIAGNOSTIC: &str = "neume.tonal.sort.diagnostic";

const CONSTRUCT: &str = "neume.tonal.constructor.chord_symbol";
const PARSE: &str = "neume.tonal.notation.parse";
const EMIT: &str = "neume.tonal.notation.emit";
const ANALYZE: &str = "neume.tonal.analysis.contextual";
const REALIZE: &str = "neume.tonal.realizer.pitch_classes";
const DIAGNOSE: &str = "neume.tonal.diagnostic.chord_symbol";
const CAPABILITY: &str = "neume.tonal.capability.twelve_tet";

/// Package construction or theory-neutral adapter failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TonalPackageError {
    /// A built-in stable key or package id was malformed.
    #[error("invalid built-in package identity: {0}")]
    Identity(String),
    /// The 12-TET model failed control-side certification.
    #[error("Western tonal model certification failed: {0}")]
    Certification(String),
    /// A theory-neutral package value was malformed.
    #[error("malformed Western tonal package value: {0}")]
    Wire(String),
    /// Typed tonal validation failed.
    #[error(transparent)]
    Tonal(#[from] TonalError),
    /// Chord notation failed.
    #[error(transparent)]
    Notation(#[from] crate::NotationError),
}

/// Build the complete structural package contract.
///
/// The model is certified solely to derive the mandatory evidence
/// fingerprint. Use [`tonal_package_definition`] to retain that certificate
/// and install runtime implementations.
pub fn tonal_package_contract() -> Result<PackageContract, TonalPackageError> {
    let ready = certify_twelve_tet()?;
    contract_for(&ready)
}

/// Build the complete package definition with certified evidence and all
/// public component implementations.
pub fn tonal_package_definition() -> Result<PackageDefinition, TonalPackageError> {
    let ready = certify_twelve_tet()?;
    let contract = contract_for(&ready)?;
    Ok(PackageDefinition::new(contract)
        .with_ready_model(ready)
        .with_component(ParseComponent {
            key: key(CONSTRUCT)?,
        })
        .with_component(ParseComponent { key: key(PARSE)? })
        .with_component(EmitComponent)
        .with_component(AnalysisComponent)
        .with_component(RealizeComponent)
        .with_component(DiagnosticComponent))
}

fn contract_for(
    ready: &impl neume_package::RegistryReadyModel,
) -> Result<PackageContract, TonalPackageError> {
    let mut contract = PackageContract::new(
        PackageId::new(TONAL_PACKAGE_ID)
            .map_err(|error| TonalPackageError::Identity(error.to_string()))?,
        TONAL_PACKAGE_VERSION,
        "Spelling-aware Western tonal chord structure and 12-TET realization.",
    );
    contract.vocabulary = Vocabulary {
        object_sorts: [
            (
                SORT_TEXT,
                "Lead-sheet chord-symbol text at the notation boundary.",
            ),
            (
                SORT_PITCH,
                "A–G pitch spelling with natural through double accidental.",
            ),
            (
                SORT_DEGREE,
                "Compound chord degree with a relative chromatic alteration.",
            ),
            (
                SORT_CHORD,
                "Typed root, quality, extension, modifiers, and optional slash bass.",
            ),
            (
                SORT_SONORITY,
                "One tonal chord or an ordered lower/upper polychord.",
            ),
            (
                SORT_ANALYSIS,
                "One or more contextual interpretations retained without collapse.",
            ),
            (
                SORT_REALIZATION,
                "Layered duplicate-free 12-TET pitch-class realization.",
            ),
            (SORT_DIAGNOSTIC, "Stable package diagnostic record."),
        ]
        .into_iter()
        .map(|(name, description)| {
            Ok(ObjectSort {
                key: key(name)?,
                description: description.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, TonalPackageError>>()?,
    };
    contract.constructors.push(component(
        CONSTRUCT,
        ComponentKind::Constructor,
        SORT_TEXT,
        SORT_SONORITY,
        "Construct typed sonority structure from the package notation boundary.",
    )?);
    contract.notation.extend([
        component(
            PARSE,
            ComponentKind::Notation,
            SORT_TEXT,
            SORT_SONORITY,
            "Parse canonical or accepted chord-symbol notation.",
        )?,
        component(
            EMIT,
            ComponentKind::Notation,
            SORT_SONORITY,
            SORT_TEXT,
            "Emit the unique canonical chord symbol.",
        )?,
    ]);
    contract.analyses.push(component(
        ANALYZE,
        ComponentKind::Analysis,
        SORT_SONORITY,
        SORT_ANALYSIS,
        "Validate one explicit tonal-context interpretation.",
    )?);
    contract.realizers.push(component(
        REALIZE,
        ComponentKind::Realizer,
        SORT_SONORITY,
        SORT_REALIZATION,
        "Project spelling-aware structure into layered 12-TET pitch classes.",
    )?);
    contract.diagnostics.push(component(
        DIAGNOSE,
        ComponentKind::Diagnostic,
        SORT_TEXT,
        SORT_DIAGNOSTIC,
        "Return a stable structured notation diagnostic without constructing.",
    )?);
    contract.model_evidence.push(ready_model_requirement(ready));
    contract.provenance = Provenance {
        authors: vec!["The neume contributors".to_owned()],
        attribution: vec![
            "Western common-practice, jazz, and popular lead-sheet vocabularies; no universality is claimed."
                .to_owned(),
        ],
        sources: vec![
            SourceReference {
                key: key("neume.tonal.source.open_music_theory")?,
                citation: "Open Music Theory, “Chord Symbols” (extensions, alterations, added notes, suspensions, and bass notes).".to_owned(),
                locator: Some(
                    "https://viva.pressbooks.pub/openmusictheory/chapter/chord-symbols/"
                        .to_owned(),
                ),
            },
            SourceReference {
                key: key("neume.tonal.source.tymoczko_2006")?,
                citation: "Dmitri Tymoczko, “The Geometry of Musical Chords,” Science 313 (2006), 72–74.".to_owned(),
                locator: Some("https://doi.org/10.1126/science.1126287".to_owned()),
            },
            SourceReference {
                key: key("neume.tonal.source.puget_sound_polychords")?,
                citation: "Music Theory for the 21st-Century Classroom, “Polychords.”"
                    .to_owned(),
                locator: Some(
                    "https://musictheory.pugetsound.edu/mt21c/polychords.html".to_owned(),
                ),
            },
            SourceReference {
                key: key("neume.tonal.source.lewin_1987")?,
                citation: "David Lewin, Generalized Musical Intervals and Transformations (Yale University Press, 1987).".to_owned(),
                locator: Some(
                    "https://yalebooks.yale.edu/book/9780199759945/generalized-musical-intervals-and-transformations/"
                        .to_owned(),
                ),
            },
            SourceReference {
                key: key("neume.tonal.source.cohn_1997")?,
                citation: "Richard Cohn, “Neo-Riemannian Operations, Parsimonious Trichords, and Their Tonnetz Representations,” Journal of Music Theory 41/1 (1997), 1–66.".to_owned(),
                locator: Some("https://doi.org/10.2307/843761".to_owned()),
            },
            SourceReference {
                key: key("neume.tonal.source.hook_2002")?,
                citation: "Julian Hook, “Uniform Triadic Transformations,” Journal of Music Theory 46/1–2 (2002), 57–126.".to_owned(),
                locator: Some("https://doi.org/10.2307/4147678".to_owned()),
            },
            SourceReference {
                key: key("neume.tonal.source.levine_jazz_piano")?,
                citation: "Mark Levine, The Jazz Piano Book (Sher Music, 1989).".to_owned(),
                locator: Some(
                    "https://www.shermusic.com/0961470151.php".to_owned(),
                ),
            },
            SourceReference {
                key: key("neume.tonal.source.degreg_keyboard_harmony")?,
                citation:
                    "Phil DeGreg, Jazz Keyboard Harmony: A Practical Voicing Method for All Musicians (Jamey Aebersold Jazz, 1994)."
                        .to_owned(),
                locator: Some(
                    "https://www.jazzbooks.com/mm5/merchant.mvc?Screen=PROD&Product_code=JKH"
                        .to_owned(),
                ),
            },
        ],
    };
    contract.documentation = Documentation {
        overview: "Spelling-aware structural chords are authored first, then explicitly projected into 12-TET.".to_owned(),
        tutorials: vec![
            "crates/neume-tonal/tests/tonal_package.rs".to_owned(),
            "crates/neume-tonal/tests/tonal_transform.rs".to_owned(),
            "crates/neume-tonal/tests/tonal_registry.rs".to_owned(),
            "crates/neume-tonal/tests/keyboard_voicing.rs".to_owned(),
        ],
        reference: vec![
            "crates/neume-tonal/src/chord.rs".to_owned(),
            "crates/neume-tonal/src/notation.rs".to_owned(),
            "crates/neume-tonal/src/transform.rs".to_owned(),
            "crates/neume-tonal/src/voicing.rs".to_owned(),
        ],
    };
    contract.modeling_limits = vec![
        ModelingLimit {
            key: key("neume.tonal.limit.twelve_tet")?,
            description:
                "Pitch-class realization is specifically 12-tone equal temperament; spelling remains separate."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.notation_conventions")?,
            description:
                "Chord-symbol conventions vary by repertoire and publisher; emission chooses one documented canonical ASCII form."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.no_voicing")?,
            description:
                "Pitch-class realization does not choose register, doubling, instrumentation, or voice leading."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.no_function_inference")?,
            description:
                "Contextual analyses are explicit and plural; the package does not infer a single true harmonic function."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.triadic_transforms")?,
            description:
                "PLR and pitch-class axis reflection are restricted to undecorated major/minor triads; extensions are never silently discarded."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.discovery_policy")?,
            description:
                "Discovery ranks formal relations under a declared policy; it does not claim stylistic, historical, or aesthetic authority."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.keyboard_candidate_bound")?,
            description:
                "Keyboard realization searches a caller-bounded finite candidate set; the selected path is globally optimized only within that declared set."
                    .to_owned(),
        },
        ModelingLimit {
            key: key("neume.tonal.limit.midi_materialization")?,
            description:
                "The bundled keyboard materializer emits 12-TET MIDI notes; the structural voicing plan and realization evidence remain backend-neutral."
                    .to_owned(),
        },
    ];
    Ok(contract)
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: &str,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, TonalPackageError> {
    Ok(ComponentContract::new(key(name)?, kind, summary)
        .with_input_sort(key(input)?)
        .with_output_sort(key(output)?)
        .requiring(vec![key(CAPABILITY)?]))
}

fn key(value: &str) -> Result<StableKey, TonalPackageError> {
    StableKey::new(value).map_err(|error| TonalPackageError::Identity(error.to_string()))
}

#[derive(Clone)]
struct TwelveTetCodec;

impl RegistrationValueCodec for TwelveTetCodec {
    type Value = u8;
    type Wire = i16;

    fn key(&self) -> StableKey {
        StableKey::new("neume.tonal.codec.pitch_class.v1").expect("built-in key is valid")
    }

    fn encode(&self, value: &Self::Value) -> Self::Wire {
        i16::from(*value)
    }

    fn decode(&self, wire: &Self::Wire) -> Result<Self::Value, ValueCodecError> {
        u8::try_from(*wire)
            .ok()
            .filter(|value| *value < 12)
            .ok_or_else(|| {
                ValueCodecError::new(
                    StableKey::new("neume.tonal.codec.pitch_class.out_of_range")
                        .expect("built-in key is valid"),
                    "12-TET pitch class must be in 0..12",
                )
            })
    }
}

struct TwelveTetRegistration {
    codec: TwelveTetCodec,
}

impl CategoricalModelRegistration for TwelveTetRegistration {
    type Codec = TwelveTetCodec;

    fn declaration(&self) -> ModelDeclaration {
        ModelDeclaration::new(
            StableKey::new("neume.theory.twelve_tet").expect("built-in key is valid"),
            StableKey::new("neume.model.western_tonal_pitch_class").expect("built-in key is valid"),
            CarrierStrategy::CompleteFinite { values: 12 },
            ValueCodecDeclaration::new(
                self.codec.key(),
                CheckerScope::new(
                    StableKey::new("neume.tonal.codec.pitch_class.fixtures")
                        .expect("built-in key is valid"),
                    CarrierStrategy::Bounded {
                        description: "all twelve values and two representative malformed wires"
                            .to_owned(),
                        values: 14,
                    },
                    14,
                ),
            ),
        )
        .with_capabilities(vec![CapabilityDeclaration::supported(
            StableKey::new(CAPABILITY).expect("built-in key is valid"),
        )])
    }

    fn value_codec(&self) -> &Self::Codec {
        &self.codec
    }

    fn codec_validation_input(&self) -> CodecValidationInput<u8, i16> {
        CodecValidationInput::new((0_u8..12).collect::<Vec<_>>(), vec![-1, 12])
    }

    fn run_control_checks(&self) -> Vec<ScopedCheckerResult> {
        Vec::new()
    }
}

fn certify_twelve_tet() -> Result<
    neume_cat::registration::CertifiedModelDeclaration<TwelveTetRegistration>,
    TonalPackageError,
> {
    certify_model(TwelveTetRegistration {
        codec: TwelveTetCodec,
    })
    .map_err(|failure| {
        TonalPackageError::Certification(
            failure
                .diagnostics()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
}

struct ParseComponent {
    key: StableKey,
}

impl ComponentImplementation for ParseComponent {
    fn key(&self) -> StableKey {
        self.key.clone()
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let PackageValue::Text(symbol) = &request.input else {
            return Err(component_error("expected chord-symbol text"));
        };
        let symbol =
            ChordSymbol::parse(symbol).map_err(|error| component_error(error.to_string()))?;
        Ok(encode_sonority_value(symbol.sonority()))
    }
}

struct EmitComponent;

impl ComponentImplementation for EmitComponent {
    fn key(&self) -> StableKey {
        StableKey::new(EMIT).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let sonority = decode_sonority_value(&request.input)
            .map_err(|error| component_error(error.to_string()))?;
        Ok(PackageValue::Text(ChordSymbol::new(sonority).emit()))
    }
}

struct RealizeComponent;

impl ComponentImplementation for RealizeComponent {
    fn key(&self) -> StableKey {
        StableKey::new(REALIZE).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let sonority = decode_sonority_value(&request.input)
            .map_err(|error| component_error(error.to_string()))?;
        Ok(encode_realization_value(&sonority.realize()))
    }
}

struct AnalysisComponent;

impl ComponentImplementation for AnalysisComponent {
    fn key(&self) -> StableKey {
        StableKey::new(ANALYZE).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let sonority = decode_sonority_value(&request.input)
            .map_err(|error| component_error(error.to_string()))?;
        let tonic = text_parameter(request, "tonic")?
            .parse::<SpelledPitchClass>()
            .map_err(|error| component_error(error.to_string()))?;
        let mode = parse_mode(text_parameter(request, "mode")?)?;
        let degree = integer_parameter(request, "degree")?;
        let degree = u8::try_from(degree)
            .ok()
            .and_then(|degree| DegreeNumber::new(degree).ok())
            .ok_or_else(|| component_error("analysis degree is outside 1..=7"))?;
        let function = parse_function(text_parameter(request, "function")?)?;
        let analysis = ContextualAnalysis::new(
            AnalysisSubject::Whole,
            TonalContext::new(tonic, mode),
            AlteredDegree::new(degree, DegreeAlteration::Natural),
            function,
        )
        .map_err(|error| component_error(error.to_string()))?;
        let analyzed = AnalyzedSonority::new(sonority, vec![analysis])
            .map_err(|error| component_error(error.to_string()))?;
        Ok(encode_analyzed_value(&analyzed))
    }
}

struct DiagnosticComponent;

impl ComponentImplementation for DiagnosticComponent {
    fn key(&self) -> StableKey {
        StableKey::new(DIAGNOSE).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let PackageValue::Text(symbol) = &request.input else {
            return Err(component_error("expected chord-symbol text"));
        };
        match ChordSymbol::parse(symbol) {
            Ok(_) => Ok(PackageValue::Unit),
            Err(error) => Ok(record([
                (
                    "code",
                    PackageValue::Text("neume.tonal.invalid_chord_symbol".to_owned()),
                ),
                ("message", PackageValue::Text(error.to_string())),
                ("source", PackageValue::Text(symbol.clone())),
            ])),
        }
    }
}

/// Encode a typed sonority into the theory-neutral package value boundary.
#[must_use]
pub fn encode_sonority_value(value: &TonalSonority) -> PackageValue {
    match value {
        TonalSonority::Chord(chord) => variant("neume.tonal.value.chord", encode_chord(chord)),
        TonalSonority::Polychord(polychord) => variant(
            "neume.tonal.value.polychord",
            record([
                ("lower", encode_chord(polychord.lower())),
                ("upper", encode_chord(polychord.upper())),
            ]),
        ),
    }
}

/// Decode a typed sonority from the theory-neutral package value boundary.
pub fn decode_sonority_value(value: &PackageValue) -> Result<TonalSonority, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    match tag {
        "neume.tonal.value.chord" => decode_chord(payload).map(Into::into),
        "neume.tonal.value.polychord" => {
            require_record(payload, &["lower", "upper"])?;
            Ok(Polychord::new(
                decode_chord(field(payload, "lower")?)?,
                decode_chord(field(payload, "upper")?)?,
            )
            .into())
        }
        _ => wire_error(format!("unknown sonority variant `{tag}`")),
    }
}

/// Encode a pitch-class realization into package-neutral records/lists.
#[must_use]
pub fn encode_realization_value(value: &PitchClassRealization) -> PackageValue {
    record([
        (
            "layers",
            PackageValue::List(
                value
                    .layers
                    .iter()
                    .map(|layer| {
                        record([
                            ("root", PackageValue::Integer(i64::from(layer.root))),
                            (
                                "tones",
                                PackageValue::List(
                                    layer
                                        .tones
                                        .iter()
                                        .map(|tone| PackageValue::Integer(i64::from(*tone)))
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "bass",
            value.bass.map_or(PackageValue::Unit, |bass| {
                PackageValue::Integer(i64::from(bass))
            }),
        ),
    ])
}

fn encode_chord(chord: &TonalChord) -> PackageValue {
    record([
        ("root", encode_pitch(chord.root())),
        ("quality", encode_quality(chord.quality())),
        (
            "extension",
            chord
                .extension()
                .map_or(PackageValue::Unit, encode_extension),
        ),
        (
            "alterations",
            PackageValue::List(
                chord
                    .alterations()
                    .map(|(degree, alteration)| {
                        encode_degree(AlteredDegree::new(degree, alteration))
                    })
                    .collect(),
            ),
        ),
        (
            "omissions",
            PackageValue::List(
                chord
                    .omissions()
                    .map(|degree| PackageValue::Integer(i64::from(degree.get())))
                    .collect(),
            ),
        ),
        (
            "added_tones",
            PackageValue::List(chord.added_tones().map(encode_degree).collect()),
        ),
        (
            "suspensions",
            PackageValue::List(
                chord
                    .suspensions()
                    .map(|suspension| PackageValue::Integer(i64::from(suspension.degree())))
                    .collect(),
            ),
        ),
        (
            "bass",
            chord.bass().map_or(PackageValue::Unit, encode_pitch),
        ),
    ])
}

fn decode_chord(value: &PackageValue) -> Result<TonalChord, TonalPackageError> {
    require_record(
        value,
        &[
            "root",
            "quality",
            "extension",
            "alterations",
            "omissions",
            "added_tones",
            "suspensions",
            "bass",
        ],
    )?;
    let mut builder = TonalChord::builder(
        decode_pitch(field(value, "root")?)?,
        decode_quality(field(value, "quality")?)?,
    );
    if !matches!(field(value, "extension")?, PackageValue::Unit) {
        builder = builder.extension(decode_extension(field(value, "extension")?)?);
    }
    for alteration in list(field(value, "alterations")?)? {
        builder = builder.alter(decode_degree(alteration)?);
    }
    for omission in list(field(value, "omissions")?)? {
        builder = builder.omit(decode_degree_number(omission)?);
    }
    for addition in list(field(value, "added_tones")?)? {
        builder = builder.add_tone(decode_degree(addition)?);
    }
    for suspension in list(field(value, "suspensions")?)? {
        builder = builder.suspend(match integer(suspension)? {
            2 => Suspension::Second,
            4 => Suspension::Fourth,
            value => return wire_error(format!("unknown suspension degree `{value}`")),
        });
    }
    if !matches!(field(value, "bass")?, PackageValue::Unit) {
        builder = builder.bass(decode_pitch(field(value, "bass")?)?);
    }
    builder.build().map_err(Into::into)
}

fn encode_pitch(value: SpelledPitchClass) -> PackageValue {
    record([
        (
            "letter",
            PackageValue::Integer(i64::from(value.letter().index())),
        ),
        (
            "accidental",
            PackageValue::Integer(i64::from(value.accidental().semitones())),
        ),
    ])
}

fn decode_pitch(value: &PackageValue) -> Result<SpelledPitchClass, TonalPackageError> {
    require_record(value, &["letter", "accidental"])?;
    let letter = match integer(field(value, "letter")?)? {
        0 => DiatonicLetter::C,
        1 => DiatonicLetter::D,
        2 => DiatonicLetter::E,
        3 => DiatonicLetter::F,
        4 => DiatonicLetter::G,
        5 => DiatonicLetter::A,
        6 => DiatonicLetter::B,
        value => return wire_error(format!("unknown diatonic letter index `{value}`")),
    };
    let accidental_value = integer(field(value, "accidental")?)?;
    let accidental = i8::try_from(accidental_value)
        .ok()
        .and_then(Accidental::from_semitones)
        .ok_or_else(|| {
            TonalPackageError::Wire(format!("unknown accidental `{accidental_value}`"))
        })?;
    Ok(SpelledPitchClass::new(letter, accidental))
}

fn encode_degree(value: AlteredDegree) -> PackageValue {
    record([
        (
            "number",
            PackageValue::Integer(i64::from(value.number().get())),
        ),
        (
            "alteration",
            PackageValue::Integer(i64::from(value.alteration().semitones())),
        ),
    ])
}

fn decode_degree(value: &PackageValue) -> Result<AlteredDegree, TonalPackageError> {
    require_record(value, &["number", "alteration"])?;
    let number = decode_degree_number(field(value, "number")?)?;
    let alteration_value = integer(field(value, "alteration")?)?;
    let alteration = i8::try_from(alteration_value)
        .ok()
        .and_then(DegreeAlteration::from_semitones)
        .ok_or_else(|| {
            TonalPackageError::Wire(format!("unknown degree alteration `{alteration_value}`"))
        })?;
    Ok(AlteredDegree::new(number, alteration))
}

fn decode_degree_number(value: &PackageValue) -> Result<DegreeNumber, TonalPackageError> {
    let value = integer(value)?;
    let value = u8::try_from(value)
        .map_err(|_| TonalPackageError::Wire("degree is outside u8".to_owned()))?;
    DegreeNumber::new(value).map_err(Into::into)
}

fn encode_quality(value: TriadQuality) -> PackageValue {
    variant(
        match value {
            TriadQuality::Major => "neume.tonal.quality.major",
            TriadQuality::Minor => "neume.tonal.quality.minor",
            TriadQuality::Diminished => "neume.tonal.quality.diminished",
            TriadQuality::Augmented => "neume.tonal.quality.augmented",
            TriadQuality::Power => "neume.tonal.quality.power",
        },
        PackageValue::Unit,
    )
}

fn decode_quality(value: &PackageValue) -> Result<TriadQuality, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    if !matches!(payload, PackageValue::Unit) {
        return wire_error("quality payload must be unit".to_owned());
    }
    match tag {
        "neume.tonal.quality.major" => Ok(TriadQuality::Major),
        "neume.tonal.quality.minor" => Ok(TriadQuality::Minor),
        "neume.tonal.quality.diminished" => Ok(TriadQuality::Diminished),
        "neume.tonal.quality.augmented" => Ok(TriadQuality::Augmented),
        "neume.tonal.quality.power" => Ok(TriadQuality::Power),
        _ => wire_error(format!("unknown quality `{tag}`")),
    }
}

fn encode_extension(value: ChordExtension) -> PackageValue {
    match value {
        ChordExtension::Sixth => variant("neume.tonal.extension.sixth", PackageValue::Unit),
        ChordExtension::Stacked { level, seventh } => variant(
            "neume.tonal.extension.stacked",
            record([
                ("level", PackageValue::Integer(i64::from(level.degree()))),
                (
                    "seventh",
                    PackageValue::Integer(match seventh {
                        SeventhQuality::Diminished => -2,
                        SeventhQuality::Minor => -1,
                        SeventhQuality::Major => 0,
                    }),
                ),
            ]),
        ),
    }
}

fn decode_extension(value: &PackageValue) -> Result<ChordExtension, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    match tag {
        "neume.tonal.extension.sixth" if matches!(payload, PackageValue::Unit) => {
            Ok(ChordExtension::Sixth)
        }
        "neume.tonal.extension.stacked" => {
            require_record(payload, &["level", "seventh"])?;
            let level = match integer(field(payload, "level")?)? {
                7 => ExtensionLevel::Seventh,
                9 => ExtensionLevel::Ninth,
                11 => ExtensionLevel::Eleventh,
                13 => ExtensionLevel::Thirteenth,
                value => return wire_error(format!("unknown extension level `{value}`")),
            };
            let seventh = match integer(field(payload, "seventh")?)? {
                -2 => SeventhQuality::Diminished,
                -1 => SeventhQuality::Minor,
                0 => SeventhQuality::Major,
                value => return wire_error(format!("unknown seventh quality `{value}`")),
            };
            Ok(ChordExtension::Stacked { level, seventh })
        }
        _ => wire_error(format!("unknown extension variant `{tag}`")),
    }
}

fn encode_analyzed_value(value: &AnalyzedSonority) -> PackageValue {
    record([
        ("sonority", encode_sonority_value(value.sonority())),
        (
            "analyses",
            PackageValue::List(
                value
                    .analyses()
                    .iter()
                    .map(|analysis| {
                        record([
                            ("tonic", encode_pitch(analysis.context().tonic())),
                            (
                                "mode",
                                PackageValue::Text(format!("{:?}", analysis.context().mode())),
                            ),
                            ("root_degree", encode_degree(analysis.root_degree())),
                            (
                                "function",
                                PackageValue::Text(format!("{:?}", analysis.function())),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

fn parse_mode(value: &str) -> Result<TonalMode, ComponentError> {
    match value {
        "major" => Ok(TonalMode::Major),
        "natural_minor" => Ok(TonalMode::NaturalMinor),
        "harmonic_minor" => Ok(TonalMode::HarmonicMinor),
        "melodic_minor" => Ok(TonalMode::MelodicMinor),
        "dorian" => Ok(TonalMode::Dorian),
        "mixolydian" => Ok(TonalMode::Mixolydian),
        _ => Err(component_error(format!("unknown tonal mode `{value}`"))),
    }
}

fn parse_function(value: &str) -> Result<HarmonicFunction, ComponentError> {
    match value {
        "tonic" => Ok(HarmonicFunction::Tonic),
        "predominant" => Ok(HarmonicFunction::Predominant),
        "dominant" => Ok(HarmonicFunction::Dominant),
        "modal" => Ok(HarmonicFunction::Modal),
        "chromatic" => Ok(HarmonicFunction::Chromatic),
        "ambiguous" => Ok(HarmonicFunction::Ambiguous),
        _ => Err(component_error(format!(
            "unknown harmonic function `{value}`"
        ))),
    }
}

fn text_parameter<'a>(
    request: &'a ComponentRequest,
    name: &str,
) -> Result<&'a str, ComponentError> {
    match request
        .parameters
        .get(&StableKey::new(name).expect("analysis parameter key is valid"))
    {
        Some(PackageValue::Text(value)) => Ok(value),
        _ => Err(component_error(format!(
            "missing text analysis parameter `{name}`"
        ))),
    }
}

fn integer_parameter(request: &ComponentRequest, name: &str) -> Result<i64, ComponentError> {
    match request
        .parameters
        .get(&StableKey::new(name).expect("analysis parameter key is valid"))
    {
        Some(PackageValue::Integer(value)) => Ok(*value),
        _ => Err(component_error(format!(
            "missing integer analysis parameter `{name}`"
        ))),
    }
}

fn record(fields: impl IntoIterator<Item = (&'static str, PackageValue)>) -> PackageValue {
    PackageValue::Record(
        fields
            .into_iter()
            .map(|(name, value)| {
                (
                    StableKey::new(name).expect("built-in record key is valid"),
                    value,
                )
            })
            .collect(),
    )
}

fn variant(tag: &str, value: PackageValue) -> PackageValue {
    PackageValue::Variant {
        tag: StableKey::new(tag).expect("built-in variant tag is valid"),
        value: Box::new(value),
    }
}

fn tagged(value: &PackageValue) -> Result<(&str, &PackageValue), TonalPackageError> {
    match value {
        PackageValue::Variant { tag, value } => Ok((tag.as_str(), value)),
        _ => wire_error("expected tagged package value".to_owned()),
    }
}

fn require_record(value: &PackageValue, expected: &[&str]) -> Result<(), TonalPackageError> {
    let PackageValue::Record(fields) = value else {
        return wire_error("expected package record".to_owned());
    };
    if fields.len() != expected.len()
        || !expected.iter().all(|name| {
            fields.contains_key(&StableKey::new(*name).expect("built-in record key is valid"))
        })
    {
        return wire_error(format!(
            "record must contain exactly {}",
            expected.join(", ")
        ));
    }
    Ok(())
}

fn field<'a>(value: &'a PackageValue, name: &str) -> Result<&'a PackageValue, TonalPackageError> {
    let PackageValue::Record(fields) = value else {
        return wire_error("field lookup requires a record".to_owned());
    };
    fields
        .get(&StableKey::new(name).expect("built-in record key is valid"))
        .ok_or_else(|| TonalPackageError::Wire(format!("missing field `{name}`")))
}

fn list(value: &PackageValue) -> Result<&[PackageValue], TonalPackageError> {
    match value {
        PackageValue::List(values) => Ok(values),
        _ => wire_error("expected package list".to_owned()),
    }
}

fn integer(value: &PackageValue) -> Result<i64, TonalPackageError> {
    match value {
        PackageValue::Integer(value) => Ok(*value),
        _ => wire_error("expected package integer".to_owned()),
    }
}

fn component_error(detail: impl Into<String>) -> ComponentError {
    ComponentError::new(
        StableKey::new("neume.tonal.component.invalid_input").expect("built-in key is valid"),
        detail,
    )
}

fn wire_error<T>(message: impl Into<String>) -> Result<T, TonalPackageError> {
    Err(TonalPackageError::Wire(message.into()))
}
