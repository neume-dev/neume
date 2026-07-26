//! Western letter spelling and chord-degree carriers.

use std::fmt;
use std::str::FromStr;

use neume_cat::instances::twelve_tet::PitchClass12;

use crate::TonalError;

/// Western diatonic letter name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiatonicLetter {
    /// C.
    C,
    /// D.
    D,
    /// E.
    E,
    /// F.
    F,
    /// G.
    G,
    /// A.
    A,
    /// B.
    B,
}

impl DiatonicLetter {
    /// Natural 12-TET pitch class.
    #[must_use]
    pub const fn natural_pitch_class(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    /// Zero-based position in the C, D, E, F, G, A, B cycle.
    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }

    /// Letter at a cyclic offset.
    #[must_use]
    pub const fn offset(self, steps: u8) -> Self {
        match (self.index() + steps) % 7 {
            0 => Self::C,
            1 => Self::D,
            2 => Self::E,
            3 => Self::F,
            4 => Self::G,
            5 => Self::A,
            _ => Self::B,
        }
    }
}

impl fmt::Display for DiatonicLetter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
            Self::G => "G",
            Self::A => "A",
            Self::B => "B",
        })
    }
}

/// Conventional accidental through double-flat/double-sharp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accidental {
    /// Double flat.
    DoubleFlat,
    /// Flat.
    Flat,
    /// Explicit natural.
    Natural,
    /// Sharp.
    Sharp,
    /// Double sharp.
    DoubleSharp,
}

impl Accidental {
    /// Chromatic displacement in 12-TET semitones.
    #[must_use]
    pub const fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub(crate) const fn from_semitones(value: i8) -> Option<Self> {
        match value {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }
}

impl fmt::Display for Accidental {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        })
    }
}

/// A spelled pitch class, distinct from its 12-TET realization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpelledPitchClass {
    letter: DiatonicLetter,
    accidental: Accidental,
}

impl SpelledPitchClass {
    /// Construct a spelled pitch class.
    #[must_use]
    pub const fn new(letter: DiatonicLetter, accidental: Accidental) -> Self {
        Self { letter, accidental }
    }

    /// Diatonic letter.
    #[must_use]
    pub const fn letter(self) -> DiatonicLetter {
        self.letter
    }

    /// Written accidental.
    #[must_use]
    pub const fn accidental(self) -> Accidental {
        self.accidental
    }

    /// Realize the spelling in the package's explicit 12-TET model.
    #[must_use]
    pub fn pitch_class(self) -> PitchClass12 {
        let value = (i16::from(self.letter.natural_pitch_class())
            + i16::from(self.accidental.semitones()))
        .rem_euclid(12);
        PitchClass12::new(value as u32)
    }

    /// Spell a chord degree above this root, if no accidental beyond a double
    /// accidental is needed.
    pub fn spell_degree(self, degree: AlteredDegree) -> Result<Self, TonalError> {
        let letter = self
            .letter
            .offset(degree.number().simple_number().saturating_sub(1));
        let target = (i16::from(self.pitch_class().value() as u8)
            + i16::from(degree.default_semitones())
            + i16::from(degree.alteration().semitones()))
        .rem_euclid(12);
        let natural = i16::from(letter.natural_pitch_class());
        let displacement = (target - natural).rem_euclid(12);
        let signed = match displacement {
            0..=2 => displacement as i8,
            10..=11 => displacement as i8 - 12,
            _ => return Err(TonalError::UnspellableDegree { root: self, degree }),
        };
        let accidental = Accidental::from_semitones(signed)
            .ok_or(TonalError::UnspellableDegree { root: self, degree })?;
        Ok(Self::new(letter, accidental))
    }
}

impl fmt::Display for SpelledPitchClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.letter, self.accidental)
    }
}

