//! Tonal-specific deterministic transformations and ranked discovery.
//!
//! Evaluation and discovery are deliberately different APIs. A
//! [`TonalMorphism`] names one deterministic operation; [`DiscoveryPolicy`]
//! ranks possible morphisms without pretending that a suggestion is a
//! function.

use std::collections::BTreeSet;

use neume_cat::Groupoid;
use neume_cat::instances::plr_groupoid::{
    PlrGroupoid, PlrMor, Quality as PlrQuality, Triad as PlrTriad,
};

use crate::{
    Accidental, AlteredDegree, ChordExtension, DegreeAlteration, DegreeNumber, SeventhQuality,
    SpelledPitchClass, TonalChord, TonalContext, TonalMode, TriadQuality,
};

/// Enharmonic convention used when a pitch-class operation cannot preserve a
/// source letter spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnharmonicPreference {
    /// Prefer sharp spellings.
    Sharps,
    /// Prefer flat spellings.
    Flats,
}

/// Direction of a root relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    /// Ascending relation.
    Up,
    /// Descending relation.
    Down,
}

/// Size of a chromatic-mediant root relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChromaticInterval {
    /// Minor third.
    MinorThird,
    /// Major third.
    MajorThird,
}

/// One generator of the existing law-checked PLR groupoid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlrGenerator {
    /// Parallel transformation.
    Parallel,
    /// Leading-tone exchange.
    LeadingTone,
    /// Relative transformation.
    Relative,
}

/// Evaluation class used by generic-registry bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TonalTransformKind {
    /// Typed arguments determine one output or applicability diagnostic.
    Deterministic,
    /// One input produces ranked alternatives under an explicit policy.
    Relational,
}

/// Registry-independent metadata for one tonal operation family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonalTransformDescriptor {
    /// Stable package-owned key.
    pub key: &'static str,
    /// Deterministic transform or relational discovery.
    pub kind: TonalTransformKind,
    /// Concise theory scope.
    pub summary: &'static str,
}

/// All tonal transform families in stable registry order.
#[must_use]
pub const fn tonal_transform_descriptors() -> &'static [TonalTransformDescriptor] {
    &[
        TonalTransformDescriptor {
            key: "neume.tonal.transform.axis_reflection",
            kind: TonalTransformKind::Deterministic,
            summary: "Pitch-class inversion of a consonant triad around explicit n.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.chromatic_mediant",
            kind: TonalTransformKind::Deterministic,
            summary: "Explicit third-related root motion with target quality.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.inversion",
            kind: TonalTransformKind::Deterministic,
            summary: "Place an existing spelled chord member in the bass.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.modal_interchange",
            kind: TonalTransformKind::Deterministic,
            summary: "Borrow a degree and quality from a named parallel mode.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.plr",
            kind: TonalTransformKind::Deterministic,
            summary: "Adapt P, L, or R from the law-checked PLR groupoid.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.secondary_dominant",
            kind: TonalTransformKind::Deterministic,
            summary: "Construct V7 of an explicit degree in a tonal context.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.transform.tritone_substitution",
            kind: TonalTransformKind::Deterministic,
            summary: "Replace a dominant seventh by its tritone partner.",
        },
        TonalTransformDescriptor {
            key: "neume.tonal.discovery.related_chords",
            kind: TonalTransformKind::Relational,
            summary: "Rank candidates under a transparent discovery policy.",
        },
    ]
}

