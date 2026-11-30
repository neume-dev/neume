//! Registration contract and theory-neutral runtime adapters.

use neume_cat::registration::{
    CapabilityDeclaration, CarrierStrategy, CategoricalModelRegistration, CheckerScope,
    CodecValidationInput, ModelDeclaration, RegistrationValueCodec, ScopedCheckerResult,
    ValueCodecDeclaration, ValueCodecError, certify_model,
};
use neume_package::{
    ComponentContract, ComponentError, ComponentImplementation, ComponentKind, ComponentRequest,
    Consultation, CorrectionPolicy, Documentation, MaintainerResponsibility, ModelingLimit,
    ObjectSort, PackageContract, PackageDefinition, PackageId, PackageReview, PackageValue,
    PackageVersion, Provenance, SourceReference, StableKey, TerminologyNote, Vocabulary,
    ready_model_requirement,
};
use neume_pattern_transform::{FigurationCell, VelMap};
use neume_structure::{ModelContextRequirements, ModelRef, PackageRef, TheoryRef};
use neume_transform::{
    TransformDatum, TransformExecutionEnvironment, TransformRegistry, TransformSort,
    TransformSortName, TransformSortRef, TransformValue,
};

use crate::{
    Accidental, AlteredDegree, AnalysisSubject, AnalyzedSonority, ArpeggioMotion, BassMotion,
    ChordExtension, ChordSymbol, ContextualAnalysis, DegreeAlteration, DegreeNumber,
    DiatonicLetter, Doubling, EnharmonicPreference, ExtensionLevel, HarmonicFunction,
    KeyboardVoicingPlan, KeyboardVoicingSpec, MidiRange, PhraseMotion, PitchClassRealization,
    PlrGenerator, Polychord, SeventhQuality, SpelledPitchClass, Suspension, TonalChord,
    TonalContext, TonalError, TonalMode, TonalMorphism, TonalSonority, TonalVoicingError, TopLine,
    TriadQuality, VoicingInversion, VoicingTexture, register_tonal_transform_primitives,
    tonal_transform_term,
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
const SORT_SONORITY_SEQUENCE: &str = "neume.tonal.sort.sonority_sequence";
/// Object-sort key carried by package values produced by
/// [`TONAL_KEYBOARD_PLAN_COMPONENT`].
///
/// Application composition roots use the exact package id, version, and sort
/// triple to discover plans without relying on a source binding convention.
pub const TONAL_KEYBOARD_PLAN_SORT: &str = "neume.tonal.sort.keyboard_voicing_plan";
/// Object-sort key for package-owned harmonic figuration plans.
pub const TONAL_FIGURATION_PLAN_SORT: &str = "neume.tonal.sort.figuration_plan";

const CONSTRUCT: &str = "neume.tonal.constructor.chord_symbol";
/// Typed PLR transform component exported by the tonal package.
pub const TONAL_PLR_COMPONENT: &str = "neume.tonal.transform.plr";
/// High-level keyboard-voicing-plan constructor exported by the tonal package.
pub const TONAL_KEYBOARD_PLAN_COMPONENT: &str = "neume.tonal.constructor.keyboard_voicing_plan";
/// High-level walking-bass-plan constructor exported by the tonal package.
pub const TONAL_WALKING_BASS_PLAN_COMPONENT: &str = "neume.tonal.constructor.walking_bass_plan";
/// Capability supplied by the typed PLR transform component.
pub const TONAL_PLR_CAPABILITY: &str = "neume.tonal.capability.partial_plr_groupoid";
/// Capability supplied by the high-level keyboard-plan component.
pub const TONAL_KEYBOARD_VOICING_CAPABILITY: &str = "neume.tonal.capability.keyboard_voicing";
/// Capability supplied by the walking-bass-plan constructor.
pub const TONAL_WALKING_BASS_CAPABILITY: &str = "neume.tonal.capability.walking_bass";
const PARSE: &str = "neume.tonal.notation.parse";
const EMIT: &str = "neume.tonal.notation.emit";
const ANALYZE: &str = "neume.tonal.analysis.contextual";
const REALIZE: &str = "neume.tonal.realizer.pitch_classes";
const DIAGNOSE: &str = "neume.tonal.diagnostic.diagnose_chord_symbol";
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
        .with_component(KeyboardPlanComponent)
        .with_component(WalkingBassPlanComponent)
        .with_component(ParseComponent { key: key(PARSE)? })
        .with_component(EmitComponent)
        .with_component(PlrComponent)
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
                "A to G pitch spelling with natural through double accidental.",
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
            (
                SORT_SONORITY_SEQUENCE,
                "An ordered finite progression of spelling-aware tonal sonorities.",
            ),
            (
                TONAL_KEYBOARD_PLAN_SORT,
                "A backend-neutral finite keyboard voicing search plan.",
            ),
            (
                TONAL_FIGURATION_PLAN_SORT,
                "A typed harmonic progression paired with a reusable figuration cell.",
            ),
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
    contract.constructors.push(
        component(
            TONAL_KEYBOARD_PLAN_COMPONENT,
            ComponentKind::Constructor,
            SORT_SONORITY_SEQUENCE,
            TONAL_KEYBOARD_PLAN_SORT,
            "Construct one finite high-level keyboard progression and voicing policy.",
        )?
        .providing(vec![key(TONAL_KEYBOARD_VOICING_CAPABILITY)?]),
    );
    contract.constructors.push(
        component(
            TONAL_WALKING_BASS_PLAN_COMPONENT,
            ComponentKind::Constructor,
            SORT_SONORITY_SEQUENCE,
            TONAL_FIGURATION_PLAN_SORT,
            "Construct a low-register walking line through the shared chord-relative figuration engine.",
        )?
        .providing(vec![key(TONAL_WALKING_BASS_CAPABILITY)?]),
    );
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
    contract.typed_transforms.push(
        component(
            TONAL_PLR_COMPONENT,
            ComponentKind::TypedTransform,
            SORT_SONORITY,
            SORT_SONORITY,
            "Apply one law-checked neo-Riemannian P, L, or R transformation.",
        )?
        .providing(vec![key(TONAL_PLR_CAPABILITY)?]),
    );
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
                citation: "Dmitri Tymoczko, “The Geometry of Musical Chords,” Science 313 (2006), 72-74.".to_owned(),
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
                citation: "Richard Cohn, “Neo-Riemannian Operations, Parsimonious Trichords, and Their Tonnetz Representations,” Journal of Music Theory 41/1 (1997), 1-66.".to_owned(),
                locator: Some("https://doi.org/10.2307/843761".to_owned()),
            },
            SourceReference {
                key: key("neume.tonal.source.hook_2002")?,
                citation: "Julian Hook, “Uniform Triadic Transformations,” Journal of Music Theory 46/1-2 (2002), 57-126.".to_owned(),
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
        overview: "Spelling-aware structural chords are authored first, transformed through typed registries, and only then realized under an explicit pitch-class or keyboard plan.".to_owned(),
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
            key: key("neume.tonal.limit.pitch_class_realizer_no_voicing")?,
            description:
                "The pitch-class realizer does not choose register, doubling, instrumentation, or voice leading; those decisions belong to the separate keyboard voicing plan and global realization engine."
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
    contract.review = Some(PackageReview {
        model_scope: "The spelling-aware 12-TET chord, explicit analysis, triadic-transform, and bounded keyboard-realization model declared by this contract.".to_owned(),
        terminology: vec![
            TerminologyNote {
                term: "chord symbol".to_owned(),
                usage: "A package notation for the explicitly documented Western lead-sheet vocabulary, not a universal sonority notation.".to_owned(),
            },
            TerminologyNote {
                term: "PLR".to_owned(),
                usage: "The package's cited neo-Riemannian transformations over undecorated major and minor triads only.".to_owned(),
            },
        ],
        consultation: Consultation::NotRecorded {
            rationale: "No direct practitioner or community consultation is represented by this review. The model is bounded to the cited publications, executable fixtures, and explicit limitations.".to_owned(),
        },
        license: "MIT".to_owned(),
        fixtures: vec![
            "crates/neume-tonal/tests/tonal_package.rs".to_owned(),
            "crates/neume-tonal/tests/tonal_transform.rs".to_owned(),
            "crates/neume-tonal/tests/keyboard_voicing.rs".to_owned(),
        ],
        maintainers: vec![MaintainerResponsibility {
            maintainer: "The Neume maintainers".to_owned(),
            responsibility: "Keep sources, terminology, model scope, limits, and executable witnesses aligned; evaluate corrections; remove the bundled package if responsible maintenance cannot continue.".to_owned(),
        }],
        correction_policy: bundled_correction_policy(),
    });
    Ok(contract)
}

