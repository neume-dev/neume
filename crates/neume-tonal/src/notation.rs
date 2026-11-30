//! Canonical lead-sheet notation for the typed sonority model.

use std::fmt;
use std::str::FromStr;

use crate::{
    AlteredDegree, ChordExtension, DegreeAlteration, DegreeNumber, ExtensionLevel, Polychord,
    SeventhQuality, SpelledPitchClass, Suspension, TonalChord, TonalError, TonalSonority,
    TriadQuality,
};

/// Strict chord-symbol parsing failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotationError {
    /// Surface grammar is malformed.
    #[error("invalid chord notation `{symbol}`: {detail}")]
    Syntax {
        /// Complete source symbol.
        symbol: String,
        /// Specific syntax problem.
        detail: String,
    },
    /// Typed chord validation failed.
    #[error(transparent)]
    Tonal(#[from] TonalError),
}

/// Canonical notation wrapper around a typed sonority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordSymbol(TonalSonority);

impl ChordSymbol {
    /// Wrap a structural sonority for canonical emission.
    #[must_use]
    pub const fn new(sonority: TonalSonority) -> Self {
        Self(sonority)
    }

    /// Parse a complete chord or `lower|upper` polychord symbol.
    pub fn parse(value: &str) -> Result<Self, NotationError> {
        parse_sonority(value).map(Self)
    }

    /// Borrow the typed sonority.
    #[must_use]
    pub const fn sonority(&self) -> &TonalSonority {
        &self.0
    }

    /// Recover the typed sonority.
    #[must_use]
    pub fn into_sonority(self) -> TonalSonority {
        self.0
    }

    /// Emit the unique ASCII canonical form.
    #[must_use]
    pub fn emit(&self) -> String {
        self.to_string()
    }
}

impl From<TonalSonority> for ChordSymbol {
    fn from(value: TonalSonority) -> Self {
        Self::new(value)
    }
}

impl From<TonalChord> for ChordSymbol {
    fn from(value: TonalChord) -> Self {
        Self::new(value.into())
    }
}

impl FromStr for ChordSymbol {
    type Err = NotationError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value)
    }
}

impl fmt::Display for ChordSymbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            TonalSonority::Chord(chord) => emit_chord(chord, formatter),
            TonalSonority::Polychord(polychord) => {
                emit_chord(polychord.lower(), formatter)?;
                formatter.write_str("|")?;
                emit_chord(polychord.upper(), formatter)
            }
        }
    }
}

fn parse_sonority(value: &str) -> Result<TonalSonority, NotationError> {
    if value.trim() != value || value.is_empty() {
        return syntax(
            value,
            "symbols must be nonempty and contain no outer whitespace",
        );
    }
    let parts = value.split('|').collect::<Vec<_>>();
    match parts.as_slice() {
        [chord] => parse_chord(chord).map(Into::into),
        [lower, upper] if !lower.is_empty() && !upper.is_empty() => {
            Ok(Polychord::new(parse_chord(lower)?, parse_chord(upper)?).into())
        }
        _ => syntax(value, "a polychord contains exactly one `|` separator"),
    }
}

fn parse_chord(value: &str) -> Result<TonalChord, NotationError> {
    let slash_parts = value.split('/').collect::<Vec<_>>();
    let (body, bass) = match slash_parts.as_slice() {
        [body] => (*body, None),
        [body, bass] if !body.is_empty() && !bass.is_empty() => (
            *body,
            Some(
                bass.parse::<SpelledPitchClass>()
                    .map_err(NotationError::from)?,
            ),
        ),
        _ => return syntax(value, "a chord contains at most one slash bass"),
    };
    let (root, remainder) = parse_root(body, value)?;
    let (suffix, modifiers) = split_modifiers(remainder, value)?;
    let (quality, extension, suffix_suspension) = parse_suffix(suffix, value)?;
    let mut builder = TonalChord::builder(root, quality);
    if let Some(extension) = extension {
        builder = builder.extension(extension);
    }
    if let Some(suspension) = suffix_suspension {
        builder = builder.suspend(suspension);
    }
    for modifier in modifiers {
        if let Some(rest) = modifier.strip_prefix("no") {
            let number = parse_degree_number(rest, value)?;
            builder = builder.omit(number);
        } else if let Some(rest) = modifier.strip_prefix("add") {
            builder = builder.add_tone(parse_altered_degree(rest, value)?);
        } else if modifier == "sus" || modifier == "sus4" {
            builder = builder.suspend(Suspension::Fourth);
        } else if modifier == "sus2" {
            builder = builder.suspend(Suspension::Second);
        } else {
            let degree = parse_altered_degree(modifier, value)?;
            if degree.alteration() == DegreeAlteration::Natural {
                return syntax(
                    value,
                    format!("bare modifier `{modifier}` needs `add`, `no`, `b`, or `#`"),
                );
            }
            builder = builder.alter(degree);
        }
    }
    if let Some(bass) = bass {
        builder = builder.bass(bass);
    }
    builder.build().map_err(NotationError::from)
}

