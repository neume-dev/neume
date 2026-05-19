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

/// Triple used by bass voicings: `(step_position, semitone_offset_from_root, velocity_delta)`.
pub type BassVoicingTriple = (i32, i32, i32);

/// One bar of bass voicing triples.
pub type BarVoicing = &'static [BassVoicingTriple];

/// A multi-bar bass voicing cycle.
pub type BassVoicingPattern = &'static [BarVoicing];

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
}
