//! Lawful structural views over exact ratio-lattice documents.
//!
//! These optics operate on typed ratios and exponent vectors. No projection
//! emits and reparses a display string.

use neume_cat::instances::free_abelian::FreeAbelian;
use neume_cat::registration::StableKey;
use neume_structure::{
    DiagramId, EntityId, ExtensionPayload, ModelContextRequirements, ModelRef, PackageRef,
    TheoryRef, TuningRatio,
};
use neume_transform::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

use crate::{LatticeSonority, PrimeBasis, SpectralModelError};

const VIEW_MODEL: &str = "neume.spectral.model.exact_ratio_views.v1";

/// Whether a spectral projection admits lawful replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpectralProjectionFidelity {
    /// Complete exact structure supports replacement.
    LosslessEditable,
    /// Approximation discarded information and is inspection-only.
    LossyReadOnly,
}

/// Exact source identities preserved independently from edited values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpectralSourceIdentities {
    document: DiagramId,
    entities: Vec<EntityId>,
}

impl SpectralSourceIdentities {
    /// Construct unique entity identities under one stable document identity.
    pub fn new(
        document: DiagramId,
        entities: impl IntoIterator<Item = EntityId>,
    ) -> Result<Self, SpectralViewError> {
        let entities = entities.into_iter().collect::<Vec<_>>();
        if entities
            .iter()
            .enumerate()
            .any(|(index, entity)| entities[..index].contains(entity))
        {
            return Err(SpectralViewError::DuplicateSourceIdentity);
        }
        Ok(Self { document, entities })
    }

    /// Stable source-document identity.
    #[must_use]
    pub const fn document(&self) -> DiagramId {
        self.document
    }

    /// Stable identities paired positionally with the selected entities.
    #[must_use]
    pub fn entities(&self) -> &[EntityId] {
        &self.entities
    }
}

/// Explicit complement retained around either exact spectral focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpectralViewComplement<const RANK: usize> {
    basis: PrimeBasis<RANK>,
    sources: SpectralSourceIdentities,
    context: ExtensionPayload,
}

impl<const RANK: usize> SpectralViewComplement<RANK> {
    /// Prime basis needed to move losslessly between coordinates and ratios.
    #[must_use]
    pub const fn basis(&self) -> &PrimeBasis<RANK> {
        &self.basis
    }

    /// Stable source identities untouched by focus edits.
    #[must_use]
    pub const fn sources(&self) -> &SpectralSourceIdentities {
        &self.sources
    }

    /// Every package extension not selected by the focus.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// One exact lattice sonority plus identity and open package context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpectralViewDocument<const RANK: usize> {
    lattice: LatticeSonority<RANK>,
    sources: SpectralSourceIdentities,
    context: ExtensionPayload,
}

impl<const RANK: usize> SpectralViewDocument<RANK> {
    /// Construct a document whose entity identities match its lattice points.
    pub fn new(
        lattice: LatticeSonority<RANK>,
        sources: SpectralSourceIdentities,
        context: ExtensionPayload,
    ) -> Result<Self, SpectralViewError> {
        validate_cardinality(lattice.points().len(), sources.entities.len())?;
        Ok(Self {
            lattice,
            sources,
            context,
        })
    }

    /// Exact package-owned lattice sonority.
    #[must_use]
    pub const fn lattice(&self) -> &LatticeSonority<RANK> {
        &self.lattice
    }

    /// Stable source identities.
    #[must_use]
    pub const fn sources(&self) -> &SpectralSourceIdentities {
        &self.sources
    }

    /// Unselected open package context.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }
}

/// Complete authored-order lattice-point focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatticePointProjection<const RANK: usize> {
    points: Vec<FreeAbelian<RANK>>,
}

impl<const RANK: usize> LatticePointProjection<RANK> {
    /// Construct a nonempty, duplicate-free lattice-point projection.
    pub fn new(points: impl Into<Vec<FreeAbelian<RANK>>>) -> Result<Self, SpectralViewError> {
        let points = points.into();
        validate_points(&points)?;
        Ok(Self { points })
    }

    /// Exact exponent vectors in authored order.
    #[must_use]
    pub fn points(&self) -> &[FreeAbelian<RANK>] {
        &self.points
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> SpectralProjectionFidelity {
        SpectralProjectionFidelity::LosslessEditable
    }
}

/// Complete authored-order exact-ratio focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactRatioProjection {
    ratios: Vec<TuningRatio>,
}

impl ExactRatioProjection {
    /// Construct a nonempty, duplicate-free exact-ratio projection.
    pub fn new(ratios: impl Into<Vec<TuningRatio>>) -> Result<Self, SpectralViewError> {
        let ratios = ratios.into();
        if ratios.is_empty() {
            return Err(SpectralViewError::Model(SpectralModelError::EmptySonority));
        }
        if ratios
            .iter()
            .enumerate()
            .any(|(index, ratio)| ratios[..index].contains(ratio))
        {
            return Err(SpectralViewError::DuplicateExactRatio);
        }
        Ok(Self { ratios })
    }

