//! Typed Western chord and sonority structure.

use std::collections::BTreeSet;

use neume_cat::instances::twelve_tet::PitchClass12;

use crate::{AlteredDegree, DegreeAlteration, DegreeNumber, SpelledPitchClass};

/// Package-owned triadic quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriadQuality {
    /// Major third and perfect fifth.
    Major,
    /// Minor third and perfect fifth.
    Minor,
    /// Minor third and diminished fifth.
    Diminished,
    /// Major third and augmented fifth.
    Augmented,
    /// Root and perfect fifth, with no third.
    Power,
}

/// Quality of the seventh in a stacked extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeventhQuality {
    /// Diminished seventh.
    Diminished,
    /// Minor seventh.
    Minor,
    /// Major seventh.
    Major,
}

/// Highest member of a tertian extension stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExtensionLevel {
    /// Seventh.
    Seventh,
    /// Ninth, implying seventh.
    Ninth,
    /// Eleventh, implying seventh and ninth.
    Eleventh,
    /// Thirteenth, implying seventh, ninth, and eleventh.
    Thirteenth,
}

impl ExtensionLevel {
    /// Written degree number.
    #[must_use]
    pub const fn degree(self) -> u8 {
        match self {
            Self::Seventh => 7,
            Self::Ninth => 9,
            Self::Eleventh => 11,
            Self::Thirteenth => 13,
        }
    }
}

/// Conventional chord extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordExtension {
    /// Added sixth without an implied seventh.
    Sixth,
    /// Tertian stack through the named level.
    Stacked {
        /// Highest implied extension.
        level: ExtensionLevel,
        /// Quality of the seventh in the stack.
        seventh: SeventhQuality,
    },
}

/// Replacement of the chordal third.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Suspension {
    /// Replace the third with degree 2.
    Second,
    /// Replace the third with degree 4.
    Fourth,
}

impl Suspension {
    pub(crate) const fn degree(self) -> u8 {
        match self {
            Self::Second => 2,
            Self::Fourth => 4,
        }
    }
}

/// Strict Western-tonal construction or notation diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TonalError {
    /// Pitch spelling is outside A to G with at most a double accidental.
    #[error("invalid Western pitch spelling `{0}`")]
    InvalidPitchSpelling(String),
    /// Degree lies outside the structural package bound 1 to 15.
    #[error("degree {0} is outside 1..=15")]
    InvalidDegree(u8),
    /// Contextual scale degrees must be simple 1 to 7.
    #[error("contextual scale degree {0} is outside 1..=7")]
    InvalidScaleDegree(DegreeNumber),
    /// A root-equivalent degree cannot be altered, added, or omitted.
    #[error("root-equivalent degree {0} cannot be used as a chord modifier")]
    RootDegreeModification(DegreeNumber),
    /// One modifier was supplied more than once.
    #[error("duplicate {kind} modifier for degree {degree}")]
    DuplicateModifier {
        /// Modifier family.
        kind: &'static str,
        /// Repeated degree.
        degree: AlteredDegree,
    },
    /// An omission names a degree absent before modifiers.
    #[error("cannot omit absent degree {0}")]
    OmissionOfAbsentDegree(DegreeNumber),
    /// One degree is simultaneously omitted and otherwise modified.
    #[error("omission of degree {degree} conflicts with {modifier}")]
    OmissionConflict {
        /// Conflicting degree.
        degree: DegreeNumber,
        /// Other modifier.
        modifier: &'static str,
    },
    /// A suspension and explicit third cannot coexist.
    #[error("a suspension conflicts with explicit degree 3")]
    SuspensionThirdConflict,
    /// Extension is unsupported for its triadic quality.
    #[error("extension {extension:?} is incompatible with {quality:?}")]
    IncompatibleExtension {
        /// Triadic quality.
        quality: TriadQuality,
        /// Requested extension.
        extension: ChordExtension,
    },
    /// A degree cannot be represented with at most a double accidental.
    #[error("degree {degree} above {root} needs an accidental beyond the package bound")]
    UnspellableDegree {
        /// Spelled chord root.
        root: SpelledPitchClass,
        /// Requested degree.
        degree: AlteredDegree,
    },
    /// Analysis has no interpretation records.
    #[error("an analyzed sonority needs at least one contextual interpretation")]
    MissingAnalysis,
    /// The same contextual interpretation was repeated.
    #[error("duplicate contextual interpretation")]
    DuplicateAnalysis,
    /// Contextual analysis does not match the selected sonority root.
    #[error("contextual analysis root does not match the selected sonority layer")]
    AnalysisRootMismatch,
    /// Analysis subject does not exist on this sonority shape.
    #[error("contextual analysis selects a nonexistent sonority layer")]
    InvalidAnalysisSubject,
    /// Declared inversion degree and slash bass disagree.
    #[error("contextual inversion does not match the chord's explicit slash bass")]
    AnalysisBassMismatch,
}