impl FromStr for SpelledPitchClass {
    type Err = TonalError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut chars = value.chars();
        let letter = match chars.next() {
            Some('C') => DiatonicLetter::C,
            Some('D') => DiatonicLetter::D,
            Some('E') => DiatonicLetter::E,
            Some('F') => DiatonicLetter::F,
            Some('G') => DiatonicLetter::G,
            Some('A') => DiatonicLetter::A,
            Some('B') => DiatonicLetter::B,
            _ => return Err(TonalError::InvalidPitchSpelling(value.to_owned())),
        };
        let suffix = chars.as_str();
        let accidental = match suffix {
            "" | "n" | "♮" => Accidental::Natural,
            "b" | "♭" => Accidental::Flat,
            "bb" | "♭♭" => Accidental::DoubleFlat,
            "#" | "♯" => Accidental::Sharp,
            "##" | "x" | "♯♯" => Accidental::DoubleSharp,
            _ => return Err(TonalError::InvalidPitchSpelling(value.to_owned())),
        };
        Ok(Self::new(letter, accidental))
    }
}

/// Valid structural chord degree in the inclusive range 1 to 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DegreeNumber(u8);

impl DegreeNumber {
    /// Validate a degree number.
    pub fn new(value: u8) -> Result<Self, TonalError> {
        if (1..=15).contains(&value) {
            Ok(Self(value))
        } else {
            Err(TonalError::InvalidDegree(value))
        }
    }

    /// Stored compound degree.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// Corresponding simple degree in 1 to 7.
    #[must_use]
    pub const fn simple_number(self) -> u8 {
        (self.0 - 1) % 7 + 1
    }
}

impl fmt::Display for DegreeNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Chromatic alteration of a chord degree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DegreeAlteration {
    /// Lower by two semitones.
    DoubleFlat,
    /// Lower by one semitone.
    Flat,
    /// Use the diatonic major/perfect interval.
    Natural,
    /// Raise by one semitone.
    Sharp,
    /// Raise by two semitones.
    DoubleSharp,
}

impl DegreeAlteration {
    /// Signed semitone displacement.
    #[must_use]
    pub const fn semitones(self) -> i8 {
        match self {
            Self::DoubleFlat => -2,
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
            Self::DoubleSharp => 2,
        }
    }

    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Self::DoubleFlat => "bb",
            Self::Flat => "b",
            Self::Natural => "",
            Self::Sharp => "#",
            Self::DoubleSharp => "##",
        }
    }

    pub(crate) const fn from_semitones(value: i8) -> Option<Self> {
        match value {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }

    pub(crate) fn parse_prefix(value: &str) -> (Self, &str) {
        if let Some(rest) = value.strip_prefix("bb") {
            (Self::DoubleFlat, rest)
        } else if let Some(rest) = value.strip_prefix("##") {
            (Self::DoubleSharp, rest)
        } else if let Some(rest) = value.strip_prefix('b') {
            (Self::Flat, rest)
        } else if let Some(rest) = value.strip_prefix('#') {
            (Self::Sharp, rest)
        } else {
            (Self::Natural, value)
        }
    }
}

/// A degree together with its relative chromatic alteration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AlteredDegree {
    number: DegreeNumber,
    alteration: DegreeAlteration,
}

impl AlteredDegree {
    /// Construct an altered degree.
    #[must_use]
    pub const fn new(number: DegreeNumber, alteration: DegreeAlteration) -> Self {
        Self { number, alteration }
    }

    /// Construct an unaltered degree.
    pub fn natural(number: u8) -> Result<Self, TonalError> {
        Ok(Self::new(
            DegreeNumber::new(number)?,
            DegreeAlteration::Natural,
        ))
    }

    /// Degree number.
    #[must_use]
    pub const fn number(self) -> DegreeNumber {
        self.number
    }

    /// Relative alteration.
    #[must_use]
    pub const fn alteration(self) -> DegreeAlteration {
        self.alteration
    }

    /// Default major/perfect semitone distance from a root.
    #[must_use]
    pub const fn default_semitones(self) -> i8 {
        match self.number.simple_number() {
            1 => 0,
            2 => 2,
            3 => 4,
            4 => 5,
            5 => 7,
            6 => 9,
            _ => 11,
        }
    }
}

impl fmt::Display for AlteredDegree {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.alteration.symbol(), self.number)
    }
}
