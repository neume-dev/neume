//! Named per-bar step-position constants.
//!
//! Each [`PositionPattern`] is a slice of bars, where each bar is a
//! slice of step indices on the 16th-note grid that fire on that
//! bar. Pass these to a position-realiser to materialise a
//! [`neume_core::Pattern<MidiEvent>`].

use std::collections::HashMap;
use std::sync::LazyLock;

/// One bar's worth of 16th-grid step positions.
pub type BarPositions = &'static [i32];

/// A multi-bar position cycle: one [`BarPositions`] per bar.
pub type PositionPattern = &'static [BarPositions];

/// Lossless phase-ring form of a multi-bar [`PositionPattern`].
///
/// `phases` are absolute within the complete cycle: with a 16-step bar,
/// bar two begins at phase 16 rather than restarting at zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CyclePositionPattern {
    /// Number of phases in the complete multi-bar cycle.
    pub pulse_count: u32,
    /// Sorted onset phases in that cycle.
    pub phases: Vec<u32>,
}

/// Triple used by bass voicings: `(step_position, semitone_offset_from_root, velocity_delta)`.
pub type BassVoicingTriple = (i32, i32, i32);

/// One bar of bass voicing triples.
pub type BarVoicing = &'static [BassVoicingTriple];

/// A multi-bar bass voicing cycle.
pub type BassVoicingPattern = &'static [BarVoicing];

/// Lossless phase-ring form of a multi-bar bass voicing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CycleVoicingPattern {
    /// Number of phases in the complete multi-bar cycle.
    pub pulse_count: u32,
    /// `(phase, semitone_offset, velocity_delta)` triples.
    pub voices: Vec<BassVoicingTriple>,
}

// Afro-Cuban claves --------------------------------------------------------

const SON_CLAVE_3_2_BAR_0: BarPositions = &[0, 3, 6];
const SON_CLAVE_3_2_BAR_1: BarPositions = &[4, 10];
const SON_CLAVE_3_2: PositionPattern = &[SON_CLAVE_3_2_BAR_0, SON_CLAVE_3_2_BAR_1];
const SON_CLAVE_2_3: PositionPattern = &[SON_CLAVE_3_2_BAR_1, SON_CLAVE_3_2_BAR_0];

const RUMBA_CLAVE_3_2_BAR_0: BarPositions = &[0, 3, 7];
const RUMBA_CLAVE_3_2: PositionPattern = &[RUMBA_CLAVE_3_2_BAR_0, SON_CLAVE_3_2_BAR_1];
const RUMBA_CLAVE_2_3: PositionPattern = &[SON_CLAVE_3_2_BAR_1, RUMBA_CLAVE_3_2_BAR_0];

const BOSSA_BAR_0: BarPositions = &[0, 3, 6];
const BOSSA_BAR_1: BarPositions = &[2, 8];
const BOSSA_CLAVE: PositionPattern = &[BOSSA_BAR_0, BOSSA_BAR_1];

// 3+3+2 family -------------------------------------------------------------

const TRESILLO_BAR_0: BarPositions = &[0, 3, 6, 8, 11, 14];
const TRESILLO: PositionPattern = &[TRESILLO_BAR_0];

const CINQUILLO_BAR_0: BarPositions = &[0, 2, 3, 5, 6, 8, 10, 11, 13, 14];
const CINQUILLO: PositionPattern = &[CINQUILLO_BAR_0];

/// Lookup table by name for [`PositionPattern`]s.
pub static POSITION_PATTERNS: LazyLock<HashMap<&'static str, PositionPattern>> =
    LazyLock::new(|| {
        let mut m: HashMap<&'static str, PositionPattern> = HashMap::new();
        m.insert("son_clave_3_2", SON_CLAVE_3_2);
        m.insert("son_clave_2_3", SON_CLAVE_2_3);
        m.insert("rumba_clave_3_2", RUMBA_CLAVE_3_2);
        m.insert("rumba_clave_2_3", RUMBA_CLAVE_2_3);
        m.insert("bossa_clave", BOSSA_CLAVE);
        m.insert("tresillo", TRESILLO);
        m.insert("cinquillo", CINQUILLO);
        m
    });

/// Look up a [`PositionPattern`] by name.
pub fn position_pattern(name: &str) -> Option<PositionPattern> {
    POSITION_PATTERNS.get(name).copied()
}

