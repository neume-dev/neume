//! Contextual interpretations kept separate from chord construction.

use std::collections::BTreeSet;

use crate::{AlteredDegree, DegreeNumber, SpelledPitchClass, TonalError, TonalSonority};

/// Package-owned tonal mode used to interpret scale degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TonalMode {
    /// Major (Ionian).
    Major,
    /// Natural minor (Aeolian).
    NaturalMinor,
    /// Harmonic minor.
    HarmonicMinor,
    /// Ascending melodic minor collection.
    MelodicMinor,
    /// Dorian.
    Dorian,
    /// Mixolydian.
    Mixolydian,
}

impl TonalMode {
    const fn scale_steps(self) -> [u8; 7] {
        match self {
            Self::Major => [0, 2, 4, 5, 7, 9, 11],
            Self::NaturalMinor => [0, 2, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Self::MelodicMinor => [0, 2, 3, 5, 7, 9, 11],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
        }
    }
}

/// Spelling-aware tonal context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TonalContext {
    tonic: SpelledPitchClass,
    mode: TonalMode,
}

impl TonalContext {
    /// Construct a tonic/mode context.
    #[must_use]
    pub const fn new(tonic: SpelledPitchClass, mode: TonalMode) -> Self {
        Self { tonic, mode }
    }

    /// Spelled tonic.
    #[must_use]
    pub const fn tonic(self) -> SpelledPitchClass {
        self.tonic
    }

    /// Tonal mode.
    #[must_use]
    pub const fn mode(self) -> TonalMode {
        self.mode
    }

    /// Realize a simple altered scale degree in 12-TET.
    pub fn realize_degree(self, degree: AlteredDegree) -> Result<u8, TonalError> {
        validate_scale_degree(degree.number())?;
        let index = usize::from(degree.number().get() - 1);
        let tonic = self.tonic.pitch_class().value() as i16;
        Ok((tonic
            + i16::from(self.mode.scale_steps()[index])
            + i16::from(degree.alteration().semitones()))
        .rem_euclid(12) as u8)
    }

    /// Pitch classes in this mode, in scale-degree order.
    #[must_use]
    pub fn pitch_classes(self) -> [u8; 7] {
        let tonic = self.tonic.pitch_class().value() as u8;
        self.mode
            .scale_steps()
            .map(|step| tonic.wrapping_add(step) % 12)
    }
}

/// Broad harmonic-function interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HarmonicFunction {
    /// Tonic or tonic prolongation.
    Tonic,
    /// Predominant preparation.
    Predominant,
    /// Dominant or leading-tone function.
    Dominant,
    /// Modal color not reduced to common-practice function.
    Modal,
    /// Chromatic relation.
    Chromatic,
    /// Deliberately unresolved or competing function.
    Ambiguous,
}

/// Which structural layer an interpretation addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnalysisSubject {
    /// A non-polychord as a whole.
    Whole,
    /// Lower polychord layer.
    Lower,
    /// Upper polychord layer.
    Upper,
}

/// One contextual interpretation of a sonority layer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContextualAnalysis {
    subject: AnalysisSubject,
    context: TonalContext,
    root_degree: AlteredDegree,
    function: HarmonicFunction,
    inversion: Option<DegreeNumber>,
    secondary_target: Option<AlteredDegree>,
    borrowed_from: Option<TonalMode>,
}

impl ContextualAnalysis {
    /// Construct a scale-degree/function interpretation.
    pub fn new(
        subject: AnalysisSubject,
        context: TonalContext,
        root_degree: AlteredDegree,
        function: HarmonicFunction,
    ) -> Result<Self, TonalError> {
        validate_scale_degree(root_degree.number())?;
        Ok(Self {
            subject,
            context,
            root_degree,
            function,
            inversion: None,
            secondary_target: None,
            borrowed_from: None,
        })
    }