/// A deterministic, typed tonal morphism.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TonalMorphism {
    /// Put a structural chord member in the slash bass.
    Inversion {
        /// Chord degree placed in the bass.
        bass_degree: AlteredDegree,
    },
    /// Replace a dominant seventh with the dominant seventh a tritone away.
    TritoneSubstitution {
        /// Enharmonic convention for the replacement root.
        spelling: EnharmonicPreference,
    },
    /// Construct V7 of an explicit target scale degree.
    SecondaryDominant {
        /// Tonal context in which the target degree is interpreted.
        context: TonalContext,
        /// Target of the applied dominant.
        target: AlteredDegree,
    },
    /// Borrow a scale-degree chord from a named parallel mode.
    ModalInterchange {
        /// Tonic shared by the primary and borrowed modes.
        tonic: SpelledPitchClass,
        /// Primary mode, retained as interpretive context.
        primary_mode: TonalMode,
        /// Mode supplying the borrowed scale degree.
        borrowed_mode: TonalMode,
        /// Borrowed scale degree.
        degree: DegreeNumber,
        /// Explicit resulting triadic quality.
        quality: TriadQuality,
    },
    /// Move the root by a chromatic third and explicitly choose target quality.
    ChromaticMediant {
        /// Ascending or descending root motion.
        direction: Direction,
        /// Minor- or major-third root interval.
        interval: ChromaticInterval,
        /// Explicit target triadic quality.
        quality: TriadQuality,
    },
    /// Reflect a consonant triad under pitch-class inversion `x ↦ n − x`.
    AxisReflection {
        /// Integer `n` specifying the inversion axis modulo 12.
        axis_sum: u8,
        /// Enharmonic convention for the reflected root.
        spelling: EnharmonicPreference,
    },
    /// Apply one PLR generator through [`PlrGroupoid`].
    Plr {
        /// Law-checked generator.
        generator: PlrGenerator,
        /// Enharmonic convention for the target root.
        spelling: EnharmonicPreference,
    },
}

impl TonalMorphism {
    /// Stable package-owned operation key.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        match self {
            Self::Inversion { .. } => "neume.tonal.transform.inversion",
            Self::TritoneSubstitution { .. } => "neume.tonal.transform.tritone_substitution",
            Self::SecondaryDominant { .. } => "neume.tonal.transform.secondary_dominant",
            Self::ModalInterchange { .. } => "neume.tonal.transform.modal_interchange",
            Self::ChromaticMediant { .. } => "neume.tonal.transform.chromatic_mediant",
            Self::AxisReflection { .. } => "neume.tonal.transform.axis_reflection",
            Self::Plr { .. } => "neume.tonal.transform.plr",
        }
    }
}

/// Tonal transform applicability or path diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TonalTransformError {
    /// The chosen degree is not present in the source chord.
    #[error("inversion degree {0} is not present in the chord")]
    MissingInversionDegree(AlteredDegree),
    /// Tritone substitution is defined here only for dominant-seventh
    /// structures.
    #[error("tritone substitution requires a major triad with a minor seventh")]
    TritoneSubstitutionRequiresDominant,
    /// PLR and axis operations are defined here on undecorated consonant
    /// triads.
    #[error("{operation} requires an undecorated major or minor triad")]
    RequiresConsonantTriad {
        /// Operation that rejected the source.
        operation: &'static str,
    },
    /// A contextual degree is outside the simple 1 to 7 scale.
    #[error("contextual transform degree {0} is outside 1..=7")]
    InvalidContextDegree(DegreeNumber),
    /// A requested structural output cannot be built.
    #[error(transparent)]
    Tonal(#[from] crate::TonalError),
    /// A modulation route needs at least two contexts.
    #[error("a modulation route needs at least two tonal contexts")]
    ShortModulationPath,
    /// An evaluated transform path needs at least one morphism.
    #[error("a tonal transform path needs at least one morphism")]
    EmptyTransformPath,
    /// The number of transitions disagrees with the number of contexts.
    #[error("a modulation route must have exactly one step between adjacent contexts")]
    ModulationStepCount,
    /// A modulation step's declared endpoints disagree with the route.
    #[error("modulation step endpoints do not match adjacent route contexts")]
    ModulationEndpointMismatch,
    /// A declared pivot chord is not diatonic in both adjacent contexts.
    #[error("pivot chord is not contained in both adjacent tonal collections")]
    InvalidPivotChord,
}

/// One evaluated transform step retaining source, target, operation identity,
/// explanation, and the exact PLR arrow when applicable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalTransformStep {
    /// Input chord.
    pub source: TonalChord,
    /// Output chord.
    pub target: TonalChord,
    /// Typed morphism identity.
    pub morphism: TonalMorphism,
    /// Exact PLR groupoid arrow for PLR steps.
    pub plr_arrow: Option<PlrMor>,
    /// Human-readable derivation.
    pub explanation: String,
}

/// A non-empty evaluated path of deterministic tonal morphisms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalTransformPath {
    start: TonalChord,
    steps: Vec<TonalTransformStep>,
}

