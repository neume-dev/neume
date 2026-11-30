//! Lawful editable views over package-owned tonal documents.
//!
//! A view edit changes only the focused notation. Tonal context, enharmonic
//! convention, realization policy, and retained derivation travel through the
//! optic as an explicit complement.

use std::collections::BTreeSet;
use std::fmt;

use neume_cat::instances::plr_groupoid::{PlrMor, Quality as PlrQuality, Triad as PlrTriad};
use neume_cat::registration::StableKey;
use neume_structure::{
    EntityId, ExtensionPayload, ModelContextRequirements, ModelRef, PackageRef, TheoryRef,
};
use neume_transform::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

use crate::{
    Accidental, AlteredDegree, ChordExtension, ChordSymbol, DegreeAlteration, DegreeNumber,
    EnharmonicPreference, KeyboardVoicingSpec, SpelledPitchClass, Suspension, TonalChord,
    TonalContext, TonalError, TonalSonority, TonalTransformPath, TriadQuality,
};

const VIEW_MODEL: &str = "neume.tonal.model.editable_views.v1";
const VIEW_THEORY: &str = "neume.tonal.theory";
const VIEW_THEORY_VERSION: &str = "1";
const VIEW_MODEL_ID: &str = "neume.tonal.model.twelve_tet";
const VIEW_MODEL_VERSION: &str = "1";

/// Whether a projection admits lawful replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionFidelity {
    /// The complete focus can be replaced while preserving its complement.
    LosslessEditable,
    /// The focus deliberately omits structure and is inspection-only.
    LossyReadOnly,
}

/// Projection or write-back diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TonalViewError {
    /// A relative spelling cannot be encoded within the package accidental
    /// bound.
    #[error("spelling {pitch} is not a bounded scale degree in {context:?}")]
    UnrepresentableSpelling {
        /// Spelling which could not be expressed.
        pitch: SpelledPitchClass,
        /// Context against which the spelling was interpreted.
        context: TonalContext,
    },
    /// A relative projection used a compound or out-of-context degree.
    #[error("relative view degree {0} is outside 1..=7")]
    InvalidRelativeDegree(DegreeNumber),
    /// Reconstructing a complete chord failed package validation.
    #[error(transparent)]
    Tonal(#[from] TonalError),
    /// Tonnetz positions cover only undecorated consonant triads.
    #[error("Tonnetz projection requires an undecorated major or minor triad")]
    TonnetzRequiresConsonantTriad,
    /// A spelling lift did not realize the projected PLR root.
    #[error("Tonnetz spelling {spelling} does not realize pitch class {pitch_class}")]
    TonnetzSpellingMismatch {
        /// Supplied exact root spelling.
        spelling: SpelledPitchClass,
        /// PLR root pitch class.
        pitch_class: u8,
    },
    /// A deliberately lossy projection rejected attempted write-back.
    #[error("lossy projection `{projection}` is read-only: {reason}")]
    ReadOnlyWriteBack {
        /// Stable projection label.
        projection: &'static str,
        /// Structure deliberately omitted from the projection.
        reason: String,
    },
}

/// Metadata that every editable tonal view must preserve exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalViewComplement {
    context: TonalContext,
    spelling: EnharmonicPreference,
    realization_policy: KeyboardVoicingSpec,
    derivation: Option<TonalTransformPath>,
}

impl TonalViewComplement {
    /// Construct the context retained around an editable tonal focus.
    #[must_use]
    pub const fn new(
        context: TonalContext,
        spelling: EnharmonicPreference,
        realization_policy: KeyboardVoicingSpec,
        derivation: Option<TonalTransformPath>,
    ) -> Self {
        Self {
            context,
            spelling,
            realization_policy,
            derivation,
        }
    }

    /// Tonal context used by relative views.
    #[must_use]
    pub const fn context(&self) -> TonalContext {
        self.context
    }

    /// Enharmonic convention retained for later structural operations.
    #[must_use]
    pub const fn spelling(&self) -> EnharmonicPreference {
        self.spelling
    }

    /// Package-owned realization policy retained across notation edits.
    #[must_use]
    pub const fn realization_policy(&self) -> &KeyboardVoicingSpec {
        &self.realization_policy
    }

    /// Exact derivation retained as provenance for the edited document.
    #[must_use]
    pub const fn derivation(&self) -> Option<&TonalTransformPath> {
        self.derivation.as_ref()
    }
}