/// Look up and flatten a bar-oriented position pattern into one phase ring.
///
/// `steps_per_bar` is explicit so the original tables remain usable on grids
/// other than sixteenths without losing their bar boundary.
#[must_use]
pub fn position_cycle(name: &str, steps_per_bar: u32) -> Option<CyclePositionPattern> {
    let bars = position_pattern(name)?;
    let mut phases = Vec::new();
    for (bar, positions) in bars.iter().enumerate() {
        let bar_start = u32::try_from(bar).ok()?.checked_mul(steps_per_bar)?;
        for position in *positions {
            let position = u32::try_from(*position).ok()?;
            if position >= steps_per_bar {
                return None;
            }
            phases.push(bar_start.checked_add(position)?);
        }
    }
    Some(CyclePositionPattern {
        pulse_count: u32::try_from(bars.len()).ok()?.checked_mul(steps_per_bar)?,
        phases,
    })
}

// Bass voicings ------------------------------------------------------------

const TRESILLO_BASS_BAR_0: BarVoicing = &[(0, 0, 0), (3, 0, 0), (6, 0, 0)];
const TRESILLO_BASS: BassVoicingPattern = &[TRESILLO_BASS_BAR_0];

const TUMBAO_BAR_0: BarVoicing = &[(6, 0, 0), (12, 0, 0)];
const TUMBAO_BAR_1: BarVoicing = &[(6, 0, 0), (12, 0, 0), (14, 7, -6)];
const TUMBAO: BassVoicingPattern = &[TUMBAO_BAR_0, TUMBAO_BAR_1];

/// Lookup table by name for [`BassVoicingPattern`]s.
pub static BASS_VOICING_PATTERNS: LazyLock<HashMap<&'static str, BassVoicingPattern>> =
    LazyLock::new(|| {
        let mut m: HashMap<&'static str, BassVoicingPattern> = HashMap::new();
        m.insert("tresillo", TRESILLO_BASS);
        m.insert("tumbao", TUMBAO);
        m
    });

/// Look up a [`BassVoicingPattern`] by name.
pub fn bass_voicing(name: &str) -> Option<BassVoicingPattern> {
    BASS_VOICING_PATTERNS.get(name).copied()
}

/// Look up and flatten a bar-oriented bass pattern into one phase ring.
#[must_use]
pub fn bass_voicing_cycle(name: &str, steps_per_bar: u32) -> Option<CycleVoicingPattern> {
    let bars = bass_voicing(name)?;
    let mut voices = Vec::new();
    for (bar, positions) in bars.iter().enumerate() {
        let bar_start = u32::try_from(bar).ok()?.checked_mul(steps_per_bar)?;
        for (position, semitone, velocity) in *positions {
            let position = u32::try_from(*position).ok()?;
            if position >= steps_per_bar {
                return None;
            }
            let phase = i32::try_from(bar_start.checked_add(position)?).ok()?;
            voices.push((phase, *semitone, *velocity));
        }
    }
    Some(CycleVoicingPattern {
        pulse_count: u32::try_from(bars.len()).ok()?.checked_mul(steps_per_bar)?,
        voices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn son_clave_three_two_has_two_bars() {
        let p = position_pattern("son_clave_3_2").unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0], &[0, 3, 6]);
        assert_eq!(p[1], &[4, 10]);
    }

    #[test]
    fn rumba_three_two_third_onset_delayed_one_sixteenth() {
        let p = position_pattern("rumba_clave_3_2").unwrap();
        assert_eq!(p[0], &[0, 3, 7]);
    }

    #[test]
    fn tumbao_two_bar_cycle_includes_fifth_on_bar_two() {
        let v = bass_voicing("tumbao").unwrap();
        assert_eq!(v.len(), 2);
        assert!(v[1].iter().any(|&(_, semi, _)| semi == 7));
    }

    #[test]
    fn two_bar_tables_flatten_without_losing_the_bar_boundary() {
        let clave = position_cycle("son_clave_3_2", 16).unwrap();
        assert_eq!(clave.pulse_count, 32);
        assert_eq!(clave.phases, vec![0, 3, 6, 20, 26]);

        let tumbao = bass_voicing_cycle("tumbao", 16).unwrap();
        assert_eq!(tumbao.pulse_count, 32);
        assert!(tumbao.voices.contains(&(30, 7, -6)));
    }
}