fn bundled_correction_policy() -> CorrectionPolicy {
    CorrectionPolicy {
        route: "SUPPORT.md#where-to-ask".to_owned(),
        correction: "Submit a focused issue or pull request with evidence. Update the contract, documentation, and executable witnesses together after review under PACKAGE_REVIEW.md.".to_owned(),
        removal: "Remove the package from the bundled assembly when material harm, unsupported claims, or lost maintenance make a timely correction insufficient.".to_owned(),
    }
}

fn component(
    name: &str,
    kind: ComponentKind,
    input: &str,
    output: &str,
    summary: &str,
) -> Result<ComponentContract, TonalPackageError> {
    Ok(ComponentContract::new(
        key(name)?,
        kind,
        summary,
        format!(
            "Within the Western tonal model, `{name}` accepts `{input}` and produces `{output}`."
        ),
        format!(
            "Supply spelling-aware tonal material of sort `{input}` that satisfies this component's documented structural restrictions."
        ),
    )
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

struct PlrComponent;

impl ComponentImplementation for PlrComponent {
    fn key(&self) -> StableKey {
        StableKey::new(TONAL_PLR_COMPONENT).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        let source = match decode_sonority_value(&request.input)
            .map_err(|error| component_error(error.to_string()))?
        {
            TonalSonority::Chord(chord) => chord,
            TonalSonority::Polychord(_) => {
                return Err(component_error(
                    "PLR is defined on one undecorated consonant triad, not a polychord",
                ));
            }
        };
        let generator = match text_parameter(request, "generator")? {
            "parallel" => PlrGenerator::Parallel,
            "leading_tone_exchange" => PlrGenerator::LeadingTone,
            "relative" => PlrGenerator::Relative,
            other => return Err(component_error(format!("unknown PLR generator `{other}`"))),
        };
        let spelling = match text_parameter(request, "spelling")? {
            "sharps" => EnharmonicPreference::Sharps,
            "flats" => EnharmonicPreference::Flats,
            other => {
                return Err(component_error(format!(
                    "unknown enharmonic preference `{other}`"
                )));
            }
        };
        let morphism = TonalMorphism::Plr {
            generator,
            spelling,
        };
        let sort = package_chord_sort().map_err(|error| component_error(error.to_string()))?;
        let mut registry = TransformRegistry::new();
        register_tonal_transform_primitives(&mut registry, &sort)
            .map_err(|error| component_error(error.to_string()))?;
        let term = tonal_transform_term(sort.clone(), &morphism)
            .map_err(|error| component_error(error.to_string()))?;
        let evaluation = registry
            .evaluate(
                &term,
                TransformDatum::atom(sort, source),
                &TransformExecutionEnvironment::offline(32, 64)
                    .expect("built-in transform budgets are nonzero"),
            )
            .map_err(|error| component_error(error.to_string()))?;
        let output = evaluation
            .outputs()
            .first()
            .ok_or_else(|| component_error("PLR registry returned no result"))?;
        let TransformValue::Atom(target) = output.datum().value() else {
            return Err(component_error("PLR registry returned a tensor"));
        };
        Ok(encode_sonority_value(&TonalSonority::Chord(target.clone())))
    }
}

fn package_chord_sort() -> Result<TransformSort, TonalPackageError> {
    let theory = TheoryRef::new("neume.tonal.theory", "1")
        .map_err(|error| TonalPackageError::Identity(error.to_string()))?;
    let model = ModelRef::new(
        &theory,
        "neume.tonal.model.twelve_tet",
        "1",
        ModelContextRequirements::new(),
    )
    .map_err(|error| TonalPackageError::Identity(error.to_string()))?;
    Ok(TransformSort::atom(TransformSortRef::new(
        PackageRef::new(TONAL_PACKAGE_ID, "1.0.0")
            .map_err(|error| TonalPackageError::Identity(error.to_string()))?,
        &model,
        TransformSortName::new("chord")
            .map_err(|error| TonalPackageError::Identity(error.to_string()))?,
    )))
}

struct KeyboardPlanComponent;

impl ComponentImplementation for KeyboardPlanComponent {
    fn key(&self) -> StableKey {
        StableKey::new(TONAL_KEYBOARD_PLAN_COMPONENT).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        keyboard_plan_from_request(request)
            .map(|plan| encode_keyboard_voicing_plan(&plan))
            .map_err(|error| component_error(error.to_string()))
    }
}

/// Package-owned request to realize a harmonic progression with one shared
/// chord-relative figuration cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalFigurationPlan {
    harmony: KeyboardVoicingPlan,
    cell_name: Box<str>,
    cell: FigurationCell,
    velocities: VelMap,
}

impl TonalFigurationPlan {
    fn new(
        harmony: KeyboardVoicingPlan,
        cell_name: impl Into<Box<str>>,
        cell: FigurationCell,
        velocities: VelMap,
    ) -> Result<Self, TonalPackageError> {
        if cell.grid == 0 {
            return wire_error("figuration-plan cells must have a positive grid");
        }
        if cell.steps.is_empty() {
            return wire_error("figuration-plan cells must contain at least one step");
        }
        Ok(Self {
            harmony,
            cell_name: cell_name.into(),
            cell,
            velocities,
        })
    }

    /// Harmonic structure and finite realization policy underlying the line.
    #[must_use]
    pub const fn harmony(&self) -> &KeyboardVoicingPlan {
        &self.harmony
    }

    /// Stable package registry name of the selected figuration cell.
    #[must_use]
    pub const fn cell_name(&self) -> &str {
        &self.cell_name
    }

    /// Typed chord-relative figuration cell.
    #[must_use]
    pub const fn cell(&self) -> &FigurationCell {
        &self.cell
    }

    /// Concrete mapping from the cell's style-neutral velocity tiers.
    #[must_use]
    pub const fn velocities(&self) -> &VelMap {
        &self.velocities
    }
}

struct WalkingBassPlanComponent;

impl ComponentImplementation for WalkingBassPlanComponent {
    fn key(&self) -> StableKey {
        StableKey::new(TONAL_WALKING_BASS_PLAN_COMPONENT).expect("built-in key is valid")
    }

    fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
        walking_bass_plan_from_request(request)
            .map(|plan| encode_tonal_figuration_plan(&plan))
            .map_err(|error| component_error(error.to_string()))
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

/// Encode a high-level keyboard voicing plan without lowering it to MIDI.
#[must_use]
pub fn encode_keyboard_voicing_plan(value: &KeyboardVoicingPlan) -> PackageValue {
    let spec = value.spec();
    record([
        (
            "progression",
            PackageValue::List(
                value
                    .progression()
                    .iter()
                    .cloned()
                    .map(TonalSonority::from)
                    .map(|sonority| encode_sonority_value(&sonority))
                    .collect(),
            ),
        ),
        ("texture", encode_texture(spec.texture)),
        (
            "range",
            record([
                ("low", PackageValue::Integer(i64::from(spec.range.low))),
                ("high", PackageValue::Integer(i64::from(spec.range.high))),
            ]),
        ),
        ("voices", PackageValue::Integer(i64::from(spec.voices))),
        ("inversion", encode_inversion(spec.inversion)),
        ("doubling", encode_doubling(spec.doubling)),
        (
            "hold_common_tones",
            PackageValue::Bool(spec.hold_common_tones),
        ),
        (
            "top_line",
            spec.top_line.map_or(PackageValue::Unit, encode_top_line),
        ),
        ("bass_motion", encode_bass_motion(spec.bass_motion)),
        ("arpeggio", encode_arpeggio(spec.arpeggio)),
        ("phrase", encode_phrase(spec.phrase)),
        (
            "voice_leading_weight",
            PackageValue::Text(spec.voice_leading_weight.to_string()),
        ),
        (
            "common_tone_weight",
            PackageValue::Text(spec.common_tone_weight.to_string()),
        ),
        (
            "maximum_candidates",
            PackageValue::Text(value.maximum_candidates().to_string()),
        ),
    ])
}

/// Decode and validate a package-owned high-level keyboard voicing plan.
pub fn decode_keyboard_voicing_plan(
    value: &PackageValue,
) -> Result<KeyboardVoicingPlan, TonalPackageError> {
    require_record(
        value,
        &[
            "progression",
            "texture",
            "range",
            "voices",
            "inversion",
            "doubling",
            "hold_common_tones",
            "top_line",
            "bass_motion",
            "arpeggio",
            "phrase",
            "voice_leading_weight",
            "common_tone_weight",
            "maximum_candidates",
        ],
    )?;
    let progression = list(field(value, "progression")?)?
        .iter()
        .map(decode_sonority_value)
        .map(|sonority| match sonority? {
            TonalSonority::Chord(chord) => Ok(chord),
            TonalSonority::Polychord(_) => {
                wire_error("keyboard voicing plans currently require individual chords")
            }
        })
        .collect::<Result<Vec<_>, TonalPackageError>>()?;
    let range = field(value, "range")?;
    require_record(range, &["low", "high"])?;
    let spec = KeyboardVoicingSpec {
        texture: decode_texture(field(value, "texture")?)?,
        range: voicing(MidiRange::new(
            decode_u8(field(range, "low")?, "range low")?,
            decode_u8(field(range, "high")?, "range high")?,
        ))?,
        voices: decode_u8(field(value, "voices")?, "voice count")?,
        inversion: decode_inversion(field(value, "inversion")?)?,
        doubling: decode_doubling(field(value, "doubling")?)?,
        hold_common_tones: boolean(field(value, "hold_common_tones")?)?,
        top_line: if matches!(field(value, "top_line")?, PackageValue::Unit) {
            None
        } else {
            Some(decode_top_line(field(value, "top_line")?)?)
        },
        bass_motion: decode_bass_motion(field(value, "bass_motion")?)?,
        arpeggio: decode_arpeggio(field(value, "arpeggio")?)?,
        phrase: decode_phrase(field(value, "phrase")?)?,
        voice_leading_weight: unsigned_text(field(value, "voice_leading_weight")?)?,
        common_tone_weight: unsigned_text(field(value, "common_tone_weight")?)?,
    };
    let plan = voicing(KeyboardVoicingPlan::new(progression, spec))?;
    voicing(plan.with_maximum_candidates(usize_text(field(value, "maximum_candidates")?)?))
}

/// Encode a package-owned harmonic figuration plan without lowering it to
/// backend events.
#[must_use]
pub fn encode_tonal_figuration_plan(value: &TonalFigurationPlan) -> PackageValue {
    record([
        ("harmony", encode_keyboard_voicing_plan(value.harmony())),
        ("cell", PackageValue::Text(value.cell_name().to_owned())),
        (
            "velocities",
            record([
                (
                    "accent",
                    PackageValue::Integer(i64::from(value.velocities().accent)),
                ),
                (
                    "main",
                    PackageValue::Integer(i64::from(value.velocities().main)),
                ),
                (
                    "ghost",
                    PackageValue::Integer(i64::from(value.velocities().ghost)),
                ),
                (
                    "sub_ghost",
                    PackageValue::Integer(i64::from(value.velocities().sub_ghost)),
                ),
            ]),
        ),
    ])
}

/// Decode and validate a package-owned harmonic figuration plan.
pub fn decode_tonal_figuration_plan(
    value: &PackageValue,
) -> Result<TonalFigurationPlan, TonalPackageError> {
    require_record(value, &["harmony", "cell", "velocities"])?;
    let harmony = decode_keyboard_voicing_plan(field(value, "harmony")?)?;
    let PackageValue::Text(cell_name) = field(value, "cell")? else {
        return wire_error("figuration-plan cell must be a registry name");
    };
    let cell = neume_genres::figuration_cell(cell_name)
        .cloned()
        .ok_or_else(|| TonalPackageError::Wire(format!("unknown figuration cell `{cell_name}`")))?;
    let velocities = field(value, "velocities")?;
    require_record(velocities, &["accent", "main", "ghost", "sub_ghost"])?;
    let velocities = VelMap {
        accent: decode_velocity(field(velocities, "accent")?, "accent")?,
        main: decode_velocity(field(velocities, "main")?, "main")?,
        ghost: decode_velocity(field(velocities, "ghost")?, "ghost")?,
        sub_ghost: decode_velocity(field(velocities, "sub_ghost")?, "sub_ghost")?,
    };
    TonalFigurationPlan::new(harmony, cell_name.clone(), cell, velocities)
}

fn encode_texture(value: VoicingTexture) -> PackageValue {
    variant(
        match value {
            VoicingTexture::Close => "neume.tonal.keyboard.texture.close",
            VoicingTexture::Open => "neume.tonal.keyboard.texture.open",
            VoicingTexture::Drop2 => "neume.tonal.keyboard.texture.drop2",
            VoicingTexture::Drop3 => "neume.tonal.keyboard.texture.drop3",
            VoicingTexture::Shell => "neume.tonal.keyboard.texture.shell",
            VoicingTexture::Spread => "neume.tonal.keyboard.texture.spread",
        },
        PackageValue::Unit,
    )
}

fn decode_texture(value: &PackageValue) -> Result<VoicingTexture, TonalPackageError> {
    let (tag, payload) = tagged_unit(value, "keyboard texture")?;
    match tag {
        "neume.tonal.keyboard.texture.close" => Ok(VoicingTexture::Close),
        "neume.tonal.keyboard.texture.open" => Ok(VoicingTexture::Open),
        "neume.tonal.keyboard.texture.drop2" => Ok(VoicingTexture::Drop2),
        "neume.tonal.keyboard.texture.drop3" => Ok(VoicingTexture::Drop3),
        "neume.tonal.keyboard.texture.shell" => Ok(VoicingTexture::Shell),
        "neume.tonal.keyboard.texture.spread" => Ok(VoicingTexture::Spread),
        _ => wire_error(format!("unknown keyboard texture `{tag}` with {payload:?}")),
    }
}

fn encode_inversion(value: VoicingInversion) -> PackageValue {
    match value {
        VoicingInversion::Root => {
            variant("neume.tonal.keyboard.inversion.root", PackageValue::Unit)
        }
        VoicingInversion::Any => variant("neume.tonal.keyboard.inversion.any", PackageValue::Unit),
        VoicingInversion::Degree(degree) => variant(
            "neume.tonal.keyboard.inversion.degree",
            PackageValue::Integer(i64::from(degree.get())),
        ),
    }
}

fn decode_inversion(value: &PackageValue) -> Result<VoicingInversion, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    match tag {
        "neume.tonal.keyboard.inversion.root" if matches!(payload, PackageValue::Unit) => {
            Ok(VoicingInversion::Root)
        }
        "neume.tonal.keyboard.inversion.any" if matches!(payload, PackageValue::Unit) => {
            Ok(VoicingInversion::Any)
        }
        "neume.tonal.keyboard.inversion.degree" => Ok(VoicingInversion::Degree(DegreeNumber::new(
            decode_u8(payload, "inversion degree")?,
        )?)),
        _ => wire_error(format!("unknown keyboard inversion `{tag}`")),
    }
}

fn encode_doubling(value: Doubling) -> PackageValue {
    variant(
        match value {
            Doubling::None => "neume.tonal.keyboard.doubling.none",
            Doubling::Root => "neume.tonal.keyboard.doubling.root",
            Doubling::Fifth => "neume.tonal.keyboard.doubling.fifth",
            Doubling::Top => "neume.tonal.keyboard.doubling.top",
        },
        PackageValue::Unit,
    )
}

fn decode_doubling(value: &PackageValue) -> Result<Doubling, TonalPackageError> {
    let (tag, _) = tagged_unit(value, "keyboard doubling")?;
    match tag {
        "neume.tonal.keyboard.doubling.none" => Ok(Doubling::None),
        "neume.tonal.keyboard.doubling.root" => Ok(Doubling::Root),
        "neume.tonal.keyboard.doubling.fifth" => Ok(Doubling::Fifth),
        "neume.tonal.keyboard.doubling.top" => Ok(Doubling::Top),
        _ => wire_error(format!("unknown keyboard doubling `{tag}`")),
    }
}

fn encode_top_line(value: TopLine) -> PackageValue {
    match value {
        TopLine::Exact(note) => variant(
            "neume.tonal.keyboard.top_line.exact",
            PackageValue::Integer(i64::from(note)),
        ),
        TopLine::PitchClass(pitch) => variant(
            "neume.tonal.keyboard.top_line.pitch_class",
            encode_pitch(pitch),
        ),
    }
}

fn decode_top_line(value: &PackageValue) -> Result<TopLine, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    match tag {
        "neume.tonal.keyboard.top_line.exact" => {
            Ok(TopLine::Exact(decode_u8(payload, "top-line note")?))
        }
        "neume.tonal.keyboard.top_line.pitch_class" => {
            Ok(TopLine::PitchClass(decode_pitch(payload)?))
        }
        _ => wire_error(format!("unknown keyboard top-line kind `{tag}`")),
    }
}