/// One package-owned chord together with the metadata notation must not erase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalViewDocument {
    chord: TonalChord,
    complement: TonalViewComplement,
}

impl TonalViewDocument {
    /// Construct an editable tonal document.
    #[must_use]
    pub const fn new(chord: TonalChord, complement: TonalViewComplement) -> Self {
        Self { chord, complement }
    }

    /// Structural chord currently shown by a projection.
    #[must_use]
    pub const fn chord(&self) -> &TonalChord {
        &self.chord
    }

    /// Metadata preserved by every supported edit.
    #[must_use]
    pub const fn complement(&self) -> &TonalViewComplement {
        &self.complement
    }
}

/// Editable canonical chord-symbol focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordSymbolProjection(ChordSymbol);

impl ChordSymbolProjection {
    /// Construct a symbol focus from one structural chord.
    #[must_use]
    pub fn new(chord: TonalChord) -> Self {
        Self(chord.into())
    }

    /// Borrow the canonical notation value.
    #[must_use]
    pub const fn symbol(&self) -> &ChordSymbol {
        &self.0
    }

    /// Recover the canonical notation value.
    #[must_use]
    pub fn into_symbol(self) -> ChordSymbol {
        self.0
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> ProjectionFidelity {
        ProjectionFidelity::LosslessEditable
    }
}

impl From<TonalChord> for ChordSymbolProjection {
    fn from(value: TonalChord) -> Self {
        Self::new(value)
    }
}

/// Lawful optic focusing a tonal document as a canonical chord symbol.
#[derive(Clone, Debug)]
pub struct ChordSymbolOptic {
    declaration: FocusDeclaration,
}

impl ChordSymbolOptic {
    /// Construct the stable package-owned chord-symbol optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration(
                "neume.tonal.focus.chord_symbol",
                "chord_symbol_projection",
            ),
        }
    }
}

impl Default for ChordSymbolOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<TonalViewDocument, ChordSymbolProjection, TonalViewComplement>
    for ChordSymbolOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &TonalViewDocument,
    ) -> Result<(ChordSymbolProjection, TonalViewComplement), String> {
        Ok((
            ChordSymbolProjection::new(whole.chord.clone()),
            whole.complement.clone(),
        ))
    }

    fn rebuild(
        &self,
        focus: ChordSymbolProjection,
        complement: TonalViewComplement,
    ) -> Result<TonalViewDocument, String> {
        let chord = match focus.into_symbol().into_sonority() {
            TonalSonority::Chord(chord) => chord,
            TonalSonority::Polychord(_) => {
                return Err("a chord-symbol document cannot be replaced by a polychord".to_owned());
            }
        };
        Ok(TonalViewDocument::new(chord, complement))
    }
}

/// Root-independent chord structure carried by relative notation views.
///
/// Keeping every modifier in the focus makes Roman-numeral and Nashville
/// replacements lossless. The root and slash bass are represented separately
/// as context-relative degrees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalChordShape {
    quality: TriadQuality,
    extension: Option<ChordExtension>,
    alterations: BTreeSet<AlteredDegree>,
    omissions: BTreeSet<DegreeNumber>,
    added_tones: BTreeSet<AlteredDegree>,
    suspensions: BTreeSet<Suspension>,
}

impl TonalChordShape {
    /// Capture every root-independent field of a chord.
    #[must_use]
    pub fn from_chord(chord: &TonalChord) -> Self {
        Self {
            quality: chord.quality(),
            extension: chord.extension(),
            alterations: chord
                .alterations()
                .map(|(number, alteration)| AlteredDegree::new(number, alteration))
                .collect(),
            omissions: chord.omissions().collect(),
            added_tones: chord.added_tones().collect(),
            suspensions: chord.suspensions().collect(),
        }
    }

    /// Triadic quality retained by this shape.
    #[must_use]
    pub const fn quality(&self) -> TriadQuality {
        self.quality
    }

    /// Conventional extension retained by this shape.
    #[must_use]
    pub const fn extension(&self) -> Option<ChordExtension> {
        self.extension
    }

