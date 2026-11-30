//! Lawful set-class and ordered-series structural views.
//!
//! Editable focuses use typed carrier values directly. Canonical forms are
//! never emitted as strings and reparsed.

use neume_cat::registration::StableKey;
use neume_structure::{
    DiagramId, EntityId, ExtensionPayload, ModelContextRequirements, ModelRef, PackageRef,
    TheoryRef,
};
use neume_transform::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

use crate::{IntervalClassVector, OrderedSeries, PitchClassSet, SerialError};

const VIEW_MODEL: &str = "neume.serial.model.schema_views.v1";

/// Whether a serial projection admits lawful replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerialProjectionFidelity {
    /// Complete typed structure supports replacement.
    LosslessEditable,
    /// The projection discarded information and is inspection-only.
    LossyReadOnly,
}

/// Stable source identities preserved independently from focused values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerialSourceIdentities {
    document: DiagramId,
    entities: Vec<EntityId>,
}

impl SerialSourceIdentities {
    /// Construct unique entity identities under one stable document identity.
    pub fn new(
        document: DiagramId,
        entities: impl IntoIterator<Item = EntityId>,
    ) -> Result<Self, SerialViewError> {
        let entities = entities.into_iter().collect::<Vec<_>>();
        if entities
            .iter()
            .enumerate()
            .any(|(index, entity)| entities[..index].contains(entity))
        {
            return Err(SerialViewError::DuplicateSourceIdentity);
        }
        Ok(Self { document, entities })
    }

    /// Stable source-document identity.
    #[must_use]
    pub const fn document(&self) -> DiagramId {
        self.document
    }

    /// Stable identities paired with canonical members or ordered positions.
    #[must_use]
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }
}

/// Concrete embedding retained around a canonical set-class focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetClassEmbedding {
    /// Transpose the canonical prime form.
    Transposition {
        /// Pitch-class displacement modulo twelve.
        amount: u8,
    },
    /// Invert the canonical prime form about a pitch-class sum.
    Inversion {
        /// Pitch-class sum modulo twelve.
        axis: u8,
    },
}

impl SetClassEmbedding {
    /// Apply this exact embedding to a canonical prime form.
    #[must_use]
    pub fn apply(self, prime: PitchClassSet) -> PitchClassSet {
        match self {
            Self::Transposition { amount } => prime.transpose(amount),
            Self::Inversion { axis } => prime.invert(axis),
        }
    }
}

/// Complement preserved around a canonical set-class focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetClassViewComplement {
    embedding: SetClassEmbedding,
    sources: SerialSourceIdentities,
    context: ExtensionPayload,
}

impl SetClassViewComplement {
    /// Exact embedding from canonical class to concrete source set.
    #[must_use]
    pub const fn embedding(&self) -> SetClassEmbedding {
        self.embedding
    }

    /// Stable identities untouched by focus edits.
    #[must_use]
    pub const fn sources(&self) -> &SerialSourceIdentities {
        &self.sources
    }

    /// Every schema extension not selected by the focus.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// One concrete pitch-class set with its stable identity and schema context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetClassViewDocument {
    set: PitchClassSet,
    embedding: SetClassEmbedding,
    sources: SerialSourceIdentities,
    context: ExtensionPayload,
}

impl SetClassViewDocument {
    /// Construct a document and retain a deterministic concrete embedding.
    pub fn new(
        set: PitchClassSet,
        sources: SerialSourceIdentities,
        context: ExtensionPayload,
    ) -> Result<Self, SerialViewError> {
        validate_cardinality(set.len(), sources.entities.len())?;
        let prime = prime_set(set)?;
        let embedding =
            find_embedding(prime, set).ok_or(SerialViewError::MissingSetClassEmbedding)?;
        Ok(Self {
            set,
            embedding,
            sources,
            context,
        })
    }

    /// Concrete pitch-class set.
    #[must_use]
    pub const fn set(&self) -> PitchClassSet {
        self.set
    }

    /// Exact embedding retained for future class edits.
    #[must_use]
    pub const fn embedding(&self) -> SetClassEmbedding {
        self.embedding
    }

    /// Stable source identities.
    #[must_use]
    pub const fn sources(&self) -> &SerialSourceIdentities {
        &self.sources
    }

    /// Unselected open schema context.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// Complete canonical set-class focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetClassProjection {
    prime_form: PitchClassSet,
}

impl SetClassProjection {
    /// Construct a focus from a set already in canonical prime form.
    pub fn new(prime_form: PitchClassSet) -> Result<Self, SerialViewError> {
        let canonical = prime_set(prime_form)?;
        if canonical != prime_form {
            return Err(SerialViewError::NonCanonicalSetClass {
                supplied: prime_form,
                canonical,
            });
        }
        Ok(Self { prime_form })
    }

    /// Canonical Tn/TnI prime-form carrier.
    #[must_use]
    pub const fn prime_form(self) -> PitchClassSet {
        self.prime_form
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(self) -> SerialProjectionFidelity {
        SerialProjectionFidelity::LosslessEditable
    }
}

/// Complement preserved around an ordered-series focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesViewComplement {
    sources: SerialSourceIdentities,
    context: ExtensionPayload,
}