fn encode_bass_motion(value: BassMotion) -> PackageValue {
    variant(
        match value {
            BassMotion::Inversion => "neume.tonal.keyboard.bass.inversion",
            BassMotion::Root => "neume.tonal.keyboard.bass.root",
            BassMotion::Fifth => "neume.tonal.keyboard.bass.fifth",
        },
        PackageValue::Unit,
    )
}

fn decode_bass_motion(value: &PackageValue) -> Result<BassMotion, TonalPackageError> {
    let (tag, _) = tagged_unit(value, "keyboard bass motion")?;
    match tag {
        "neume.tonal.keyboard.bass.inversion" => Ok(BassMotion::Inversion),
        "neume.tonal.keyboard.bass.root" => Ok(BassMotion::Root),
        "neume.tonal.keyboard.bass.fifth" => Ok(BassMotion::Fifth),
        _ => wire_error(format!("unknown keyboard bass motion `{tag}`")),
    }
}

fn encode_arpeggio(value: ArpeggioMotion) -> PackageValue {
    variant(
        match value {
            ArpeggioMotion::Block => "neume.tonal.keyboard.arpeggio.block",
            ArpeggioMotion::Ascending => "neume.tonal.keyboard.arpeggio.ascending",
            ArpeggioMotion::Descending => "neume.tonal.keyboard.arpeggio.descending",
            ArpeggioMotion::OutsideIn => "neume.tonal.keyboard.arpeggio.outside_in",
        },
        PackageValue::Unit,
    )
}