    /// Degree alterations in canonical order.
    pub fn alterations(&self) -> impl Iterator<Item = AlteredDegree> + '_ {
        self.alterations.iter().copied()
    }

    /// Omitted degrees in canonical order.
    pub fn omissions(&self) -> impl Iterator<Item = DegreeNumber> + '_ {
        self.omissions.iter().copied()
    }

    /// Added tones in canonical order.
    pub fn added_tones(&self) -> impl Iterator<Item = AlteredDegree> + '_ {
        self.added_tones.iter().copied()
    }

    /// Third-replacing suspensions in canonical order.
    pub fn suspensions(&self) -> impl Iterator<Item = Suspension> + '_ {
        self.suspensions.iter().copied()
    }

    fn rebuild(
        &self,
        root: SpelledPitchClass,
        bass: Option<SpelledPitchClass>,
    ) -> Result<TonalChord, TonalError> {
        let mut builder = TonalChord::builder(root, self.quality);
        if let Some(extension) = self.extension {
            builder = builder.extension(extension);
        }
        for alteration in &self.alterations {
            builder = builder.alter(*alteration);
        }
        for omission in &self.omissions {
            builder = builder.omit(*omission);
        }
        for addition in &self.added_tones {
            builder = builder.add_tone(*addition);
        }
        for suspension in &self.suspensions {
            builder = builder.suspend(*suspension);
        }
        if let Some(bass) = bass {
            builder = builder.bass(bass);
        }
        builder.build()
    }

    fn canonical_suffix(&self) -> String {
        let c = SpelledPitchClass::new(crate::DiatonicLetter::C, Accidental::Natural);
        let symbol = ChordSymbol::from(
            self.rebuild(c, None)
                .expect("a validated shape remains valid under a different root"),
        )
        .emit();
        symbol
            .strip_prefix('C')
            .expect("temporary chord has a C root")
            .to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RelativeChordProjection {
    root_degree: AlteredDegree,
    shape: TonalChordShape,
    bass_degree: Option<AlteredDegree>,
}

impl RelativeChordProjection {
    fn new(
        root_degree: AlteredDegree,
        shape: TonalChordShape,
        bass_degree: Option<AlteredDegree>,
    ) -> Result<Self, TonalViewError> {
        validate_relative_degree(root_degree.number())?;
        if let Some(bass) = bass_degree {
            validate_relative_degree(bass.number())?;
        }
        Ok(Self {
            root_degree,
            shape,
            bass_degree,
        })
    }

    fn from_document(document: &TonalViewDocument) -> Result<Self, TonalViewError> {
        let context = document.complement.context;
        Self::new(
            degree_for_spelling(context, document.chord.root())?,
            TonalChordShape::from_chord(&document.chord),
            document
                .chord
                .bass()
                .map(|bass| degree_for_spelling(context, bass))
                .transpose()?,
        )
    }

    fn rebuild(
        &self,
        complement: TonalViewComplement,
    ) -> Result<TonalViewDocument, TonalViewError> {
        let root = spell_context_degree(complement.context, self.root_degree)?;
        let bass = self
            .bass_degree
            .map(|degree| spell_context_degree(complement.context, degree))
            .transpose()?;
        Ok(TonalViewDocument::new(
            self.shape.rebuild(root, bass)?,
            complement,
        ))
    }
}

/// Complete, editable Roman-numeral projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RomanNumeralProjection(RelativeChordProjection);

impl RomanNumeralProjection {
    /// Construct a complete relative focus.
    pub fn new(
        root_degree: AlteredDegree,
        shape: TonalChordShape,
        bass_degree: Option<AlteredDegree>,
    ) -> Result<Self, TonalViewError> {
        RelativeChordProjection::new(root_degree, shape, bass_degree).map(Self)
    }

    /// Context-relative chord root.
    #[must_use]
    pub const fn root_degree(&self) -> AlteredDegree {
        self.0.root_degree
    }

    /// Complete root-independent chord structure.
    #[must_use]
    pub const fn shape(&self) -> &TonalChordShape {
        &self.0.shape
    }

    /// Context-relative slash bass, when present.
    #[must_use]
    pub const fn bass_degree(&self) -> Option<AlteredDegree> {
        self.0.bass_degree
    }

    /// Emit the complete Roman-numeral surface.
    #[must_use]
    pub fn emit(&self) -> String {
        let degree = self.root_degree();
        let upper = roman_number(degree.number());
        let numeral = if matches!(
            self.shape().quality(),
            TriadQuality::Minor | TriadQuality::Diminished
        ) {
            upper.to_ascii_lowercase()
        } else {
            upper.to_owned()
        };
        let (quality_mark, suffix) = roman_suffix(self.shape());
        let bass = self
            .bass_degree()
            .map(|degree| format!("/{degree}"))
            .unwrap_or_default();
        format!(
            "{}{numeral}{quality_mark}{suffix}{bass}",
            degree.alteration().symbol()
        )
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> ProjectionFidelity {
        ProjectionFidelity::LosslessEditable
    }
}

impl fmt::Display for RomanNumeralProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.emit())
    }
}

