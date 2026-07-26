//! Lawful structural MusicXML projection with an explicit Neume complement.
//!
//! The projection carries harmony and voice identity as typed schema data.
//! Coincident notes are never reinterpreted as a chord. Information which
//! MusicXML cannot represent remains in [`StructuralMusicXmlComplement`].

use std::collections::BTreeSet;

use neume_cat::registration::StableKey;
use neume_structure::{
    EntityId, ExtensionPayload, ModelContextRequirements, ModelRef, PackageRef, TheoryRef,
};
use neume_tonal::TonalChord;
use neume_transform::{
    FocusDeclaration, FocusName, StructuralOptic, TransformSort, TransformSortName,
    TransformSortRef,
};

const VIEW_MODEL: &str = "neume.musicxml.model.structural_view.v1";

/// Structural MusicXML projection or reconstruction failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StructuralMusicXmlError {
    /// MusicXML divisions must be positive.
    #[error("MusicXML divisions must be positive")]
    ZeroDivisions,
    /// MusicXML voice/part identity must be nonempty.
    #[error("MusicXML part id must be nonempty")]
    EmptyPartId,
    /// MusicXML part ids must be unique.
    #[error("duplicate MusicXML part id `{0}`")]
    DuplicatePartId(String),
    /// Structural entity identities must be unique within their carrier.
    #[error("duplicate structural {kind} identity {entity}")]
    DuplicateEntityId {
        /// Carrier kind.
        kind: &'static str,
        /// Repeated identity.
        entity: EntityId,
    },
    /// Harmony onset must not precede the score origin.
    #[error("harmony {entity} has negative onset {onset}")]
    NegativeHarmonyOnset {
        /// Harmony identity.
        entity: EntityId,
        /// Invalid onset in MusicXML divisions.
        onset: i64,
    },
    /// Harmony names a voice absent from the projection.
    #[error("harmony {harmony} references absent voice {voice}")]
    MissingHarmonyVoice {
        /// Harmony identity.
        harmony: EntityId,
        /// Missing voice identity.
        voice: EntityId,
    },
    /// XML parsing or emission failed.
    #[error("structural MusicXML failure: {0}")]
    Xml(String),
    /// A structural value in the XML is malformed.
    #[error("invalid structural MusicXML: {0}")]
    InvalidDocument(String),
    /// MusicXML harmony data cannot construct a valid tonal chord.
    #[error("invalid MusicXML harmony: {0}")]
    InvalidHarmony(String),
}

/// One MusicXML part with its stable structural voice identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotationVoice {
    entity: EntityId,
    part_id: String,
    name: String,
}

impl NotationVoice {
    /// Construct one structural notation voice.
    pub fn new(
        entity: EntityId,
        part_id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<Self, StructuralMusicXmlError> {
        let part_id = part_id.into();
        if part_id.is_empty() {
            return Err(StructuralMusicXmlError::EmptyPartId);
        }
        Ok(Self {
            entity,
            part_id,
            name: name.into(),
        })
    }

    /// Stable voice identity.
    #[must_use]
    pub const fn entity(&self) -> EntityId {
        self.entity
    }

    /// MusicXML part id.
    #[must_use]
    pub fn part_id(&self) -> &str {
        &self.part_id
    }

    /// Display name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// One explicitly authored structural harmony event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotationHarmony {
    entity: EntityId,
    voice: EntityId,
    onset: i64,
    chord: TonalChord,
}

impl NotationHarmony {
    /// Construct structural harmony at a nonnegative MusicXML offset.
    pub fn new(
        entity: EntityId,
        voice: EntityId,
        onset: i64,
        chord: TonalChord,
    ) -> Result<Self, StructuralMusicXmlError> {
        if onset < 0 {
            return Err(StructuralMusicXmlError::NegativeHarmonyOnset { entity, onset });
        }
        Ok(Self {
            entity,
            voice,
            onset,
            chord,
        })
    }

    /// Stable harmony identity.
    #[must_use]
    pub const fn entity(&self) -> EntityId {
        self.entity
    }

    /// Stable owning voice identity.
    #[must_use]
    pub const fn voice(&self) -> EntityId {
        self.voice
    }

    /// Score offset in MusicXML divisions.
    #[must_use]
    pub const fn onset(&self) -> i64 {
        self.onset
    }

    /// Spelling-aware structural chord.
    #[must_use]
    pub const fn chord(&self) -> &TonalChord {
        &self.chord
    }
}

/// Complete typed data representable by Neume's structural MusicXML bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralMusicXmlProjection {
    divisions: u32,
    voices: Vec<NotationVoice>,
    harmonies: Vec<NotationHarmony>,
}