fn decode_arpeggio(value: &PackageValue) -> Result<ArpeggioMotion, TonalPackageError> {
    let (tag, _) = tagged_unit(value, "keyboard arpeggio motion")?;
    match tag {
        "neume.tonal.keyboard.arpeggio.block" => Ok(ArpeggioMotion::Block),
        "neume.tonal.keyboard.arpeggio.ascending" => Ok(ArpeggioMotion::Ascending),
        "neume.tonal.keyboard.arpeggio.descending" => Ok(ArpeggioMotion::Descending),
        "neume.tonal.keyboard.arpeggio.outside_in" => Ok(ArpeggioMotion::OutsideIn),
        _ => wire_error(format!("unknown keyboard arpeggio motion `{tag}`")),
    }
}

fn encode_phrase(value: PhraseMotion) -> PackageValue {
    match value {
        PhraseMotion::Sustain => variant("neume.tonal.keyboard.phrase.sustain", PackageValue::Unit),
        PhraseMotion::Strum { step_ticks } => variant(
            "neume.tonal.keyboard.phrase.strum",
            PackageValue::Integer(step_ticks),
        ),
        PhraseMotion::Arpeggiate { step_ticks } => variant(
            "neume.tonal.keyboard.phrase.arpeggiate",
            PackageValue::Integer(step_ticks),
        ),
    }
}