/// Complete, editable Nashville-number projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NashvilleNumberProjection(RelativeChordProjection);

impl NashvilleNumberProjection {
    /// Construct a complete relative focus.
    pub fn new(
        root_degree: AlteredDegree,
        shape: TonalChordShape,
        bass_degree: Option<AlteredDegree>,
    ) -> Result<Self, TonalViewError> {
        RelativeChordProjection::new(root_degree, shape, bass_degree).map(Self)
    }

    /// Context-relative chord root.
    #[must_use]
    pub const fn root_degree(&self) -> AlteredDegree {
        self.0.root_degree
    }

    /// Complete root-independent chord structure.
    #[must_use]
    pub const fn shape(&self) -> &TonalChordShape {
        &self.0.shape
    }

    /// Context-relative slash bass, when present.
    #[must_use]
    pub const fn bass_degree(&self) -> Option<AlteredDegree> {
        self.0.bass_degree
    }

    /// Emit the complete Nashville-number surface.
    #[must_use]
    pub fn emit(&self) -> String {
        let degree = self.root_degree();
        let bass = self
            .bass_degree()
            .map(|degree| format!("/{degree}"))
            .unwrap_or_default();
        format!(
            "{}{}{}{bass}",
            degree.alteration().symbol(),
            degree.number(),
            self.shape().canonical_suffix()
        )
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> ProjectionFidelity {
        ProjectionFidelity::LosslessEditable
    }
}

impl fmt::Display for NashvilleNumberProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.emit())
    }
}

/// Explicitly lossy and therefore read-only relative notation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadOnlyTonalProjection {
    projection: &'static str,
    label: String,
    reason: String,
    complement: TonalViewComplement,
}

impl ReadOnlyTonalProjection {
    /// Surface label that deliberately omits structural detail.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Explanation of the information omitted by this projection.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// Complement retained for inspection even though write-back is forbidden.
    #[must_use]
    pub const fn complement(&self) -> &TonalViewComplement {
        &self.complement
    }

    /// This projection is explicitly not an editable optic.
    #[must_use]
    pub const fn fidelity(&self) -> ProjectionFidelity {
        ProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back rather than guessing at omitted structure.
    pub fn write_back(
        &self,
        _edited_label: impl Into<String>,
    ) -> Result<TonalViewDocument, TonalViewError> {
        Err(TonalViewError::ReadOnlyWriteBack {
            projection: self.projection,
            reason: self.reason.clone(),
        })
    }
}

/// Lawful optic focusing complete Roman-numeral structure.
#[derive(Clone, Debug)]
pub struct RomanNumeralOptic {
    declaration: FocusDeclaration,
}

impl RomanNumeralOptic {
    /// Construct the stable package-owned Roman-numeral optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration(
                "neume.tonal.focus.roman_numeral",
                "roman_numeral_projection",
            ),
        }
    }

    /// Produce a compact triad-only label which cannot be written back.
    pub fn lossy_summary(
        &self,
        document: &TonalViewDocument,
    ) -> Result<ReadOnlyTonalProjection, TonalViewError> {
        let complete = RelativeChordProjection::from_document(document)?;
        let degree = complete.root_degree;
        let numeral = roman_number(degree.number());
        let numeral = if matches!(
            complete.shape.quality(),
            TriadQuality::Minor | TriadQuality::Diminished
        ) {
            numeral.to_ascii_lowercase()
        } else {
            numeral.to_owned()
        };
        Ok(ReadOnlyTonalProjection {
            projection: "roman_numeral_summary",
            label: format!("{}{numeral}", degree.alteration().symbol()),
            reason: "compact summary omits extension, modifiers, and slash bass".to_owned(),
            complement: document.complement.clone(),
        })
    }
}

impl Default for RomanNumeralOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<TonalViewDocument, RomanNumeralProjection, TonalViewComplement>
    for RomanNumeralOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &TonalViewDocument,
    ) -> Result<(RomanNumeralProjection, TonalViewComplement), String> {
        RelativeChordProjection::from_document(whole)
            .map(|focus| (RomanNumeralProjection(focus), whole.complement.clone()))
            .map_err(|error| error.to_string())
    }

    fn rebuild(
        &self,
        focus: RomanNumeralProjection,
        complement: TonalViewComplement,
    ) -> Result<TonalViewDocument, String> {
        focus
            .0
            .rebuild(complement)
            .map_err(|error| error.to_string())
    }
}