impl StructuralMusicXmlProjection {
    /// Validate and construct a canonical projection.
    pub fn new(
        divisions: u32,
        voices: impl Into<Vec<NotationVoice>>,
        harmonies: impl Into<Vec<NotationHarmony>>,
    ) -> Result<Self, StructuralMusicXmlError> {
        if divisions == 0 {
            return Err(StructuralMusicXmlError::ZeroDivisions);
        }
        let voices = voices.into();
        let harmonies = harmonies.into();
        let mut part_ids = BTreeSet::new();
        let mut voice_ids = BTreeSet::new();
        for voice in &voices {
            if !part_ids.insert(voice.part_id.clone()) {
                return Err(StructuralMusicXmlError::DuplicatePartId(
                    voice.part_id.clone(),
                ));
            }
            if !voice_ids.insert(voice.entity) {
                return Err(StructuralMusicXmlError::DuplicateEntityId {
                    kind: "voice",
                    entity: voice.entity,
                });
            }
        }
        let mut harmony_ids = BTreeSet::new();
        for harmony in &harmonies {
            if !harmony_ids.insert(harmony.entity) {
                return Err(StructuralMusicXmlError::DuplicateEntityId {
                    kind: "harmony",
                    entity: harmony.entity,
                });
            }
            if !voice_ids.contains(&harmony.voice) {
                return Err(StructuralMusicXmlError::MissingHarmonyVoice {
                    harmony: harmony.entity,
                    voice: harmony.voice,
                });
            }
        }
        Ok(Self {
            divisions,
            voices,
            harmonies,
        })
    }

    /// MusicXML divisions per quarter.
    #[must_use]
    pub const fn divisions(&self) -> u32 {
        self.divisions
    }

    /// Structural voices in authored order.
    #[must_use]
    pub fn voices(&self) -> &[NotationVoice] {
        &self.voices
    }

    /// Explicit harmonies in authored order.
    #[must_use]
    pub fn harmonies(&self) -> &[NotationHarmony] {
        &self.harmonies
    }
}

/// Neume data outside MusicXML's structural notation vocabulary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralMusicXmlComplement {
    context: ExtensionPayload,
    realization_policy: ExtensionPayload,
    derivation: ExtensionPayload,
}

impl StructuralMusicXmlComplement {
    /// Construct the exact complement around a MusicXML projection.
    #[must_use]
    pub const fn new(
        context: ExtensionPayload,
        realization_policy: ExtensionPayload,
        derivation: ExtensionPayload,
    ) -> Self {
        Self {
            context,
            realization_policy,
            derivation,
        }
    }

    /// Unselected musical context.
    #[must_use]
    pub const fn context(&self) -> &ExtensionPayload {
        &self.context
    }

    /// Unselected realization policy.
    #[must_use]
    pub const fn realization_policy(&self) -> &ExtensionPayload {
        &self.realization_policy
    }

    /// Unselected transform/realization derivation.
    #[must_use]
    pub const fn derivation(&self) -> &ExtensionPayload {
        &self.derivation
    }
}

/// Structural notation document edited through MusicXML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralMusicXmlDocument {
    projection: StructuralMusicXmlProjection,
    complement: StructuralMusicXmlComplement,
}

impl StructuralMusicXmlDocument {
    /// Pair a validated notation projection with its exact complement.
    #[must_use]
    pub const fn new(
        projection: StructuralMusicXmlProjection,
        complement: StructuralMusicXmlComplement,
    ) -> Self {
        Self {
            projection,
            complement,
        }
    }

    /// Typed MusicXML projection.
    #[must_use]
    pub const fn projection(&self) -> &StructuralMusicXmlProjection {
        &self.projection
    }

    /// Exact unselected Neume data.
    #[must_use]
    pub const fn complement(&self) -> &StructuralMusicXmlComplement {
        &self.complement
    }
}

/// MusicXML limitation made explicit during import.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MusicXmlNotationLimit {
    /// The source lacks Neume's optional stable identity attribute.
    MissingStableIdentity {
        /// MusicXML carrier whose identity was absent.
        carrier: &'static str,
    },
    /// MusicXML cannot carry one complement field without an application lens.
    RequiresLensComplement {
        /// Neume field kept outside XML.
        field: &'static str,
    },
}

/// Unexpected implementation loss, distinct from a notation limitation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MusicXmlImplementationLoss {
    /// A MusicXML-supported structural field was discarded.
    DroppedSupportedField {
        /// Lost field.
        field: &'static str,
    },
}

/// Audit record attached to a structural MusicXML round trip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MusicXmlRoundTripAudit {
    /// Known limitations of the target notation.
    pub notation_limits: Vec<MusicXmlNotationLimit>,
    /// Unexpected losses in this implementation.
    pub implementation_losses: Vec<MusicXmlImplementationLoss>,
}

/// Result of importing the structural subset of MusicXML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuralMusicXmlImport {
    projection: StructuralMusicXmlProjection,
    audit: MusicXmlRoundTripAudit,
}

impl StructuralMusicXmlImport {
    /// Construct an import result from its typed projection and audit.
    #[must_use]
    pub const fn new(
        projection: StructuralMusicXmlProjection,
        audit: MusicXmlRoundTripAudit,
    ) -> Self {
        Self { projection, audit }
    }