fn decode_phrase(value: &PackageValue) -> Result<PhraseMotion, TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    match tag {
        "neume.tonal.keyboard.phrase.sustain" if matches!(payload, PackageValue::Unit) => {
            Ok(PhraseMotion::Sustain)
        }
        "neume.tonal.keyboard.phrase.strum" => Ok(PhraseMotion::Strum {
            step_ticks: nonnegative_integer(payload, "strum step")?,
        }),
        "neume.tonal.keyboard.phrase.arpeggiate" => Ok(PhraseMotion::Arpeggiate {
            step_ticks: nonnegative_integer(payload, "arpeggio step")?,
        }),
        _ => wire_error(format!("unknown keyboard phrase motion `{tag}`")),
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

fn keyboard_plan_from_request(
    request: &ComponentRequest,
) -> Result<KeyboardVoicingPlan, TonalPackageError> {
    const PARAMETERS: &[&str] = &[
        "low",
        "high",
        "texture",
        "voices",
        "inversion",
        "inversion_degree",
        "doubling",
        "hold_common_tones",
        "top_line_note",
        "top_line_pitch_class",
        "bass_motion",
        "arpeggio",
        "phrase",
        "step_ticks",
        "voice_leading_weight",
        "common_tone_weight",
        "maximum_candidates",
    ];
    if let Some(unknown) = request
        .parameters
        .keys()
        .find(|parameter| !PARAMETERS.contains(&parameter.as_str()))
    {
        return wire_error(format!(
            "unknown keyboard-plan parameter `{}`",
            unknown.as_str()
        ));
    }
    let progression = chord_progression(&request.input)?;
    let range = voicing(MidiRange::new(
        optional_u8_parameter(request, "low", 48)?,
        optional_u8_parameter(request, "high", 84)?,
    ))?;
    let inversion = match optional_text_parameter(request, "inversion", "any")? {
        "root" => VoicingInversion::Root,
        "any" => VoicingInversion::Any,
        "degree" => VoicingInversion::Degree(DegreeNumber::new(optional_u8_parameter(
            request,
            "inversion_degree",
            1,
        )?)?),
        other => return wire_error(format!("unknown keyboard inversion `{other}`")),
    };
    let doubling = match optional_text_parameter(request, "doubling", "root")? {
        "none" => Doubling::None,
        "root" => Doubling::Root,
        "fifth" => Doubling::Fifth,
        "top" => Doubling::Top,
        other => return wire_error(format!("unknown keyboard doubling `{other}`")),
    };
    let top_line_note = optional_integer_parameter(request, "top_line_note")?;
    let top_line_pitch = optional_parameter(request, "top_line_pitch_class");
    let top_line = match (top_line_note, top_line_pitch) {
        (Some(_), Some(_)) => {
            return wire_error(
                "keyboard plan accepts either top_line_note or top_line_pitch_class, not both",
            );
        }
        (Some(note), None) => {
            let note = u8::try_from(note)
                .ok()
                .filter(|note| *note <= 127)
                .ok_or_else(|| {
                    TonalPackageError::Wire("top-line MIDI note must be in 0..=127".to_owned())
                })?;
            Some(TopLine::Exact(note))
        }
        (None, Some(PackageValue::Text(pitch))) => {
            Some(TopLine::PitchClass(pitch.parse::<SpelledPitchClass>()?))
        }
        (None, Some(_)) => return wire_error("top_line_pitch_class must be text"),
        (None, None) => None,
    };
    let bass_motion = match optional_text_parameter(request, "bass_motion", "inversion")? {
        "inversion" => BassMotion::Inversion,
        "root" => BassMotion::Root,
        "fifth" => BassMotion::Fifth,
        other => return wire_error(format!("unknown keyboard bass motion `{other}`")),
    };
    let arpeggio = match optional_text_parameter(request, "arpeggio", "block")? {
        "block" => ArpeggioMotion::Block,
        "ascending" => ArpeggioMotion::Ascending,
        "descending" => ArpeggioMotion::Descending,
        "outside_in" => ArpeggioMotion::OutsideIn,
        other => return wire_error(format!("unknown keyboard arpeggio motion `{other}`")),
    };
    let phrase = match optional_text_parameter(request, "phrase", "sustain")? {
        "sustain" => PhraseMotion::Sustain,
        "strum" => PhraseMotion::Strum {
            step_ticks: optional_nonnegative_parameter(request, "step_ticks", 30)?,
        },
        "arpeggiate" => PhraseMotion::Arpeggiate {
            step_ticks: optional_nonnegative_parameter(request, "step_ticks", 60)?,
        },
        other => return wire_error(format!("unknown keyboard phrase motion `{other}`")),
    };
    let texture = match optional_text_parameter(request, "texture", "close")? {
        "close" => VoicingTexture::Close,
        "open" => VoicingTexture::Open,
        "drop2" => VoicingTexture::Drop2,
        "drop3" => VoicingTexture::Drop3,
        "shell" => VoicingTexture::Shell,
        "spread" => VoicingTexture::Spread,
        other => return wire_error(format!("unknown keyboard texture `{other}`")),
    };
    let spec = KeyboardVoicingSpec {
        texture,
        range,
        voices: optional_u8_parameter(request, "voices", 4)?,
        inversion,
        doubling,
        hold_common_tones: optional_bool_parameter(request, "hold_common_tones", true)?,
        top_line,
        bass_motion,
        arpeggio,
        phrase,
        voice_leading_weight: optional_u64_parameter(request, "voice_leading_weight", 4)?,
        common_tone_weight: optional_u64_parameter(request, "common_tone_weight", 3)?,
    };
    let plan = voicing(KeyboardVoicingPlan::new(progression, spec))?;
    voicing(plan.with_maximum_candidates(optional_usize_parameter(
        request,
        "maximum_candidates",
        64,
    )?))
}

fn walking_bass_plan_from_request(
    request: &ComponentRequest,
) -> Result<TonalFigurationPlan, TonalPackageError> {
    const PARAMETERS: &[&str] = &[
        "low",
        "high",
        "accent",
        "main",
        "ghost",
        "sub_ghost",
        "voice_leading_weight",
        "common_tone_weight",
        "maximum_candidates",
    ];
    if let Some(unknown) = request
        .parameters
        .keys()
        .find(|parameter| !PARAMETERS.contains(&parameter.as_str()))
    {
        return wire_error(format!(
            "unknown walking-bass-plan parameter `{}`",
            unknown.as_str()
        ));
    }
    let progression = chord_progression(&request.input)?;
    let spec = KeyboardVoicingSpec {
        texture: VoicingTexture::Close,
        range: voicing(MidiRange::new(
            optional_u8_parameter(request, "low", 36)?,
            optional_u8_parameter(request, "high", 60)?,
        ))?,
        voices: 4,
        inversion: VoicingInversion::Root,
        doubling: Doubling::None,
        hold_common_tones: true,
        top_line: None,
        bass_motion: BassMotion::Root,
        arpeggio: ArpeggioMotion::Block,
        phrase: PhraseMotion::Sustain,
        voice_leading_weight: optional_u64_parameter(request, "voice_leading_weight", 4)?,
        common_tone_weight: optional_u64_parameter(request, "common_tone_weight", 3)?,
    };
    let harmony = voicing(KeyboardVoicingPlan::new(progression, spec))?;
    let harmony = voicing(harmony.with_maximum_candidates(optional_usize_parameter(
        request,
        "maximum_candidates",
        24,
    )?))?;
    let cell_name = "walking_4";
    let cell = neume_genres::figuration_cell(cell_name)
        .cloned()
        .ok_or_else(|| TonalPackageError::Wire("missing built-in `walking_4` cell".to_owned()))?;
    let velocities = VelMap {
        accent: optional_velocity_parameter(request, "accent", 104)?,
        main: optional_velocity_parameter(request, "main", 92)?,
        ghost: optional_velocity_parameter(request, "ghost", 64)?,
        sub_ghost: optional_velocity_parameter(request, "sub_ghost", 46)?,
    };
    TonalFigurationPlan::new(harmony, cell_name, cell, velocities)
}

fn chord_progression(value: &PackageValue) -> Result<Vec<TonalChord>, TonalPackageError> {
    list(value)?
        .iter()
        .map(decode_sonority_value)
        .map(|sonority| match sonority? {
            TonalSonority::Chord(chord) => Ok(chord),
            TonalSonority::Polychord(_) => {
                wire_error("tonal progression plans currently require individual chords")
            }
        })
        .collect()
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
        _ => Err(component_error(format!("missing text parameter `{name}`"))),
    }
}