impl SeriesViewComplement {
    /// Stable positional identities untouched by series edits.
    #[must_use]
    pub const fn sources(&self) -> &SerialSourceIdentities {
        &self.sources
    }

    /// Every schema extension not selected by the focus.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// One ordered series with stable positional identity and schema context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesViewDocument {
    series: OrderedSeries,
    sources: SerialSourceIdentities,
    context: ExtensionPayload,
}

impl SeriesViewDocument {
    /// Construct a document whose positional identities match its series.
    pub fn new(
        series: OrderedSeries,
        sources: SerialSourceIdentities,
        context: ExtensionPayload,
    ) -> Result<Self, SerialViewError> {
        validate_cardinality(series.len(), sources.entities.len())?;
        Ok(Self {
            series,
            sources,
            context,
        })
    }

    /// Ordered pitch-class series.
    #[must_use]
    pub const fn series(&self) -> &OrderedSeries {
        &self.series
    }

    /// Stable positional source identities.
    #[must_use]
    pub const fn sources(&self) -> &SerialSourceIdentities {
        &self.sources
    }

    /// Unselected open schema context.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// Complete ordered-series focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesProjection {
    series: OrderedSeries,
}

impl SeriesProjection {
    /// Construct a typed ordered-series focus.
    #[must_use]
    pub const fn new(series: OrderedSeries) -> Self {
        Self { series }
    }

    /// Exact ordered pitch-class series.
    #[must_use]
    pub const fn series(&self) -> &OrderedSeries {
        &self.series
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> SerialProjectionFidelity {
        SerialProjectionFidelity::LosslessEditable
    }
}

/// Lossy interval-vector set-class summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntervalVectorSummary {
    vector: IntervalClassVector,
    complement: SetClassViewComplement,
}

impl IntervalVectorSummary {
    /// Derived interval-class counts.
    #[must_use]
    pub const fn vector(&self) -> IntervalClassVector {
        self.vector
    }

    /// Exact complement retained for inspection.
    #[must_use]
    pub const fn complement(&self) -> &SetClassViewComplement {
        &self.complement
    }

    /// This many-to-one analysis is deliberately read-only.
    #[must_use]
    pub const fn fidelity(&self) -> SerialProjectionFidelity {
        SerialProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back instead of selecting an arbitrary Z-related class.
    pub fn write_back(
        &self,
        _edited: IntervalClassVector,
    ) -> Result<SetClassViewDocument, SerialViewError> {
        Err(SerialViewError::ReadOnlyWriteBack {
            projection: "interval_class_vector",
            reason: "an interval vector does not uniquely determine a set class".to_owned(),
        })
    }
}

/// Lossy unordered aggregate summary of an ordered series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesAggregateSummary {
    aggregate: PitchClassSet,
    complement: SeriesViewComplement,
}

impl SeriesAggregateSummary {
    /// Unordered pitch-class aggregate.
    #[must_use]
    pub const fn aggregate(&self) -> PitchClassSet {
        self.aggregate
    }

    /// Exact complement retained for inspection.
    #[must_use]
    pub const fn complement(&self) -> &SeriesViewComplement {
        &self.complement
    }

    /// This order-forgetting analysis is deliberately read-only.
    #[must_use]
    pub const fn fidelity(&self) -> SerialProjectionFidelity {
        SerialProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back instead of inventing series order or multiplicity.
    pub fn write_back(
        &self,
        _edited: PitchClassSet,
    ) -> Result<SeriesViewDocument, SerialViewError> {
        Err(SerialViewError::ReadOnlyWriteBack {
            projection: "series_aggregate",
            reason: "an unordered aggregate does not determine series order or repetition"
                .to_owned(),
        })
    }
}

/// Serial projection or write-back diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SerialViewError {
    /// Source identities repeated.
    #[error("serial view source identities must be unique")]
    DuplicateSourceIdentity,
    /// Entity identity count differs from focused entity count.
    #[error("serial source cardinality {sources} differs from focus cardinality {focus}")]
    IdentityCardinality {
        /// Number of stable entity identities.
        sources: usize,
        /// Number of focused members or positions.
        focus: usize,
    },
    /// A supplied set is not the package's canonical prime-form representative.
    #[error("set-class focus {supplied:?} is not canonical; expected {canonical:?}")]
    NonCanonicalSetClass {
        /// Supplied concrete set.
        supplied: PitchClassSet,
        /// Canonical prime-form set.
        canonical: PitchClassSet,
    },
    /// An internal class-to-concrete embedding could not be recovered.
    #[error("canonical set class has no Tn/TnI embedding into the concrete source")]
    MissingSetClassEmbedding,
    /// Existing serial invariants rejected the structural value.
    #[error(transparent)]
    Serial(#[from] SerialError),
    /// A deliberately lossy projection rejected attempted write-back.
    #[error("lossy projection `{projection}` is read-only: {reason}")]
    ReadOnlyWriteBack {
        /// Stable projection label.
        projection: &'static str,
        /// Information discarded by the projection.
        reason: String,
    },
}

/// Lawful optic focusing canonical set-class structure.
#[derive(Clone, Debug)]
pub struct SetClassOptic {
    declaration: FocusDeclaration,
}

impl SetClassOptic {
    /// Construct the stable package-owned set-class optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration("set_class", "set_class_projection"),
        }
    }

    /// Produce an explicitly lossy interval-vector summary.
    #[must_use]
    pub fn interval_vector_summary(
        &self,
        document: &SetClassViewDocument,
    ) -> IntervalVectorSummary {
        IntervalVectorSummary {
            vector: document.set.interval_class_vector(),
            complement: set_complement(document),
        }
    }
}