/// Lawful optic focusing complete Nashville-number structure.
#[derive(Clone, Debug)]
pub struct NashvilleNumberOptic {
    declaration: FocusDeclaration,
}

impl NashvilleNumberOptic {
    /// Construct the stable package-owned Nashville-number optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration(
                "neume.tonal.focus.nashville_number",
                "nashville_number_projection",
            ),
        }
    }

    /// Produce a compact triad-only label which cannot be written back.
    pub fn lossy_summary(
        &self,
        document: &TonalViewDocument,
    ) -> Result<ReadOnlyTonalProjection, TonalViewError> {
        let complete = RelativeChordProjection::from_document(document)?;
        let degree = complete.root_degree;
        Ok(ReadOnlyTonalProjection {
            projection: "nashville_number_summary",
            label: format!("{}{}", degree.alteration().symbol(), degree.number()),
            reason: "compact summary omits quality, extension, modifiers, and slash bass"
                .to_owned(),
            complement: document.complement.clone(),
        })
    }
}

impl Default for NashvilleNumberOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<TonalViewDocument, NashvilleNumberProjection, TonalViewComplement>
    for NashvilleNumberOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &TonalViewDocument,
    ) -> Result<(NashvilleNumberProjection, TonalViewComplement), String> {
        RelativeChordProjection::from_document(whole)
            .map(|focus| (NashvilleNumberProjection(focus), whole.complement.clone()))
            .map_err(|error| error.to_string())
    }

    fn rebuild(
        &self,
        focus: NashvilleNumberProjection,
        complement: TonalViewComplement,
    ) -> Result<TonalViewDocument, String> {
        focus
            .0
            .rebuild(complement)
            .map_err(|error| error.to_string())
    }
}

/// Exact complement retained around a PLR/Tonnetz vertex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonnetzViewComplement {
    source: EntityId,
    tonal: TonalViewComplement,
    graph_context: ExtensionPayload,
}

impl TonnetzViewComplement {
    /// Stable source identity retained across equivalent representations.
    #[must_use]
    pub const fn source(&self) -> EntityId {
        self.source
    }

    /// Tonal context, spelling policy, realization policy, and derivation.
    #[must_use]
    pub const fn tonal(&self) -> &TonalViewComplement {
        &self.tonal
    }

    /// Every graph/schema field not selected by the Tonnetz vertex.
    #[must_use]
    pub const fn graph_context(&self) -> &ExtensionPayload {
        &self.graph_context
    }
}

/// One consonant tonal chord with stable source and graph context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonnetzViewDocument {
    chord: TonalChord,
    source: EntityId,
    tonal: TonalViewComplement,
    graph_context: ExtensionPayload,
}

impl TonnetzViewDocument {
    /// Construct a document in the PLR groupoid's consonant-triad domain.
    pub fn new(
        chord: TonalChord,
        source: EntityId,
        tonal: TonalViewComplement,
        graph_context: ExtensionPayload,
    ) -> Result<Self, TonalViewError> {
        plr_position(&chord)?;
        Ok(Self {
            chord,
            source,
            tonal,
            graph_context,
        })
    }

    /// Exact spelling-aware tonal chord.
    #[must_use]
    pub const fn chord(&self) -> &TonalChord {
        &self.chord
    }

    /// Stable source identity.
    #[must_use]
    pub const fn source(&self) -> EntityId {
        self.source
    }

    /// Tonal metadata not selected by the Tonnetz focus.
    #[must_use]
    pub const fn tonal_complement(&self) -> &TonalViewComplement {
        &self.tonal
    }

    /// Unselected graph/schema context.
    #[must_use]
    pub const fn graph_context(&self) -> &ExtensionPayload {
        &self.graph_context
    }
}

/// Complete PLR/Tonnetz vertex with an exact Western spelling lift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TonnetzProjection {
    position: PlrTriad,
    root_spelling: SpelledPitchClass,
}

impl TonnetzProjection {
    /// Construct a typed Tonnetz position whose spelling realizes its root.
    pub fn new(
        position: PlrTriad,
        root_spelling: SpelledPitchClass,
    ) -> Result<Self, TonalViewError> {
        let realized = root_spelling.pitch_class().value() as u8;
        if realized != position.root {
            return Err(TonalViewError::TonnetzSpellingMismatch {
                spelling: root_spelling,
                pitch_class: position.root,
            });
        }
        Ok(Self {
            position,
            root_spelling,
        })
    }