fn integer_parameter(request: &ComponentRequest, name: &str) -> Result<i64, ComponentError> {
    match request
        .parameters
        .get(&StableKey::new(name).expect("analysis parameter key is valid"))
    {
        Some(PackageValue::Integer(value)) => Ok(*value),
        _ => Err(component_error(format!(
            "missing integer parameter `{name}`"
        ))),
    }
}

fn optional_parameter<'a>(request: &'a ComponentRequest, name: &str) -> Option<&'a PackageValue> {
    request
        .parameters
        .get(&StableKey::new(name).expect("built-in parameter key is valid"))
}

fn optional_text_parameter<'a>(
    request: &'a ComponentRequest,
    name: &str,
    default: &'a str,
) -> Result<&'a str, TonalPackageError> {
    match optional_parameter(request, name) {
        Some(PackageValue::Text(value)) => Ok(value),
        Some(_) => wire_error(format!("keyboard-plan parameter `{name}` must be text")),
        None => Ok(default),
    }
}

fn optional_integer_parameter(
    request: &ComponentRequest,
    name: &str,
) -> Result<Option<i64>, TonalPackageError> {
    match optional_parameter(request, name) {
        Some(PackageValue::Integer(value)) => Ok(Some(*value)),
        Some(_) => wire_error(format!(
            "keyboard-plan parameter `{name}` must be an integer"
        )),
        None => Ok(None),
    }
}