impl TonalTransformPath {
    /// Evaluate a sequence, retaining every intermediate morphism.
    pub fn evaluate(
        start: TonalChord,
        morphisms: impl IntoIterator<Item = TonalMorphism>,
    ) -> Result<Self, TonalTransformError> {
        let mut current = start.clone();
        let mut steps = Vec::new();
        for morphism in morphisms {
            let step = evaluate_step(&current, morphism)?;
            current = step.target.clone();
            steps.push(step);
        }
        if steps.is_empty() {
            return Err(TonalTransformError::EmptyTransformPath);
        }
        Ok(Self { start, steps })
    }

    /// Starting chord.
    #[must_use]
    pub const fn start(&self) -> &TonalChord {
        &self.start
    }

    /// Evaluated steps in composition order.
    #[must_use]
    pub fn steps(&self) -> &[TonalTransformStep] {
        &self.steps
    }

    /// Final result, or the start for an empty path.
    #[must_use]
    pub fn result(&self) -> &TonalChord {
        self.steps.last().map_or(&self.start, |step| &step.target)
    }
}

/// Evaluate one deterministic tonal transform.
pub fn apply_tonal_transform(
    source: &TonalChord,
    morphism: TonalMorphism,
) -> Result<TonalTransformStep, TonalTransformError> {
    evaluate_step(source, morphism)
}

fn evaluate_step(
    source: &TonalChord,
    morphism: TonalMorphism,
) -> Result<TonalTransformStep, TonalTransformError> {
    let (target, plr_arrow, explanation) = match &morphism {
        TonalMorphism::Inversion { bass_degree } => {
            if !source.degrees().contains(bass_degree) {
                return Err(TonalTransformError::MissingInversionDegree(*bass_degree));
            }
            let bass = source.root().spell_degree(*bass_degree)?;
            (
                rebuild(source, source.root(), source.quality(), Some(bass))?,
                None,
                format!("placed spelled chord degree {bass_degree} ({bass}) in the bass"),
            )
        }
        TonalMorphism::TritoneSubstitution { spelling } => {
            if source.quality() != TriadQuality::Major
                || source.extension()
                    != Some(ChordExtension::Stacked {
                        level: crate::ExtensionLevel::Seventh,
                        seventh: SeventhQuality::Minor,
                    })
            {
                return Err(TonalTransformError::TritoneSubstitutionRequiresDominant);
            }
            let root = spell_pitch_class(
                (source.root().pitch_class().value() as u8 + 6) % 12,
                *spelling,
            );
            (
                rebuild(source, root, TriadQuality::Major, None)?,
                None,
                format!(
                    "replaced dominant root {} by its tritone partner {root}",
                    source.root()
                ),
            )
        }
        TonalMorphism::SecondaryDominant { context, target } => {
            validate_context_degree(target.number())?;
            let target_pc = context.realize_degree(*target)?;
            let dominant_pc = (target_pc + 7) % 12;
            let root = spell_pitch_class(dominant_pc, EnharmonicPreference::Flats);
            let target_chord = TonalChord::builder(root, TriadQuality::Major)
                .extension(ChordExtension::Stacked {
                    level: crate::ExtensionLevel::Seventh,
                    seventh: SeventhQuality::Minor,
                })
                .build()?;
            (
                target_chord,
                None,
                format!(
                    "constructed V7 of degree {} in {} {:?}",
                    target,
                    context.tonic(),
                    context.mode()
                ),
            )
        }
        TonalMorphism::ModalInterchange {
            tonic,
            primary_mode,
            borrowed_mode,
            degree,
            quality,
        } => {
            validate_context_degree(*degree)?;
            let borrowed_context = TonalContext::new(*tonic, *borrowed_mode);
            let borrowed_pc = borrowed_context
                .realize_degree(AlteredDegree::new(*degree, DegreeAlteration::Natural))?;
            let root = spell_scale_related_pitch(borrowed_context, *degree, borrowed_pc);
            (
                TonalChord::new(root, *quality),
                None,
                format!(
                    "borrowed degree {degree} from {borrowed_mode:?} into {tonic} {primary_mode:?}"
                ),
            )
        }
        TonalMorphism::ChromaticMediant {
            direction,
            interval,
            quality,
        } => {
            let degree = mediant_degree(*direction, *interval)?;
            let root = source.root().spell_degree(degree)?;
            (
                TonalChord::new(root, *quality),
                None,
                format!(
                    "moved the root a {direction:?} {interval:?} from {} to {root}",
                    source.root()
                ),
            )
        }
        TonalMorphism::AxisReflection { axis_sum, spelling } => {
            require_plain_triad(source, "axis reflection")?;
            let target_root = (i16::from(*axis_sum % 12)
                - i16::from(source.root().pitch_class().value() as u8)
                - 7)
            .rem_euclid(12) as u8;
            let quality = flip_quality(source.quality())?;
            let root = spell_pitch_class(target_root, *spelling);
            (
                TonalChord::new(root, quality),
                None,
                format!(
                    "reflected every pitch class by x ↦ {} − x; the reflected triad is {root} {quality:?}",
                    axis_sum % 12
                ),
            )
        }
        TonalMorphism::Plr {
            generator,
            spelling,
        } => {
            require_plain_triad(source, "PLR")?;
            let source_triad = PlrTriad::new(
                i32::from(source.root().pitch_class().value() as u8),
                plr_quality(source.quality())?,
            );
            let edge = match generator {
                PlrGenerator::Parallel => PlrMor::p(source_triad),
                PlrGenerator::LeadingTone => PlrMor::l(source_triad),
                PlrGenerator::Relative => PlrMor::r(source_triad),
            };
            let identity = PlrMor::id_at(source_triad);
            let composed = PlrGroupoid
                .compose(&identity, &edge)
                .expect("the selected PLR generator starts at the source object");
            let root = spell_pitch_class(composed.tgt.root, *spelling);
            let quality = from_plr_quality(composed.tgt.quality);
            (
                TonalChord::new(root, quality),
                Some(composed),
                format!(
                    "applied law-checked PLR generator {generator:?}: {} {source_quality:?} → {root} {quality:?}",
                    source.root(),
                    source_quality = source.quality()
                ),
            )
        }
    };
    Ok(TonalTransformStep {
        source: source.clone(),
        target,
        morphism,
        plr_arrow,
        explanation,
    })
}