impl Default for SetClassOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<SetClassViewDocument, SetClassProjection, SetClassViewComplement>
    for SetClassOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &SetClassViewDocument,
    ) -> Result<(SetClassProjection, SetClassViewComplement), String> {
        prime_set(whole.set)
            .and_then(SetClassProjection::new)
            .map(|focus| (focus, set_complement(whole)))
            .map_err(|error| error.to_string())
    }

    fn rebuild(
        &self,
        focus: SetClassProjection,
        complement: SetClassViewComplement,
    ) -> Result<SetClassViewDocument, String> {
        let set = complement.embedding.apply(focus.prime_form);
        validate_cardinality(set.len(), complement.sources.entities.len())
            .map_err(|error| error.to_string())?;
        Ok(SetClassViewDocument {
            set,
            embedding: complement.embedding,
            sources: complement.sources,
            context: complement.context,
        })
    }
}

/// Lawful optic focusing an exact ordered series.
#[derive(Clone, Debug)]
pub struct SeriesOptic {
    declaration: FocusDeclaration,
}

impl SeriesOptic {
    /// Construct the stable package-owned ordered-series optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration("ordered_series", "series_projection"),
        }
    }

    /// Produce an explicitly lossy unordered aggregate summary.
    #[must_use]
    pub fn aggregate_summary(&self, document: &SeriesViewDocument) -> SeriesAggregateSummary {
        SeriesAggregateSummary {
            aggregate: document.series.aggregate(),
            complement: series_complement(document),
        }
    }
}

impl Default for SeriesOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl StructuralOptic<SeriesViewDocument, SeriesProjection, SeriesViewComplement> for SeriesOptic {
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &SeriesViewDocument,
    ) -> Result<(SeriesProjection, SeriesViewComplement), String> {
        Ok((
            SeriesProjection::new(whole.series.clone()),
            series_complement(whole),
        ))
    }

    fn rebuild(
        &self,
        focus: SeriesProjection,
        complement: SeriesViewComplement,
    ) -> Result<SeriesViewDocument, String> {
        validate_cardinality(focus.series.len(), complement.sources.entities.len())
            .map_err(|error| error.to_string())?;
        Ok(SeriesViewDocument {
            series: focus.series,
            sources: complement.sources,
            context: complement.context,
        })
    }
}

fn prime_set(set: PitchClassSet) -> Result<PitchClassSet, SerialViewError> {
    PitchClassSet::try_new(set.prime_form()).map_err(SerialViewError::from)
}

fn find_embedding(prime: PitchClassSet, concrete: PitchClassSet) -> Option<SetClassEmbedding> {
    (0_u8..12)
        .find(|amount| prime.transpose(*amount) == concrete)
        .map(|amount| SetClassEmbedding::Transposition { amount })
        .or_else(|| {
            (0_u8..12)
                .find(|axis| prime.invert(*axis) == concrete)
                .map(|axis| SetClassEmbedding::Inversion { axis })
        })
}

fn set_complement(document: &SetClassViewDocument) -> SetClassViewComplement {
    SetClassViewComplement {
        embedding: document.embedding,
        sources: document.sources.clone(),
        context: document.context.clone(),
    }
}

fn series_complement(document: &SeriesViewDocument) -> SeriesViewComplement {
    SeriesViewComplement {
        sources: document.sources.clone(),
        context: document.context.clone(),
    }
}

fn validate_cardinality(focus: usize, sources: usize) -> Result<(), SerialViewError> {
    if focus == sources {
        Ok(())
    } else {
        Err(SerialViewError::IdentityCardinality { sources, focus })
    }
}

fn view_declaration(name: &str, focus_sort: &str) -> FocusDeclaration {
    FocusDeclaration::new(
        FocusName::new(format!("neume.serial.focus.{name}")).expect("built-in focus name is valid"),
        StableKey::new(VIEW_MODEL).expect("built-in view-model key is valid"),
        view_sort(focus_sort),
        view_sort("view_complement"),
    )
}

fn view_sort(local_name: &str) -> TransformSort {
    let theory = TheoryRef::new("neume.serial.theory", "1")
        .expect("built-in serial theory identity is valid");
    let model = ModelRef::new(
        &theory,
        "neume.serial.model.pitch_class_twelve",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("built-in serial model identity is valid");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new(crate::SERIAL_PACKAGE_ID, "1.0.0")
            .expect("built-in serial package identity is valid"),
        &model,
        TransformSortName::new(local_name).expect("built-in serial view sort is valid"),
    ))
}