fn optional_nonnegative_parameter(
    request: &ComponentRequest,
    name: &str,
    default: i64,
) -> Result<i64, TonalPackageError> {
    let value = optional_integer_parameter(request, name)?.unwrap_or(default);
    if value < 0 {
        wire_error(format!(
            "keyboard-plan parameter `{name}` must be nonnegative"
        ))
    } else {
        Ok(value)
    }
}

fn optional_u8_parameter(
    request: &ComponentRequest,
    name: &str,
    default: u8,
) -> Result<u8, TonalPackageError> {
    let value = optional_integer_parameter(request, name)?.unwrap_or(i64::from(default));
    u8::try_from(value).map_err(|_| TonalPackageError::Wire(format!("`{name}` must be in 0..=255")))
}

fn optional_velocity_parameter(
    request: &ComponentRequest,
    name: &str,
    default: u8,
) -> Result<u8, TonalPackageError> {
    let value = optional_u8_parameter(request, name, default)?;
    if value == 0 || value > 127 {
        wire_error(format!(
            "walking-bass-plan velocity `{name}` must be in 1..=127"
        ))
    } else {
        Ok(value)
    }
}

fn optional_u64_parameter(
    request: &ComponentRequest,
    name: &str,
    default: u64,
) -> Result<u64, TonalPackageError> {
    let value = optional_integer_parameter(request, name)?
        .unwrap_or(i64::try_from(default).expect("built-in default fits i64"));
    u64::try_from(value)
        .map_err(|_| TonalPackageError::Wire(format!("`{name}` must be nonnegative")))
}