fn parse_root<'a>(
    value: &'a str,
    complete: &str,
) -> Result<(SpelledPitchClass, &'a str), NotationError> {
    let Some(letter) = value.chars().next() else {
        return syntax(complete, "missing root");
    };
    if !matches!(letter, 'A'..='G') {
        return syntax(complete, "root must begin with uppercase A to G");
    }
    let letter_bytes = letter.len_utf8();
    let rest = &value[letter_bytes..];
    let accidental = ["bb", "##", "♭♭", "♯♯", "b", "#", "♭", "♯", "x"]
        .into_iter()
        .find(|accidental| rest.starts_with(accidental))
        .unwrap_or("");
    let spelling = format!("{letter}{accidental}");
    let root = spelling
        .parse::<SpelledPitchClass>()
        .map_err(NotationError::from)?;
    Ok((root, &rest[accidental.len()..]))
}

fn split_modifiers<'a>(
    value: &'a str,
    complete: &str,
) -> Result<(&'a str, Vec<&'a str>), NotationError> {
    match value.find('(') {
        None if !value.contains(')') => Ok((value, Vec::new())),
        Some(open) if value.ends_with(')') && !value[..open].contains(')') => {
            let inside = &value[open + 1..value.len() - 1];
            if inside.is_empty() {
                return syntax(complete, "modifier list must not be empty");
            }
            let modifiers = inside.split(',').collect::<Vec<_>>();
            if modifiers.iter().any(|modifier| modifier.is_empty()) {
                return syntax(complete, "modifier list contains an empty item");
            }
            Ok((&value[..open], modifiers))
        }
        _ => syntax(complete, "modifier parentheses are unbalanced or misplaced"),
    }
}

fn parse_suffix(
    value: &str,
    complete: &str,
) -> Result<(TriadQuality, Option<ChordExtension>, Option<Suspension>), NotationError> {
    let (base, suspension) = if let Some(base) = value.strip_suffix("sus2") {
        (base, Some(Suspension::Second))
    } else if let Some(base) = value.strip_suffix("sus4") {
        (base, Some(Suspension::Fourth))
    } else if let Some(base) = value.strip_suffix("sus") {
        (base, Some(Suspension::Fourth))
    } else {
        (value, None)
    };
    if base.is_empty() && suspension.is_some() {
        return Ok((TriadQuality::Major, None, suspension));
    }
    let unextended_quality = match base {
        "" | "maj" => Some(TriadQuality::Major),
        "m" | "min" => Some(TriadQuality::Minor),
        "dim" | "o" => Some(TriadQuality::Diminished),
        "aug" | "+" => Some(TriadQuality::Augmented),
        "5" => Some(TriadQuality::Power),
        _ => None,
    };
    if let Some(quality) = unextended_quality {
        return Ok((quality, None, suspension));
    }
    if base == "6" || base == "maj6" {
        return Ok((TriadQuality::Major, Some(ChordExtension::Sixth), suspension));
    }
    if base == "m6" || base == "min6" {
        return Ok((TriadQuality::Minor, Some(ChordExtension::Sixth), suspension));
    }
    let Some((prefix, digits)) = split_numeric_suffix(base) else {
        return syntax(
            complete,
            format!("unknown quality/extension suffix `{value}`"),
        );
    };
    let level = match digits {
        "7" => ExtensionLevel::Seventh,
        "9" => ExtensionLevel::Ninth,
        "11" => ExtensionLevel::Eleventh,
        "13" => ExtensionLevel::Thirteenth,
        _ => return syntax(complete, format!("unsupported extension `{digits}`")),
    };
    let (quality, seventh) = match prefix {
        "" => (TriadQuality::Major, SeventhQuality::Minor),
        "maj" | "M" => (TriadQuality::Major, SeventhQuality::Major),
        "m" | "min" => (TriadQuality::Minor, SeventhQuality::Minor),
        "mMaj" | "minMaj" => (TriadQuality::Minor, SeventhQuality::Major),
        "dim" | "o" => (TriadQuality::Diminished, SeventhQuality::Diminished),
        "ø" | "hdim" => (TriadQuality::Diminished, SeventhQuality::Minor),
        "aug" | "+" => (TriadQuality::Augmented, SeventhQuality::Minor),
        "augMaj" | "+Maj" => (TriadQuality::Augmented, SeventhQuality::Major),
        _ => return syntax(complete, format!("unknown extension prefix `{prefix}`")),
    };
    Ok((
        quality,
        Some(ChordExtension::Stacked { level, seventh }),
        suspension,
    ))
}