    /// Declare the chord member heard in the bass.
    pub fn with_inversion(mut self, degree: DegreeNumber) -> Result<Self, TonalError> {
        validate_scale_degree(degree)?;
        self.inversion = Some(degree);
        Ok(self)
    }

    /// Mark an applied/secondary target degree.
    pub fn with_secondary_target(mut self, degree: AlteredDegree) -> Result<Self, TonalError> {
        validate_scale_degree(degree.number())?;
        self.secondary_target = Some(degree);
        Ok(self)
    }

    /// Mark modal mixture from another mode on the same tonic.
    #[must_use]
    pub const fn borrowed_from(mut self, mode: TonalMode) -> Self {
        self.borrowed_from = Some(mode);
        self
    }

    /// Selected structural layer.
    #[must_use]
    pub const fn subject(&self) -> AnalysisSubject {
        self.subject
    }

    /// Tonal context.
    #[must_use]
    pub const fn context(&self) -> TonalContext {
        self.context
    }

    /// Root scale degree.
    #[must_use]
    pub const fn root_degree(&self) -> AlteredDegree {
        self.root_degree
    }

    /// Broad function.
    #[must_use]
    pub const fn function(&self) -> HarmonicFunction {
        self.function
    }

    /// Analyzed inversion degree.
    #[must_use]
    pub const fn inversion(&self) -> Option<DegreeNumber> {
        self.inversion
    }

    /// Applied/secondary target.
    #[must_use]
    pub const fn secondary_target(&self) -> Option<AlteredDegree> {
        self.secondary_target
    }

    /// Borrowed mode.
    #[must_use]
    pub const fn borrowed_mode(&self) -> Option<TonalMode> {
        self.borrowed_from
    }

    fn validate_against(&self, sonority: &TonalSonority) -> Result<(), TonalError> {
        let chord = sonority
            .selected_chord(self.subject)
            .ok_or(TonalError::InvalidAnalysisSubject)?;
        if self.context.realize_degree(self.root_degree)?
            != chord.root().pitch_class().value() as u8
        {
            return Err(TonalError::AnalysisRootMismatch);
        }
        if let Some(inversion) = self.inversion {
            let bass = chord.bass().ok_or(TonalError::AnalysisBassMismatch)?;
            let degree = AlteredDegree::natural(inversion.get())?;
            let expected = chord.root().spell_degree(degree)?.pitch_class().value() as u8;
            if bass.pitch_class().value() as u8 != expected {
                return Err(TonalError::AnalysisBassMismatch);
            }
        }
        Ok(())
    }
}

/// One sonority with one or more simultaneously retained interpretations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyzedSonority {
    sonority: TonalSonority,
    analyses: Vec<ContextualAnalysis>,
}

impl AnalyzedSonority {
    /// Validate and attach multiple contextual interpretations.
    pub fn new(
        sonority: TonalSonority,
        analyses: impl Into<Vec<ContextualAnalysis>>,
    ) -> Result<Self, TonalError> {
        let analyses = analyses.into();
        if analyses.is_empty() {
            return Err(TonalError::MissingAnalysis);
        }
        let mut unique = BTreeSet::new();
        for analysis in &analyses {
            if !unique.insert(analysis.clone()) {
                return Err(TonalError::DuplicateAnalysis);
            }
            analysis.validate_against(&sonority)?;
        }
        Ok(Self { sonority, analyses })
    }

    /// Structural sonority.
    #[must_use]
    pub const fn sonority(&self) -> &TonalSonority {
        &self.sonority
    }

    /// All retained contextual analyses, without selecting a winner.
    #[must_use]
    pub fn analyses(&self) -> &[ContextualAnalysis] {
        &self.analyses
    }
}

fn validate_scale_degree(degree: DegreeNumber) -> Result<(), TonalError> {
    if degree.get() <= 7 {
        Ok(())
    } else {
        Err(TonalError::InvalidScaleDegree(degree))
    }
}