    /// Typed PLR groupoid object.
    #[must_use]
    pub const fn position(self) -> PlrTriad {
        self.position
    }

    /// Exact root spelling lifting the pitch-class object.
    #[must_use]
    pub const fn root_spelling(self) -> SpelledPitchClass {
        self.root_spelling
    }

    /// PLR parallel edge incident to this vertex.
    #[must_use]
    pub fn parallel(self) -> PlrMor {
        PlrMor::p(self.position)
    }

    /// PLR leading-tone-exchange edge incident to this vertex.
    #[must_use]
    pub fn leading_tone_exchange(self) -> PlrMor {
        PlrMor::l(self.position)
    }

    /// PLR relative edge incident to this vertex.
    #[must_use]
    pub fn relative(self) -> PlrMor {
        PlrMor::r(self.position)
    }

    /// This spelling-aware projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(self) -> ProjectionFidelity {
        ProjectionFidelity::LosslessEditable
    }
}

/// Pitch-class-only Tonnetz summary which deliberately omits root spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonnetzPitchClassSummary {
    position: PlrTriad,
    complement: TonnetzViewComplement,
}

impl TonnetzPitchClassSummary {
    /// Typed PLR object without an enharmonic spelling lift.
    #[must_use]
    pub const fn position(&self) -> PlrTriad {
        self.position
    }

    /// Exact complement retained for inspection.
    #[must_use]
    pub const fn complement(&self) -> &TonnetzViewComplement {
        &self.complement
    }

    /// This spelling-forgetting projection is deliberately read-only.
    #[must_use]
    pub const fn fidelity(&self) -> ProjectionFidelity {
        ProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back instead of guessing an enharmonic spelling.
    pub fn write_back(&self, _edited: PlrTriad) -> Result<TonnetzViewDocument, TonalViewError> {
        Err(TonalViewError::ReadOnlyWriteBack {
            projection: "tonnetz_pitch_class",
            reason: "a PLR pitch-class vertex does not determine Western root spelling".to_owned(),
        })
    }
}

/// Lawful optic focusing an exact spelling-aware PLR/Tonnetz vertex.
#[derive(Clone, Debug)]
pub struct TonnetzOptic {
    declaration: FocusDeclaration,
}

impl TonnetzOptic {
    /// Construct the stable package-owned Tonnetz optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration(
                "neume.tonal.focus.tonnetz",
                "tonnetz_spelling_lift_projection",
            ),
        }
    }

    /// Produce an explicitly lossy pitch-class-only Tonnetz summary.
    pub fn pitch_class_summary(
        &self,
        document: &TonnetzViewDocument,
    ) -> Result<TonnetzPitchClassSummary, TonalViewError> {
        Ok(TonnetzPitchClassSummary {
            position: plr_position(&document.chord)?,
            complement: tonnetz_complement(document),
        })
    }
}

impl Default for TonnetzOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<TonnetzViewDocument, TonnetzProjection, TonnetzViewComplement>
    for TonnetzOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &TonnetzViewDocument,
    ) -> Result<(TonnetzProjection, TonnetzViewComplement), String> {
        let position = plr_position(&whole.chord).map_err(|error| error.to_string())?;
        TonnetzProjection::new(position, whole.chord.root())
            .map(|focus| (focus, tonnetz_complement(whole)))
            .map_err(|error| error.to_string())
    }

    fn rebuild(
        &self,
        focus: TonnetzProjection,
        complement: TonnetzViewComplement,
    ) -> Result<TonnetzViewDocument, String> {
        let quality = match focus.position.quality {
            PlrQuality::Major => TriadQuality::Major,
            PlrQuality::Minor => TriadQuality::Minor,
        };
        TonnetzViewDocument::new(
            TonalChord::new(focus.root_spelling, quality),
            complement.source,
            complement.tonal,
            complement.graph_context,
        )
        .map_err(|error| error.to_string())
    }
}

fn plr_position(chord: &TonalChord) -> Result<PlrTriad, TonalViewError> {
    let shape = TonalChordShape::from_chord(chord);
    if shape.extension().is_some()
        || shape.alterations().next().is_some()
        || shape.omissions().next().is_some()
        || shape.added_tones().next().is_some()
        || shape.suspensions().next().is_some()
        || chord.bass().is_some()
    {
        return Err(TonalViewError::TonnetzRequiresConsonantTriad);
    }
    let quality = match chord.quality() {
        TriadQuality::Major => PlrQuality::Major,
        TriadQuality::Minor => PlrQuality::Minor,
        _ => return Err(TonalViewError::TonnetzRequiresConsonantTriad),
    };
    Ok(PlrTriad::new(
        i32::from(chord.root().pitch_class().value() as u8),
        quality,
    ))
}