fn optional_usize_parameter(
    request: &ComponentRequest,
    name: &str,
    default: usize,
) -> Result<usize, TonalPackageError> {
    let value = optional_u64_parameter(
        request,
        name,
        u64::try_from(default).expect("built-in default fits u64"),
    )?;
    usize::try_from(value)
        .map_err(|_| TonalPackageError::Wire(format!("`{name}` does not fit this platform")))
}

fn optional_bool_parameter(
    request: &ComponentRequest,
    name: &str,
    default: bool,
) -> Result<bool, TonalPackageError> {
    match optional_parameter(request, name) {
        Some(PackageValue::Bool(value)) => Ok(*value),
        Some(_) => wire_error(format!("keyboard-plan parameter `{name}` must be boolean")),
        None => Ok(default),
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

fn tagged_unit<'a>(
    value: &'a PackageValue,
    description: &str,
) -> Result<(&'a str, &'a PackageValue), TonalPackageError> {
    let (tag, payload) = tagged(value)?;
    if !matches!(payload, PackageValue::Unit) {
        return wire_error(format!(
            "{description} variant `{tag}` must have unit payload"
        ));
    }
    Ok((tag, payload))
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

fn boolean(value: &PackageValue) -> Result<bool, TonalPackageError> {
    match value {
        PackageValue::Bool(value) => Ok(*value),
        _ => wire_error("expected package boolean".to_owned()),
    }
}

fn decode_u8(value: &PackageValue, description: &str) -> Result<u8, TonalPackageError> {
    u8::try_from(integer(value)?)
        .map_err(|_| TonalPackageError::Wire(format!("{description} must fit u8")))
}

fn decode_velocity(value: &PackageValue, description: &str) -> Result<u8, TonalPackageError> {
    let value = decode_u8(value, description)?;
    if value == 0 || value > 127 {
        wire_error(format!("{description} velocity must be in 1..=127"))
    } else {
        Ok(value)
    }
}

fn nonnegative_integer(value: &PackageValue, description: &str) -> Result<i64, TonalPackageError> {
    let value = integer(value)?;
    if value < 0 {
        wire_error(format!("{description} must be nonnegative"))
    } else {
        Ok(value)
    }
}

fn unsigned_text(value: &PackageValue) -> Result<u64, TonalPackageError> {
    match value {
        PackageValue::Text(value) => value
            .parse()
            .map_err(|_| TonalPackageError::Wire("expected canonical u64 text".to_owned())),
        _ => wire_error("expected canonical u64 text".to_owned()),
    }
}

fn usize_text(value: &PackageValue) -> Result<usize, TonalPackageError> {
    let value = unsigned_text(value)?;
    usize::try_from(value)
        .map_err(|_| TonalPackageError::Wire("candidate bound does not fit usize".to_owned()))
}

fn voicing<T>(result: Result<T, TonalVoicingError>) -> Result<T, TonalPackageError> {
    result.map_err(|error| TonalPackageError::Wire(error.to_string()))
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

#[cfg(test)]
mod review_tests {
    use super::*;

    #[test]
    fn bundled_contract_has_a_complete_review_record() {
        tonal_package_contract()
            .unwrap()
            .review_record()
            .expect("tonal review record is complete");
    }
}