/// One spelling-aware Western tonal chord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalChord {
    root: SpelledPitchClass,
    quality: TriadQuality,
    extension: Option<ChordExtension>,
    alterations: BTreeSet<AlteredDegree>,
    omissions: BTreeSet<DegreeNumber>,
    added_tones: BTreeSet<AlteredDegree>,
    suspensions: BTreeSet<Suspension>,
    bass: Option<SpelledPitchClass>,
}

impl TonalChord {
    /// Construct an unmodified triad or power chord.
    #[must_use]
    pub fn new(root: SpelledPitchClass, quality: TriadQuality) -> Self {
        Self {
            root,
            quality,
            extension: None,
            alterations: BTreeSet::new(),
            omissions: BTreeSet::new(),
            added_tones: BTreeSet::new(),
            suspensions: BTreeSet::new(),
            bass: None,
        }
    }

    /// Begin strict construction.
    #[must_use]
    pub fn builder(root: SpelledPitchClass, quality: TriadQuality) -> TonalChordBuilder {
        TonalChordBuilder::new(root, quality)
    }

    /// Spelled root.
    #[must_use]
    pub const fn root(&self) -> SpelledPitchClass {
        self.root
    }

    /// Triadic quality.
    #[must_use]
    pub const fn quality(&self) -> TriadQuality {
        self.quality
    }

    /// Optional extension.
    #[must_use]
    pub const fn extension(&self) -> Option<ChordExtension> {
        self.extension
    }

    /// Degree alterations in canonical order.
    pub fn alterations(&self) -> impl Iterator<Item = (DegreeNumber, DegreeAlteration)> + '_ {
        self.alterations
            .iter()
            .map(|degree| (degree.number(), degree.alteration()))
    }

    /// Omitted degrees.
    pub fn omissions(&self) -> impl Iterator<Item = DegreeNumber> + '_ {
        self.omissions.iter().copied()
    }

    /// Independently added tones.
    pub fn added_tones(&self) -> impl Iterator<Item = AlteredDegree> + '_ {
        self.added_tones.iter().copied()
    }

    /// Third-replacing suspensions.
    pub fn suspensions(&self) -> impl Iterator<Item = Suspension> + '_ {
        self.suspensions.iter().copied()
    }

    /// Explicit slash bass.
    #[must_use]
    pub const fn bass(&self) -> Option<SpelledPitchClass> {
        self.bass
    }

    /// Final structural chord degrees after quality, extension, replacement,
    /// alteration, omission, and addition.
    #[must_use]
    pub fn degrees(&self) -> BTreeSet<AlteredDegree> {
        let mut degrees = quality_degrees(self.quality);
        if let Some(extension) = self.extension {
            extend_degrees(&mut degrees, extension);
        }
        if !self.suspensions.is_empty() {
            remove_degree(&mut degrees, degree_number(3));
            degrees.extend(
                self.suspensions
                    .iter()
                    .map(|suspension| natural_degree(suspension.degree())),
            );
        }
        for degree in &self.alterations {
            remove_degree(&mut degrees, degree.number());
        }
        for degree in &self.alterations {
            degrees.insert(*degree);
        }
        for omission in &self.omissions {
            remove_degree(&mut degrees, *omission);
        }
        degrees.extend(&self.added_tones);
        degrees
    }

    /// Realize separately into the explicit 12-TET model.
    #[must_use]
    pub fn realize(&self) -> PitchClassRealization {
        PitchClassRealization {
            layers: vec![PitchClassLayer::from_chord(self)],
            bass: self.bass.map(|bass| bass.pitch_class().value() as u8),
        }
    }
}

