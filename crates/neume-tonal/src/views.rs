//! Lawful editable views over package-owned tonal documents.
//!
//! A view edit changes only the focused notation. Tonal context, enharmonic
//! convention, realization policy, and retained derivation travel through the
//! optic as an explicit complement.

use neume_cat::registration::StableKey;
use neume_structure::{ModelContextRequirements, ModelRef, PackageRef, TheoryRef};
use neume_transform::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

use crate::{
    ChordSymbol, EnharmonicPreference, KeyboardVoicingSpec, TonalChord, TonalContext,
    TonalSonority, TonalTransformPath,
};

const VIEW_MODEL: &str = "neume.tonal.model.editable_views.v1";
const VIEW_THEORY: &str = "neume.tonal.theory";
const VIEW_THEORY_VERSION: &str = "1";
const VIEW_MODEL_ID: &str = "neume.tonal.model.twelve_tet";
const VIEW_MODEL_VERSION: &str = "1";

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