    /// Exact reduced ratios in authored order.
    #[must_use]
    pub fn ratios(&self) -> &[TuningRatio] {
        &self.ratios
    }

    /// This complete projection supports lawful replacement.
    #[must_use]
    pub const fn fidelity(&self) -> SpectralProjectionFidelity {
        SpectralProjectionFidelity::LosslessEditable
    }
}

/// Explicitly rounded cents projection which cannot be written back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApproximateCentsProjection<const RANK: usize> {
    milli_cents: Vec<i64>,
    complement: SpectralViewComplement<RANK>,
}

impl<const RANK: usize> ApproximateCentsProjection<RANK> {
    /// Rounded thousandths of a cent in authored entity order.
    #[must_use]
    pub fn milli_cents(&self) -> &[i64] {
        &self.milli_cents
    }

    /// Exact complement retained for inspection.
    #[must_use]
    pub const fn complement(&self) -> &SpectralViewComplement<RANK> {
        &self.complement
    }

    /// This rounded projection is deliberately read-only.
    #[must_use]
    pub const fn fidelity(&self) -> SpectralProjectionFidelity {
        SpectralProjectionFidelity::LossyReadOnly
    }

    /// Reject write-back instead of inventing exact ratios from rounded cents.
    pub fn write_back(
        &self,
        _edited_milli_cents: impl Into<Vec<i64>>,
    ) -> Result<SpectralViewDocument<RANK>, SpectralViewError> {
        Err(SpectralViewError::ReadOnlyWriteBack {
            projection: "approximate_cents",
            reason: "rounded cents do not determine an exact positive ratio".to_owned(),
        })
    }
}

/// Spectral projection or write-back diagnostic.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpectralViewError {
    /// Source identities repeated.
    #[error("spectral view source identities must be unique")]
    DuplicateSourceIdentity,
    /// Exact ratios repeated.
    #[error("exact-ratio projection contains a duplicate ratio")]
    DuplicateExactRatio,
    /// Entity identity count differs from focused entity count.
    #[error("spectral source cardinality {sources} differs from focus cardinality {focus}")]
    IdentityCardinality {
        /// Number of stable entity identities.
        sources: usize,
        /// Number of selected structural entities.
        focus: usize,
    },
    /// An exact ratio contains a prime outside the declared basis.
    #[error("ratio {ratio:?} contains a factor outside basis {basis:?}")]
    RatioOutsideBasis {
        /// Exact ratio which could not be factored in the basis.
        ratio: TuningRatio,
        /// Declared ordered prime basis.
        basis: Vec<u64>,
    },
    /// Existing spectral invariants rejected the structural value.
    #[error(transparent)]
    Model(#[from] SpectralModelError),
    /// A deliberately lossy projection rejected attempted write-back.
    #[error("lossy projection `{projection}` is read-only: {reason}")]
    ReadOnlyWriteBack {
        /// Stable projection label.
        projection: &'static str,
        /// Information discarded by the projection.
        reason: String,
    },
}

/// Lawful optic focusing authored lattice points.
#[derive(Clone, Debug)]
pub struct LatticePointOptic<const RANK: usize> {
    declaration: FocusDeclaration,
}

impl<const RANK: usize> LatticePointOptic<RANK> {
    /// Construct the stable package-owned lattice-point optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration::<RANK>("lattice_points", "lattice_point_projection"),
        }
    }
}

impl<const RANK: usize> Default for LatticePointOptic<RANK> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const RANK: usize>
    StructuralOptic<
        SpectralViewDocument<RANK>,
        LatticePointProjection<RANK>,
        SpectralViewComplement<RANK>,
    > for LatticePointOptic<RANK>
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &SpectralViewDocument<RANK>,
    ) -> Result<(LatticePointProjection<RANK>, SpectralViewComplement<RANK>), String> {
        Ok((
            LatticePointProjection {
                points: whole.lattice.points().to_vec(),
            },
            complement_for(whole),
        ))
    }

    fn rebuild(
        &self,
        focus: LatticePointProjection<RANK>,
        complement: SpectralViewComplement<RANK>,
    ) -> Result<SpectralViewDocument<RANK>, String> {
        rebuild_lattice(focus.points, complement).map_err(|error| error.to_string())
    }
}

/// Lawful optic focusing exact ratios without display conversion.
#[derive(Clone, Debug)]
pub struct ExactRatioOptic<const RANK: usize> {
    declaration: FocusDeclaration,
}

impl<const RANK: usize> ExactRatioOptic<RANK> {
    /// Construct the stable package-owned exact-ratio optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: view_declaration::<RANK>("exact_ratios", "exact_ratio_projection"),
        }
    }

    /// Produce an explicitly lossy rounded-cents summary.
    pub fn approximate_cents(
        &self,
        document: &SpectralViewDocument<RANK>,
    ) -> Result<ApproximateCentsProjection<RANK>, SpectralViewError> {
        let ratios = exact_ratios(document)?;
        let milli_cents = ratios
            .ratios()
            .iter()
            .map(|ratio| {
                let quotient = ratio.numerator() as f64 / ratio.denominator() as f64;
                (1_200_000.0 * quotient.log2()).round() as i64
            })
            .collect();
        Ok(ApproximateCentsProjection {
            milli_cents,
            complement: complement_for(document),
        })
    }
}