/// Builder retaining duplicate/conflicting input until strict validation.
#[derive(Clone, Debug)]
pub struct TonalChordBuilder {
    root: SpelledPitchClass,
    quality: TriadQuality,
    extension: Option<ChordExtension>,
    alterations: Vec<AlteredDegree>,
    omissions: Vec<DegreeNumber>,
    added_tones: Vec<AlteredDegree>,
    suspensions: Vec<Suspension>,
    bass: Option<SpelledPitchClass>,
}

impl TonalChordBuilder {
    fn new(root: SpelledPitchClass, quality: TriadQuality) -> Self {
        Self {
            root,
            quality,
            extension: None,
            alterations: Vec::new(),
            omissions: Vec::new(),
            added_tones: Vec::new(),
            suspensions: Vec::new(),
            bass: None,
        }
    }

    /// Set one conventional extension.
    #[must_use]
    pub fn extension(mut self, extension: ChordExtension) -> Self {
        self.extension = Some(extension);
        self
    }

    /// Alter (or imply) one degree.
    #[must_use]
    pub fn alter(mut self, degree: AlteredDegree) -> Self {
        self.alterations.push(degree);
        self
    }

    /// Omit one otherwise implied degree.
    #[must_use]
    pub fn omit(mut self, degree: DegreeNumber) -> Self {
        self.omissions.push(degree);
        self
    }

    /// Add one tone without implying intervening extensions.
    #[must_use]
    pub fn add_tone(mut self, degree: AlteredDegree) -> Self {
        self.added_tones.push(degree);
        self
    }

    /// Replace the third with a suspension degree.
    #[must_use]
    pub fn suspend(mut self, suspension: Suspension) -> Self {
        self.suspensions.push(suspension);
        self
    }

    /// Set an explicit slash bass; it need not be a chord tone.
    #[must_use]
    pub fn bass(mut self, bass: SpelledPitchClass) -> Self {
        self.bass = Some(bass);
        self
    }

    /// Validate and construct the chord.
    pub fn build(self) -> Result<TonalChord, TonalError> {
        if let Some(extension) = self.extension {
            validate_extension(self.quality, extension)?;
        }
        let mut alterations = BTreeSet::new();
        for degree in self.alterations {
            reject_root_modifier(degree.number())?;
            if !alterations.insert(degree) {
                return Err(TonalError::DuplicateModifier {
                    kind: "alteration",
                    degree,
                });
            }
        }
        let mut added_tones = BTreeSet::new();
        for degree in self.added_tones {
            reject_root_modifier(degree.number())?;
            if !added_tones.insert(degree) {
                return Err(TonalError::DuplicateModifier {
                    kind: "added-tone",
                    degree,
                });
            }
        }
        let mut suspensions = BTreeSet::new();
        for suspension in self.suspensions {
            if !suspensions.insert(suspension) {
                return Err(TonalError::DuplicateModifier {
                    kind: "suspension",
                    degree: natural_degree(suspension.degree()),
                });
            }
        }
        if !suspensions.is_empty()
            && (alterations
                .iter()
                .any(|degree| degree.number().simple_number() == 3)
                || added_tones
                    .iter()
                    .any(|degree| degree.number().simple_number() == 3))
        {
            return Err(TonalError::SuspensionThirdConflict);
        }

        let mut implied = quality_degrees(self.quality);
        if let Some(extension) = self.extension {
            extend_degrees(&mut implied, extension);
        }
        let mut omissions = BTreeSet::new();
        for omission in self.omissions {
            reject_root_modifier(omission)?;
            if !omissions.insert(omission) {
                return Err(TonalError::DuplicateModifier {
                    kind: "omission",
                    degree: AlteredDegree::new(omission, DegreeAlteration::Natural),
                });
            }
            if !implied.iter().any(|degree| degree.number() == omission) {
                return Err(TonalError::OmissionOfAbsentDegree(omission));
            }
            if alterations.iter().any(|degree| degree.number() == omission) {
                return Err(TonalError::OmissionConflict {
                    degree: omission,
                    modifier: "alteration",
                });
            }
            if added_tones.iter().any(|degree| degree.number() == omission) {
                return Err(TonalError::OmissionConflict {
                    degree: omission,
                    modifier: "added tone",
                });
            }
            if !suspensions.is_empty() && omission.simple_number() == 3 {
                return Err(TonalError::SuspensionThirdConflict);
            }
        }
        Ok(TonalChord {
            root: self.root,
            quality: self.quality,
            extension: self.extension,
            alterations,
            omissions,
            added_tones,
            suspensions,
            bass: self.bass,
        })
    }
}