fn split_numeric_suffix(value: &str) -> Option<(&str, &str)> {
    let start = value.find(|character: char| character.is_ascii_digit())?;
    let (prefix, digits) = value.split_at(start);
    digits
        .chars()
        .all(|character| character.is_ascii_digit())
        .then_some((prefix, digits))
}

fn parse_altered_degree(value: &str, complete: &str) -> Result<AlteredDegree, NotationError> {
    let (alteration, number) = DegreeAlteration::parse_prefix(value);
    Ok(AlteredDegree::new(
        parse_degree_number(number, complete)?,
        alteration,
    ))
}

fn parse_degree_number(value: &str, complete: &str) -> Result<DegreeNumber, NotationError> {
    let number = value.parse::<u8>().map_err(|_| NotationError::Syntax {
        symbol: complete.to_owned(),
        detail: format!("invalid degree `{value}`"),
    })?;
    DegreeNumber::new(number).map_err(NotationError::from)
}

fn emit_chord(chord: &TonalChord, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(formatter, "{}", chord.root())?;
    formatter.write_str(&emit_suffix(chord))?;
    let suffix_suspension = if chord.suspensions().count() == 1 {
        chord.suspensions().next()
    } else {
        None
    };
    if let Some(suspension) = suffix_suspension {
        formatter.write_str(match suspension {
            Suspension::Second => "sus2",
            Suspension::Fourth => "sus4",
        })?;
    }
    let mut modifiers = chord
        .alterations()
        .map(|(number, alteration)| format!("{}{number}", alteration.symbol()))
        .chain(chord.omissions().map(|number| format!("no{number}")))
        .chain(chord.added_tones().map(|degree| format!("add{degree}")))
        .collect::<Vec<_>>();
    if suffix_suspension.is_none() {
        modifiers.extend(chord.suspensions().map(|suspension| match suspension {
            Suspension::Second => "sus2".to_owned(),
            Suspension::Fourth => "sus4".to_owned(),
        }));
    }
    if !modifiers.is_empty() {
        write!(formatter, "({})", modifiers.join(","))?;
    }
    if let Some(bass) = chord.bass() {
        write!(formatter, "/{bass}")?;
    }
    Ok(())
}

fn emit_suffix(chord: &TonalChord) -> String {
    let Some(extension) = chord.extension() else {
        return match chord.quality() {
            TriadQuality::Major => String::new(),
            TriadQuality::Minor => "m".to_owned(),
            TriadQuality::Diminished => "dim".to_owned(),
            TriadQuality::Augmented => "aug".to_owned(),
            TriadQuality::Power => "5".to_owned(),
        };
    };
    match extension {
        ChordExtension::Sixth => match chord.quality() {
            TriadQuality::Major => "6".to_owned(),
            TriadQuality::Minor => "m6".to_owned(),
            _ => unreachable!("builder rejects this extension"),
        },
        ChordExtension::Stacked { level, seventh } => {
            let prefix = match (chord.quality(), seventh) {
                (TriadQuality::Major, SeventhQuality::Minor) => "",
                (TriadQuality::Major, SeventhQuality::Major) => "maj",
                (TriadQuality::Minor, SeventhQuality::Minor) => "m",
                (TriadQuality::Minor, SeventhQuality::Major) => "mMaj",
                (TriadQuality::Diminished, SeventhQuality::Diminished) => "dim",
                (TriadQuality::Diminished, SeventhQuality::Minor) => "ø",
                (TriadQuality::Augmented, SeventhQuality::Minor) => "aug",
                (TriadQuality::Augmented, SeventhQuality::Major) => "augMaj",
                _ => unreachable!("builder rejects this extension"),
            };
            format!("{prefix}{}", level.degree())
        }
    }
}

fn syntax<T>(symbol: &str, detail: impl Into<String>) -> Result<T, NotationError> {
    Err(NotationError::Syntax {
        symbol: symbol.to_owned(),
        detail: detail.into(),
    })
}