impl<const RANK: usize> Default for ExactRatioOptic<RANK> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const RANK: usize>
    StructuralOptic<SpectralViewDocument<RANK>, ExactRatioProjection, SpectralViewComplement<RANK>>
    for ExactRatioOptic<RANK>
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &SpectralViewDocument<RANK>,
    ) -> Result<(ExactRatioProjection, SpectralViewComplement<RANK>), String> {
        exact_ratios(whole)
            .map(|focus| (focus, complement_for(whole)))
            .map_err(|error| error.to_string())
    }

    fn rebuild(
        &self,
        focus: ExactRatioProjection,
        complement: SpectralViewComplement<RANK>,
    ) -> Result<SpectralViewDocument<RANK>, String> {
        let points = focus
            .ratios
            .iter()
            .map(|ratio| factor_ratio(complement.basis(), *ratio))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rebuild_lattice(points, complement).map_err(|error| error.to_string())
    }
}

fn exact_ratios<const RANK: usize>(
    document: &SpectralViewDocument<RANK>,
) -> Result<ExactRatioProjection, SpectralViewError> {
    ExactRatioProjection::new(
        document
            .lattice
            .points()
            .iter()
            .map(|point| document.lattice.basis().ratio(point))
            .collect::<Result<Vec<_>, _>>()?,
    )
}

fn factor_ratio<const RANK: usize>(
    basis: &PrimeBasis<RANK>,
    ratio: TuningRatio,
) -> Result<FreeAbelian<RANK>, SpectralViewError> {
    let mut numerator = ratio.numerator();
    let mut denominator = ratio.denominator();
    let mut coordinates = [0_i64; RANK];
    for (index, prime) in basis.primes().iter().copied().enumerate() {
        while numerator.is_multiple_of(prime) {
            numerator /= prime;
            coordinates[index] += 1;
        }
        while denominator.is_multiple_of(prime) {
            denominator /= prime;
            coordinates[index] -= 1;
        }
    }
    if numerator != 1 || denominator != 1 {
        return Err(SpectralViewError::RatioOutsideBasis {
            ratio,
            basis: basis.primes().to_vec(),
        });
    }
    Ok(FreeAbelian::from_coords(coordinates))
}

fn rebuild_lattice<const RANK: usize>(
    points: Vec<FreeAbelian<RANK>>,
    complement: SpectralViewComplement<RANK>,
) -> Result<SpectralViewDocument<RANK>, SpectralViewError> {
    validate_cardinality(points.len(), complement.sources.entities.len())?;
    SpectralViewDocument::new(
        LatticeSonority::new(complement.basis, points)?,
        complement.sources,
        complement.context,
    )
}

fn complement_for<const RANK: usize>(
    document: &SpectralViewDocument<RANK>,
) -> SpectralViewComplement<RANK> {
    SpectralViewComplement {
        basis: document.lattice.basis().clone(),
        sources: document.sources.clone(),
        context: document.context.clone(),
    }
}

fn validate_points<const RANK: usize>(
    points: &[FreeAbelian<RANK>],
) -> Result<(), SpectralViewError> {
    if points.is_empty() {
        return Err(SpectralViewError::Model(SpectralModelError::EmptySonority));
    }
    if points
        .iter()
        .enumerate()
        .any(|(index, point)| points[..index].contains(point))
    {
        return Err(SpectralViewError::Model(
            SpectralModelError::DuplicateLatticePoint,
        ));
    }
    Ok(())
}

fn validate_cardinality(focus: usize, sources: usize) -> Result<(), SpectralViewError> {
    if focus == sources {
        Ok(())
    } else {
        Err(SpectralViewError::IdentityCardinality { sources, focus })
    }
}

fn view_declaration<const RANK: usize>(name: &str, focus_sort: &str) -> FocusDeclaration {
    let rank_name = format!("neume.spectral.focus.{name}.rank{RANK}");
    FocusDeclaration::new(
        FocusName::new(rank_name).expect("built-in focus name is valid"),
        StableKey::new(VIEW_MODEL).expect("built-in view-model key is valid"),
        view_sort::<RANK>(focus_sort),
        view_sort::<RANK>("view_complement"),
    )
}

fn view_sort<const RANK: usize>(local_name: &str) -> TransformSort {
    let theory = TheoryRef::new("neume.spectral.theory", "1")
        .expect("built-in spectral theory identity is valid");
    let model = ModelRef::new(
        &theory,
        "neume.spectral.model.free_abelian_ratio",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("built-in spectral model identity is valid");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new(crate::SPECTRAL_PACKAGE_ID, "1.0.0")
            .expect("built-in spectral package identity is valid"),
        &model,
        TransformSortName::new(format!("{local_name}_rank{RANK}"))
            .expect("built-in spectral view sort is valid"),
    ))
}