fn tonnetz_complement(document: &TonnetzViewDocument) -> TonnetzViewComplement {
    TonnetzViewComplement {
        source: document.source,
        tonal: document.tonal.clone(),
        graph_context: document.graph_context.clone(),
    }
}

fn validate_relative_degree(degree: DegreeNumber) -> Result<(), TonalViewError> {
    if degree.get() <= 7 {
        Ok(())
    } else {
        Err(TonalViewError::InvalidRelativeDegree(degree))
    }
}

fn degree_for_spelling(
    context: TonalContext,
    pitch: SpelledPitchClass,
) -> Result<AlteredDegree, TonalViewError> {
    let number = (pitch.letter().index() + 7 - context.tonic().letter().index()) % 7 + 1;
    let number = DegreeNumber::new(number).expect("letter distance is in 1..=7");
    let natural = AlteredDegree::new(number, DegreeAlteration::Natural);
    let expected = context
        .realize_degree(natural)
        .expect("simple contextual degree is valid");
    let actual = pitch.pitch_class().value() as u8;
    let alteration = bounded_displacement(actual, expected)
        .and_then(DegreeAlteration::from_semitones)
        .ok_or(TonalViewError::UnrepresentableSpelling { pitch, context })?;
    Ok(AlteredDegree::new(number, alteration))
}

fn spell_context_degree(
    context: TonalContext,
    degree: AlteredDegree,
) -> Result<SpelledPitchClass, TonalViewError> {
    validate_relative_degree(degree.number())?;
    let letter = context
        .tonic()
        .letter()
        .offset(degree.number().get().saturating_sub(1));
    let target = context.realize_degree(degree)?;
    let accidental = bounded_displacement(target, letter.natural_pitch_class())
        .and_then(Accidental::from_semitones)
        .ok_or(TonalViewError::UnrepresentableSpelling {
            pitch: SpelledPitchClass::new(letter, Accidental::Natural),
            context,
        })?;
    Ok(SpelledPitchClass::new(letter, accidental))
}

fn bounded_displacement(actual: u8, expected: u8) -> Option<i8> {
    let displacement = (i16::from(actual) - i16::from(expected)).rem_euclid(12);
    match displacement {
        0..=2 => Some(displacement as i8),
        10..=11 => Some(displacement as i8 - 12),
        _ => None,
    }
}

fn roman_number(number: DegreeNumber) -> &'static str {
    match number.get() {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        _ => unreachable!("relative degree was validated"),
    }
}

fn roman_suffix(shape: &TonalChordShape) -> (&'static str, String) {
    let suffix = shape.canonical_suffix();
    match shape.quality() {
        TriadQuality::Major | TriadQuality::Power => ("", suffix),
        TriadQuality::Minor => ("", suffix.strip_prefix('m').unwrap_or(&suffix).to_owned()),
        TriadQuality::Diminished if suffix.starts_with('ø') => ("", suffix),
        TriadQuality::Diminished => (
            "°",
            suffix.strip_prefix("dim").unwrap_or(&suffix).to_owned(),
        ),
        TriadQuality::Augmented => (
            "+",
            suffix.strip_prefix("aug").unwrap_or(&suffix).to_owned(),
        ),
    }
}

fn view_declaration(name: &str, focus_sort: &str) -> FocusDeclaration {
    FocusDeclaration::new(
        FocusName::new(name).expect("built-in focus name is valid"),
        StableKey::new(VIEW_MODEL).expect("built-in view-model key is valid"),
        view_sort(focus_sort),
        view_sort("view_complement"),
    )
}