/// One transition in an explicit modulation route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModulationStep {
    /// Departing tonal context.
    pub from: TonalContext,
    /// Destination tonal context.
    pub to: TonalContext,
    /// Optional pivot chord claimed to belong to both collections.
    pub pivot: Option<TonalChord>,
    /// Authored explanation, retained as provenance.
    pub explanation: String,
}

/// Explicit multi-context modulation route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModulationPath {
    contexts: Vec<TonalContext>,
    steps: Vec<ModulationStep>,
}

impl ModulationPath {
    /// Validate an explicit route and any declared common-chord pivots.
    pub fn new(
        contexts: impl Into<Vec<TonalContext>>,
        steps: impl Into<Vec<ModulationStep>>,
    ) -> Result<Self, TonalTransformError> {
        let contexts = contexts.into();
        let steps = steps.into();
        if contexts.len() < 2 {
            return Err(TonalTransformError::ShortModulationPath);
        }
        if steps.len() + 1 != contexts.len() {
            return Err(TonalTransformError::ModulationStepCount);
        }
        for (index, step) in steps.iter().enumerate() {
            if step.from != contexts[index] || step.to != contexts[index + 1] {
                return Err(TonalTransformError::ModulationEndpointMismatch);
            }
            if let Some(pivot) = &step.pivot {
                let from = step
                    .from
                    .pitch_classes()
                    .into_iter()
                    .collect::<BTreeSet<_>>();
                let to = step.to.pitch_classes().into_iter().collect::<BTreeSet<_>>();
                let tones = pivot.realize().pitch_classes();
                if !tones.is_subset(&from) || !tones.is_subset(&to) {
                    return Err(TonalTransformError::InvalidPivotChord);
                }
            }
        }
        Ok(Self { contexts, steps })
    }

    /// Contexts in traversal order.
    #[must_use]
    pub fn contexts(&self) -> &[TonalContext] {
        &self.contexts
    }

    /// Explained transitions between adjacent contexts.
    #[must_use]
    pub fn steps(&self) -> &[ModulationStep] {
        &self.steps
    }
}

/// Breadth of a discovery query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiscoveryPolicy {
    /// Prefer diatonic/common-tone and conventional functional relations.
    Compatible,
    /// Include chromatic-mediant, axis, and remote PLR suggestions.
    Adventurous,
}