/// Two simultaneously asserted chord structures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Polychord {
    lower: TonalChord,
    upper: TonalChord,
}

impl Polychord {
    /// Construct lower and upper chord layers.
    #[must_use]
    pub const fn new(lower: TonalChord, upper: TonalChord) -> Self {
        Self { lower, upper }
    }

    /// Lower chord layer.
    #[must_use]
    pub const fn lower(&self) -> &TonalChord {
        &self.lower
    }

    /// Upper chord layer.
    #[must_use]
    pub const fn upper(&self) -> &TonalChord {
        &self.upper
    }

    /// Realize both layers while retaining their structural distinction.
    #[must_use]
    pub fn realize(&self) -> PitchClassRealization {
        PitchClassRealization {
            layers: vec![
                PitchClassLayer::from_chord(&self.lower),
                PitchClassLayer::from_chord(&self.upper),
            ],
            bass: self
                .lower
                .bass()
                .or_else(|| self.upper.bass())
                .map(|bass| bass.pitch_class().value() as u8),
        }
    }
}

/// Chord or two-layer polychord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TonalSonority {
    /// One chord structure.
    Chord(TonalChord),
    /// Two simultaneous chord structures.
    Polychord(Polychord),
}

impl TonalSonority {
    /// Realize pitch classes separately from spelling and analysis.
    #[must_use]
    pub fn realize(&self) -> PitchClassRealization {
        match self {
            Self::Chord(chord) => chord.realize(),
            Self::Polychord(polychord) => polychord.realize(),
        }
    }

    pub(crate) const fn selected_chord(
        &self,
        subject: crate::AnalysisSubject,
    ) -> Option<&TonalChord> {
        match (self, subject) {
            (Self::Chord(chord), crate::AnalysisSubject::Whole) => Some(chord),
            (Self::Polychord(polychord), crate::AnalysisSubject::Lower) => Some(polychord.lower()),
            (Self::Polychord(polychord), crate::AnalysisSubject::Upper) => Some(polychord.upper()),
            _ => None,
        }
    }
}

impl From<TonalChord> for TonalSonority {
    fn from(value: TonalChord) -> Self {
        Self::Chord(value)
    }
}

impl From<Polychord> for TonalSonority {
    fn from(value: Polychord) -> Self {
        Self::Polychord(value)
    }
}

/// One realized polychord layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PitchClassLayer {
    /// Root pitch class.
    pub root: u8,
    /// Duplicate-free pitch classes.
    pub tones: BTreeSet<u8>,
}

impl PitchClassLayer {
    fn from_chord(chord: &TonalChord) -> Self {
        let root = chord.root.pitch_class().value() as u8;
        let tones = chord
            .degrees()
            .into_iter()
            .map(|degree| {
                (i16::from(root)
                    + i16::from(degree.default_semitones())
                    + i16::from(degree.alteration().semitones()))
                .rem_euclid(12) as u8
            })
            .collect();
        Self { root, tones }
    }
}

