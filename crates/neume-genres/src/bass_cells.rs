//! Named velocity-tier cells for deep-tech bass.
//!
//! A *cell* is a sequence of `(16th_position, VelTier)` pairs that a
//! bass generator iterates over to emit events. The tier is one of
//! [`VelTier`]; the calling generator maps each tier to a concrete
//! velocity. These are pure data; the algorithmic generators live
//! elsewhere.

use std::collections::HashMap;
use std::sync::LazyLock;

/// Velocity tier for a deep-tech bass cell entry.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VelTier {
    /// Strong accent.
    Accent,
    /// Main hit.
    Main,
    /// Ghost note.
    Ghost,
    /// Sub-ghost: barely audible.
    SubGhost,
}

/// Type alias for one cell: pairs of `(16th-position, tier)`.
pub type BassCell = &'static [(i32, VelTier)];

const ROLLING: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (3, VelTier::Ghost),
    (5, VelTier::Main),
    (6, VelTier::SubGhost),
    (7, VelTier::Ghost),
    (8, VelTier::Main),
    (11, VelTier::Ghost),
    (12, VelTier::Accent),
    (14, VelTier::SubGhost),
    (15, VelTier::Ghost),
];

const THREE_CELL: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (3, VelTier::Ghost),
    (4, VelTier::Main),
    (7, VelTier::Ghost),
    (8, VelTier::Accent),
    (11, VelTier::Ghost),
    (12, VelTier::Main),
    (15, VelTier::Ghost),
];

const FIVE_CELL: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (3, VelTier::Main),
    (5, VelTier::Ghost),
    (8, VelTier::Accent),
    (11, VelTier::Main),
    (13, VelTier::Ghost),
    (15, VelTier::SubGhost),
];

const DOTTED: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (6, VelTier::Main),
    (8, VelTier::Accent),
    (14, VelTier::Main),
];

const OFFBEAT: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (2, VelTier::Ghost),
    (4, VelTier::Main),
    (6, VelTier::Ghost),
    (8, VelTier::Accent),
    (10, VelTier::Ghost),
    (12, VelTier::Main),
    (14, VelTier::Ghost),
];

const BEATS_1_3: &[(i32, VelTier)] = &[(0, VelTier::Accent), (8, VelTier::Main)];
const ONE_GHOST: &[(i32, VelTier)] = &[(0, VelTier::Accent), (5, VelTier::Ghost)];
const PICKUP: &[(i32, VelTier)] = &[
    (0, VelTier::Accent),
    (7, VelTier::Ghost),
    (15, VelTier::SubGhost),
];
const DOTTED_SPARSE: &[(i32, VelTier)] = &[(0, VelTier::Accent), (6, VelTier::Ghost)];
const MINIMAL: &[(i32, VelTier)] = &[(0, VelTier::Accent)];

/// Standard deep-tech bass cells.
pub static DEEPTECH_CELLS: LazyLock<HashMap<&'static str, BassCell>> = LazyLock::new(|| {
    let mut m: HashMap<&'static str, BassCell> = HashMap::new();
    m.insert("rolling", ROLLING);
    m.insert("three_cell", THREE_CELL);
    m.insert("five_cell", FIVE_CELL);
    m.insert("dotted", DOTTED);
    m.insert("offbeat", OFFBEAT);
    m
});

/// Sparser deep-tech bass cells suited to slower tempos and breakdowns.
pub static DEEPTECH_SPARSE_CELLS: LazyLock<HashMap<&'static str, BassCell>> = LazyLock::new(|| {
    let mut m: HashMap<&'static str, BassCell> = HashMap::new();
    m.insert("beats_1_3", BEATS_1_3);
    m.insert("one_ghost", ONE_GHOST);
    m.insert("pickup", PICKUP);
    m.insert("dotted_sparse", DOTTED_SPARSE);
    m.insert("minimal", MINIMAL);
    m
});

/// Convenience lookup by name across the standard deep-tech cells.
pub fn deeptech_cell(name: &str) -> Option<BassCell> {
    DEEPTECH_CELLS.get(name).copied()
}

/// Convenience lookup by name across the sparse deep-tech cells.
pub fn deeptech_sparse_cell(name: &str) -> Option<BassCell> {
    DEEPTECH_SPARSE_CELLS.get(name).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_cell_has_ten_entries() {
        let cell = deeptech_cell("rolling").unwrap();
        assert_eq!(cell.len(), 10);
        assert_eq!(cell[0], (0, VelTier::Accent));
        assert_eq!(cell[7], (12, VelTier::Accent));
    }

    #[test]
    fn minimal_sparse_cell_has_one_entry() {
        let cell = deeptech_sparse_cell("minimal").unwrap();
        assert_eq!(cell.len(), 1);
        assert_eq!(cell[0], (0, VelTier::Accent));
    }
}