    /// Imported structural projection.
    #[must_use]
    pub const fn projection(&self) -> &StructuralMusicXmlProjection {
        &self.projection
    }

    /// Explicit target-limit and implementation-loss audit.
    #[must_use]
    pub const fn audit(&self) -> &MusicXmlRoundTripAudit {
        &self.audit
    }

    /// Consume the result into its two parts.
    #[must_use]
    pub fn into_parts(self) -> (StructuralMusicXmlProjection, MusicXmlRoundTripAudit) {
        (self.projection, self.audit)
    }
}

/// Lawful optic selecting MusicXML-supported structure from a Neume document.
#[derive(Clone, Debug)]
pub struct StructuralMusicXmlOptic {
    declaration: FocusDeclaration,
}

impl StructuralMusicXmlOptic {
    /// Construct the stable structural MusicXML optic.
    #[must_use]
    pub fn new() -> Self {
        Self {
            declaration: FocusDeclaration::new(
                FocusName::new("neume.musicxml.focus.structural_notation")
                    .expect("built-in focus name"),
                StableKey::new(VIEW_MODEL).expect("built-in model key"),
                view_sort("structural_musicxml"),
                view_sort("structural_musicxml_complement"),
            ),
        }
    }
}

impl Default for StructuralMusicXmlOptic {
    fn default() -> Self {
        Self::new()
    }
}

impl
    StructuralOptic<
        StructuralMusicXmlDocument,
        StructuralMusicXmlProjection,
        StructuralMusicXmlComplement,
    > for StructuralMusicXmlOptic
{
    fn declaration(&self) -> &FocusDeclaration {
        &self.declaration
    }

    fn decompose(
        &self,
        whole: &StructuralMusicXmlDocument,
    ) -> Result<(StructuralMusicXmlProjection, StructuralMusicXmlComplement), String> {
        Ok((whole.projection.clone(), whole.complement.clone()))
    }

    fn rebuild(
        &self,
        focus: StructuralMusicXmlProjection,
        complement: StructuralMusicXmlComplement,
    ) -> Result<StructuralMusicXmlDocument, String> {
        Ok(StructuralMusicXmlDocument::new(focus, complement))
    }
}

fn view_sort(name: &str) -> TransformSort {
    let theory =
        TheoryRef::new("neume.notation.theory", "1").expect("built-in notation theory identity");
    let model = ModelRef::new(
        &theory,
        "neume.notation.model.musicxml",
        "1",
        ModelContextRequirements::new(),
    )
    .expect("built-in MusicXML model identity");
    TransformSort::atom(TransformSortRef::new(
        PackageRef::new("org.neume.view.musicxml", "1.0.0").expect("built-in view package"),
        &model,
        TransformSortName::new(name).expect("built-in view sort"),
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_tonal::{ChordSymbol, TonalSonority};
    use neume_transform::FocusRegistry;

    use super::*;

    fn id(label: &str) -> EntityId {
        EntityId::from_canonical_slice(label.as_bytes())
    }

    fn chord(symbol: &str) -> TonalChord {
        match ChordSymbol::parse(symbol).unwrap().into_sonority() {
            TonalSonority::Chord(chord) => chord,
            TonalSonority::Polychord(_) => panic!("MusicXML harmony requires one chord"),
        }
    }

    fn projection(symbol: &str) -> StructuralMusicXmlProjection {
        let voice = NotationVoice::new(id("voice"), "P1", "Piano").unwrap();
        StructuralMusicXmlProjection::new(
            480,
            [voice],
            [NotationHarmony::new(id(symbol), id("voice"), 0, chord(symbol)).unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn structural_musicxml_optic_obeys_bounded_get_put_laws() {
        let complement = StructuralMusicXmlComplement::new(
            ExtensionPayload::new(),
            ExtensionPayload::new(),
            ExtensionPayload::new(),
        );
        let subjects = [
            StructuralMusicXmlDocument::new(projection("Cmaj7"), complement.clone()),
            StructuralMusicXmlDocument::new(projection("Fm7"), complement),
        ];
        let replacements = [projection("Dbmaj7"), projection("G7")];
        let mut registry = FocusRegistry::new();
        let registration = registry
            .certify_and_register(
                Arc::new(StructuralMusicXmlOptic::new()),
                &subjects,
                &replacements,
            )
            .expect("bounded optic laws pass");
        let updated = registry
            .replace(&registration, &subjects[0], replacements[1].clone())
            .expect("replacement succeeds");
        assert_eq!(updated.projection(), &replacements[1]);
        assert_eq!(updated.complement(), subjects[0].complement());
    }

    #[test]
    fn harmony_is_explicit_and_cannot_reference_a_missing_voice() {
        let harmony = NotationHarmony::new(id("harmony"), id("absent"), 0, chord("C")).unwrap();
        assert!(matches!(
            StructuralMusicXmlProjection::new(480, Vec::new(), [harmony]),
            Err(StructuralMusicXmlError::MissingHarmonyVoice { .. })
        ));
    }
}