/// 12-TET realization kept separate from spelling-aware structure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PitchClassRealization {
    /// Ordered structural layers.
    pub layers: Vec<PitchClassLayer>,
    /// Optional explicit bass pitch class.
    pub bass: Option<u8>,
}

impl PitchClassRealization {
    /// Union of all layer pitch classes.
    #[must_use]
    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        self.layers
            .iter()
            .flat_map(|layer| layer.tones.iter().copied())
            .collect()
    }

    /// Expose a 12-TET pitch-class wrapper for a realized integer.
    #[must_use]
    pub fn typed_pitch_class(value: u8) -> PitchClass12 {
        PitchClass12::new(u32::from(value))
    }
}

fn validate_extension(quality: TriadQuality, extension: ChordExtension) -> Result<(), TonalError> {
    let valid = matches!(
        (quality, extension),
        (
            TriadQuality::Major | TriadQuality::Minor,
            ChordExtension::Sixth
        ) | (
            TriadQuality::Major | TriadQuality::Minor | TriadQuality::Augmented,
            ChordExtension::Stacked {
                seventh: SeventhQuality::Minor | SeventhQuality::Major,
                ..
            },
        ) | (
            TriadQuality::Diminished,
            ChordExtension::Stacked {
                seventh: SeventhQuality::Diminished | SeventhQuality::Minor,
                ..
            },
        )
    );
    if valid {
        Ok(())
    } else {
        Err(TonalError::IncompatibleExtension { quality, extension })
    }
}

fn reject_root_modifier(number: DegreeNumber) -> Result<(), TonalError> {
    if number.simple_number() == 1 {
        Err(TonalError::RootDegreeModification(number))
    } else {
        Ok(())
    }
}

fn quality_degrees(quality: TriadQuality) -> BTreeSet<AlteredDegree> {
    let mut degrees = BTreeSet::from([natural_degree(1), natural_degree(5)]);
    match quality {
        TriadQuality::Major => {
            degrees.insert(natural_degree(3));
        }
        TriadQuality::Minor => {
            degrees.insert(altered_degree(3, DegreeAlteration::Flat));
        }
        TriadQuality::Diminished => {
            degrees.insert(altered_degree(3, DegreeAlteration::Flat));
            degrees.remove(&natural_degree(5));
            degrees.insert(altered_degree(5, DegreeAlteration::Flat));
        }
        TriadQuality::Augmented => {
            degrees.insert(natural_degree(3));
            degrees.remove(&natural_degree(5));
            degrees.insert(altered_degree(5, DegreeAlteration::Sharp));
        }
        TriadQuality::Power => {}
    }
    degrees
}

fn extend_degrees(degrees: &mut BTreeSet<AlteredDegree>, extension: ChordExtension) {
    match extension {
        ChordExtension::Sixth => {
            degrees.insert(natural_degree(6));
        }
        ChordExtension::Stacked { level, seventh } => {
            degrees.insert(altered_degree(
                7,
                match seventh {
                    SeventhQuality::Diminished => DegreeAlteration::DoubleFlat,
                    SeventhQuality::Minor => DegreeAlteration::Flat,
                    SeventhQuality::Major => DegreeAlteration::Natural,
                },
            ));
            if level >= ExtensionLevel::Ninth {
                degrees.insert(natural_degree(9));
            }
            if level >= ExtensionLevel::Eleventh {
                degrees.insert(natural_degree(11));
            }
            if level >= ExtensionLevel::Thirteenth {
                degrees.insert(natural_degree(13));
            }
        }
    }
}

fn remove_degree(degrees: &mut BTreeSet<AlteredDegree>, number: DegreeNumber) {
    degrees.retain(|degree| degree.number() != number);
}

fn degree_number(value: u8) -> DegreeNumber {
    DegreeNumber::new(value).expect("internal degree is in 1..=15")
}

fn natural_degree(value: u8) -> AlteredDegree {
    altered_degree(value, DegreeAlteration::Natural)
}

fn altered_degree(value: u8, alteration: DegreeAlteration) -> AlteredDegree {
    AlteredDegree::new(degree_number(value), alteration)
}