fn view_sort(local_name: &str) -> TransformSort {
    let theory = TheoryRef::new(VIEW_THEORY, VIEW_THEORY_VERSION)
        .expect("built-in tonal theory identity is valid");
    let model = ModelRef::new(
        &theory,
        VIEW_MODEL_ID,
        VIEW_MODEL_VERSION,
        ModelContextRequirements::new(),
    )
    .expect("built-in tonal model identity is valid");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new(crate::TONAL_PACKAGE_ID, "1.0.0")
            .expect("built-in tonal package identity is valid"),
        &model,
        TransformSortName::new(local_name).expect("built-in view sort name is valid"),
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_structure::{EntityId, ExtensionField, ExtensionKey, ExtensionValue};
    use neume_transform::FocusRegistry;

    use super::*;
    use crate::{MidiRange, TonalMode};

    fn test_tonal_complement() -> TonalViewComplement {
        TonalViewComplement::new(
            TonalContext::new(
                "C".parse::<SpelledPitchClass>().expect("spelling is valid"),
                TonalMode::Major,
            ),
            EnharmonicPreference::Sharps,
            KeyboardVoicingSpec::close(MidiRange::new(43, 88).expect("range is valid")),
            None,
        )
    }

    fn test_graph_context(value: u64) -> ExtensionPayload {
        ExtensionPayload::from_fields([ExtensionField::new(
            ExtensionKey::new("neume.tonal.test.tonnetz.context").expect("key is valid"),
            ExtensionValue::Count(value),
        )])
        .expect("field is unique")
    }

    fn test_document(
        spelling: &str,
        quality: TriadQuality,
        identity: &[u8],
        context: u64,
    ) -> TonnetzViewDocument {
        TonnetzViewDocument::new(
            TonalChord::new(
                spelling
                    .parse::<SpelledPitchClass>()
                    .expect("spelling is valid"),
                quality,
            ),
            EntityId::from_canonical_slice(identity),
            test_tonal_complement(),
            test_graph_context(context),
        )
        .expect("plain consonant triad is in the Tonnetz")
    }

    #[test]
    fn tonnetz_view_certifies_laws_and_preserves_source_and_unselected_context() {
        let subjects = [
            test_document("C", TriadQuality::Major, b"c-major-source", 17),
            test_document("Eb", TriadQuality::Minor, b"eb-minor-source", 29),
        ];
        let replacements = [
            TonnetzProjection::new(
                PlrTriad::new(6, PlrQuality::Major),
                "F#".parse::<SpelledPitchClass>()
                    .expect("spelling is valid"),
            )
            .expect("spelling lifts the PLR root"),
            TonnetzProjection::new(
                PlrTriad::new(8, PlrQuality::Minor),
                "Ab".parse::<SpelledPitchClass>()
                    .expect("spelling is valid"),
            )
            .expect("spelling lifts the PLR root"),
        ];
        let mut registry = FocusRegistry::new();
        let registration = registry
            .certify_and_register(Arc::new(TonnetzOptic::new()), &subjects, &replacements)
            .expect("bounded GetPut, PutGet, PutPut, and complement laws hold");

        assert_eq!(registration.certificate().checked_subjects(), 2);
        assert_eq!(registration.certificate().checked_replacements(), 2);
        for subject in subjects {
            for replacement in &replacements {
                let edited = registry
                    .replace(&registration, &subject, *replacement)
                    .expect("supported Tonnetz edit succeeds");
                assert_eq!(edited.source(), subject.source());
                assert_eq!(edited.graph_context(), subject.graph_context());
                assert_eq!(edited.tonal_complement(), subject.tonal_complement());
                assert_eq!(
                    registry
                        .get(&registration, &edited)
                        .expect("typed PLR object and spelling recover the focus"),
                    *replacement
                );
            }
        }
    }

    #[test]
    fn tonnetz_edges_are_typed_and_pitch_class_only_summary_is_read_only() {
        let subject = test_document("Cb", TriadQuality::Major, b"cb-major-source", 41);
        let optic = TonnetzOptic::new();
        let focus = TonnetzProjection::new(
            PlrTriad::new(11, PlrQuality::Major),
            "Cb".parse::<SpelledPitchClass>()
                .expect("spelling is valid"),
        )
        .expect("spelling lifts the PLR root");
        assert_eq!(focus.parallel().src, focus.position());
        assert_eq!(focus.leading_tone_exchange().src, focus.position());
        assert_eq!(focus.relative().src, focus.position());

        let summary = optic
            .pitch_class_summary(&subject)
            .expect("summary can inspect a Tonnetz document");
        assert_eq!(summary.fidelity(), ProjectionFidelity::LossyReadOnly);
        assert_eq!(summary.complement().source(), subject.source());
        assert!(matches!(
            summary.write_back(PlrTriad::new(11, PlrQuality::Minor)),
            Err(TonalViewError::ReadOnlyWriteBack {
                projection: "tonnetz_pitch_class",
                ..
            })
        ));
    }
}