/// Transparent ranking policy attached to every discovery result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RankingPolicy {
    /// Maximize common pitch classes, then minimize circular root motion, then
    /// prefer a target root in the declared context.
    CommonTonesThenRootMotion,
}

/// One ranked suggestion. This is relational output, not a deterministic
/// transform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryCandidate {
    /// Evaluated deterministic step the caller may choose.
    pub step: TonalTransformStep,
    /// Context used to rank the result.
    pub context: TonalContext,
    /// Query breadth.
    pub discovery_policy: DiscoveryPolicy,
    /// Exact ranking policy.
    pub ranking_policy: RankingPolicy,
    /// Number of common pitch classes with the source.
    pub common_tones: u8,
    /// Smallest root motion in semitones, `0..=6`.
    pub root_motion: u8,
    /// Whether the target root belongs to the supplied tonal collection.
    pub contextual_root: bool,
}

/// Discover and rank tonal relations without conflating them with functions.
#[must_use]
pub fn discover_transformations(
    source: &TonalChord,
    context: TonalContext,
    policy: DiscoveryPolicy,
) -> Vec<DiscoveryCandidate> {
    let mut morphisms = Vec::new();
    for degree in source
        .degrees()
        .into_iter()
        .filter(|degree| degree.number().get() != 1)
    {
        morphisms.push(TonalMorphism::Inversion {
            bass_degree: degree,
        });
    }
    if is_plain_triad(source) {
        morphisms.extend([
            TonalMorphism::Plr {
                generator: PlrGenerator::Parallel,
                spelling: EnharmonicPreference::Flats,
            },
            TonalMorphism::Plr {
                generator: PlrGenerator::Relative,
                spelling: EnharmonicPreference::Flats,
            },
        ]);
    }
    if source.quality() == TriadQuality::Major
        && source.extension()
            == Some(ChordExtension::Stacked {
                level: crate::ExtensionLevel::Seventh,
                seventh: SeventhQuality::Minor,
            })
    {
        morphisms.push(TonalMorphism::TritoneSubstitution {
            spelling: EnharmonicPreference::Flats,
        });
    }
    if policy == DiscoveryPolicy::Adventurous {
        morphisms.extend([
            TonalMorphism::ChromaticMediant {
                direction: Direction::Up,
                interval: ChromaticInterval::MajorThird,
                quality: source.quality(),
            },
            TonalMorphism::ChromaticMediant {
                direction: Direction::Down,
                interval: ChromaticInterval::MajorThird,
                quality: source.quality(),
            },
        ]);
        if is_plain_triad(source) {
            morphisms.extend([
                TonalMorphism::Plr {
                    generator: PlrGenerator::LeadingTone,
                    spelling: EnharmonicPreference::Flats,
                },
                TonalMorphism::AxisReflection {
                    axis_sum: context.tonic().pitch_class().value() as u8,
                    spelling: EnharmonicPreference::Flats,
                },
            ]);
        }
    }
    let source_tones = source.realize().pitch_classes();
    let source_root = source.root().pitch_class().value() as u8;
    let context_pcs = context.pitch_classes();
    let mut candidates = morphisms
        .into_iter()
        .filter_map(|morphism| apply_tonal_transform(source, morphism).ok())
        .map(|step| {
            let target_tones = step.target.realize().pitch_classes();
            let target_root = step.target.root().pitch_class().value() as u8;
            let displacement = target_root.abs_diff(source_root);
            DiscoveryCandidate {
                common_tones: u8::try_from(source_tones.intersection(&target_tones).count())
                    .expect("a chord has fewer than 256 pitch classes"),
                root_motion: displacement.min(12 - displacement),
                contextual_root: context_pcs.contains(&target_root),
                step,
                context,
                discovery_policy: policy,
                ranking_policy: RankingPolicy::CommonTonesThenRootMotion,
            }
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|candidate| {
        (
            std::cmp::Reverse(candidate.common_tones),
            candidate.root_motion,
            std::cmp::Reverse(candidate.contextual_root),
            candidate.step.morphism.key(),
        )
    });
    candidates
}

fn rebuild(
    source: &TonalChord,
    root: SpelledPitchClass,
    quality: TriadQuality,
    bass: Option<SpelledPitchClass>,
) -> Result<TonalChord, TonalTransformError> {
    let mut builder = TonalChord::builder(root, quality);
    if let Some(extension) = source.extension() {
        builder = builder.extension(extension);
    }
    for (number, alteration) in source.alterations() {
        builder = builder.alter(AlteredDegree::new(number, alteration));
    }
    for omission in source.omissions() {
        builder = builder.omit(omission);
    }
    for addition in source.added_tones() {
        builder = builder.add_tone(addition);
    }
    for suspension in source.suspensions() {
        builder = builder.suspend(suspension);
    }
    if let Some(bass) = bass.or(source.bass()) {
        builder = builder.bass(bass);
    }
    builder.build().map_err(Into::into)
}

fn require_plain_triad(
    source: &TonalChord,
    operation: &'static str,
) -> Result<(), TonalTransformError> {
    if is_plain_triad(source) {
        Ok(())
    } else {
        Err(TonalTransformError::RequiresConsonantTriad { operation })
    }
}

fn is_plain_triad(source: &TonalChord) -> bool {
    matches!(source.quality(), TriadQuality::Major | TriadQuality::Minor)
        && source.extension().is_none()
        && source.alterations().next().is_none()
        && source.omissions().next().is_none()
        && source.added_tones().next().is_none()
        && source.suspensions().next().is_none()
        && source.bass().is_none()
}

fn validate_context_degree(degree: DegreeNumber) -> Result<(), TonalTransformError> {
    if degree.get() <= 7 {
        Ok(())
    } else {
        Err(TonalTransformError::InvalidContextDegree(degree))
    }
}

fn flip_quality(quality: TriadQuality) -> Result<TriadQuality, TonalTransformError> {
    match quality {
        TriadQuality::Major => Ok(TriadQuality::Minor),
        TriadQuality::Minor => Ok(TriadQuality::Major),
        _ => Err(TonalTransformError::RequiresConsonantTriad {
            operation: "quality reflection",
        }),
    }
}

fn plr_quality(quality: TriadQuality) -> Result<PlrQuality, TonalTransformError> {
    match quality {
        TriadQuality::Major => Ok(PlrQuality::Major),
        TriadQuality::Minor => Ok(PlrQuality::Minor),
        _ => Err(TonalTransformError::RequiresConsonantTriad { operation: "PLR" }),
    }
}

const fn from_plr_quality(quality: PlrQuality) -> TriadQuality {
    match quality {
        PlrQuality::Major => TriadQuality::Major,
        PlrQuality::Minor => TriadQuality::Minor,
    }
}

fn mediant_degree(
    direction: Direction,
    interval: ChromaticInterval,
) -> Result<AlteredDegree, crate::TonalError> {
    let (number, alteration) = match (direction, interval) {
        (Direction::Up, ChromaticInterval::MinorThird) => (3, DegreeAlteration::Flat),
        (Direction::Up, ChromaticInterval::MajorThird) => (3, DegreeAlteration::Natural),
        (Direction::Down, ChromaticInterval::MinorThird) => (6, DegreeAlteration::Natural),
        (Direction::Down, ChromaticInterval::MajorThird) => (6, DegreeAlteration::Flat),
    };
    Ok(AlteredDegree::new(DegreeNumber::new(number)?, alteration))
}

fn spell_scale_related_pitch(
    context: TonalContext,
    degree: DegreeNumber,
    pitch_class: u8,
) -> SpelledPitchClass {
    let letter = context
        .tonic()
        .letter()
        .offset(degree.simple_number().saturating_sub(1));
    let displacement =
        (i16::from(pitch_class) - i16::from(letter.natural_pitch_class())).rem_euclid(12);
    let signed = match displacement {
        0..=2 => displacement as i8,
        10..=11 => displacement as i8 - 12,
        _ => return spell_pitch_class(pitch_class, EnharmonicPreference::Flats),
    };
    if let Some(accidental) = Accidental::from_semitones(signed) {
        return SpelledPitchClass::new(letter, accidental);
    }
    spell_pitch_class(pitch_class, EnharmonicPreference::Flats)
}

fn spell_pitch_class(value: u8, preference: EnharmonicPreference) -> SpelledPitchClass {
    let sharp = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let flat = [
        "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
    ];
    let table = match preference {
        EnharmonicPreference::Sharps => sharp,
        EnharmonicPreference::Flats => flat,
    };
    table[usize::from(value % 12)]
        .parse()
        .expect("built-in pitch spelling is valid")
}
