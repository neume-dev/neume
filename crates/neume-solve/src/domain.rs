//! Compact finite domains and exact trail-based restoration.

use std::fmt;

/// Stable identifier for one finite-domain variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VarId(pub usize);

impl fmt::Display for VarId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}", self.0)
    }
}

/// A finite domain over values `0..=255`.
///
/// The four-word representation is a hard invariant: values outside the
/// 256-element universe are never truncated. Low-level construction panics on
/// an out-of-range value; template construction converts the same condition
/// into `PostError::DomainTooLarge` before constructing a `Dom`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dom {
    bits: [u64; 4],
}

impl fmt::Debug for Dom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl Dom {
    /// Empty domain.
    #[must_use]
    pub const fn empty() -> Self {
        Self { bits: [0; 4] }
    }

    /// Construct from values in the closed interval `0..=255`.
    ///
    /// # Panics
    ///
    /// Panics when any value is greater than 255. User-facing construction
    /// should go through `ScoreCsp::from_template`, which reports a typed
    /// diagnostic instead.
    #[must_use]
    pub fn from_values(vs: impl IntoIterator<Item = u16>) -> Self {
        let mut domain = Self::empty();
        for value in vs {
            assert!(value < 256, "finite-domain value {value} exceeds 255");
            domain.insert(value);
        }
        domain
    }

    /// Full 256-value universe.
    #[must_use]
    pub const fn full() -> Self {
        Self {
            bits: [u64::MAX; 4],
        }
    }

    /// Whether the domain contains `value`.
    #[must_use]
    pub fn contains(&self, value: u16) -> bool {
        if value >= 256 {
            return false;
        }
        let (word, bit) = index(value);
        self.bits[word] & (1_u64 << bit) != 0
    }

    /// Insert one in-range value, returning whether it was absent.
    pub fn insert(&mut self, value: u16) -> bool {
        assert!(value < 256, "finite-domain value {value} exceeds 255");
        let (word, bit) = index(value);
        let mask = 1_u64 << bit;
        let absent = self.bits[word] & mask == 0;
        self.bits[word] |= mask;
        absent
    }

    /// Remove a value, returning whether it was present.
    pub fn remove(&mut self, value: u16) -> bool {
        if value >= 256 {
            return false;
        }
        let (word, bit) = index(value);
        let mask = 1_u64 << bit;
        let present = self.bits[word] & mask != 0;
        self.bits[word] &= !mask;
        present
    }

    /// Return the sole value when the domain is a singleton.
    #[must_use]
    pub fn is_singleton(&self) -> Option<u16> {
        (self.len() == 1).then(|| self.min().expect("singleton has a minimum"))
    }

    /// Minimum present value.
    #[must_use]
    pub fn min(&self) -> Option<u16> {
        self.bits.iter().enumerate().find_map(|(word_index, word)| {
            (*word != 0).then(|| (word_index as u16) * 64 + word.trailing_zeros() as u16)
        })
    }

    /// Maximum present value.
    #[must_use]
    pub fn max(&self) -> Option<u16> {
        self.bits
            .iter()
            .enumerate()
            .rev()
            .find_map(|(word_index, word)| {
                (*word != 0).then(|| (word_index as u16) * 64 + (63 - word.leading_zeros()) as u16)
            })
    }

    /// Number of present values.
    #[must_use]
    pub fn len(&self) -> u32 {
        self.bits.iter().map(|word| word.count_ones()).sum()
    }

    /// Whether the domain is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|word| *word == 0)
    }

    /// Values in ascending order.
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0_u16..256).filter(|value| self.contains(*value))
    }

    #[cfg(test)]
    pub(crate) fn words(&self) -> [u64; 4] {
        self.bits
    }
}

const fn index(value: u16) -> (usize, u32) {
    ((value / 64) as usize, (value % 64) as u32)
}

/// One reversible removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailEntry {
    /// Variable whose domain changed.
    pub var: VarId,
    /// Removed value.
    pub value: u16,
}

/// O(1) checkpoint into a trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailMark(pub usize);

/// Append-only domain-removal log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    entries: Vec<TrailEntry>,
}

impl Trail {
    /// Current checkpoint.
    #[must_use]
    pub fn mark(&self) -> TrailMark {
        TrailMark(self.entries.len())
    }

    /// Number of recorded removals.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no removals are recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn push(&mut self, entry: TrailEntry) {
        self.entries.push(entry);
    }

    pub(crate) fn pop_after(&mut self, mark: TrailMark) -> impl Iterator<Item = TrailEntry> + '_ {
        self.entries.drain(mark.0..).rev()
    }
}

/// Mutable variable domains plus their reversible trail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomStore {
    doms: Vec<Dom>,
    trail: Trail,
}

impl DomStore {
    /// Construct a store in `VarId` order.
    #[must_use]
    pub fn new(doms: Vec<Dom>) -> Self {
        Self {
            doms,
            trail: Trail::default(),
        }
    }

    /// Number of variables.
    #[must_use]
    pub fn len(&self) -> usize {
        self.doms.len()
    }

    /// Whether no variables are present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.doms.is_empty()
    }

    /// Borrow a variable domain.
    #[must_use]
    pub fn domain(&self, var: VarId) -> &Dom {
        &self.doms[var.0]
    }

    /// Current reversible checkpoint.
    #[must_use]
    pub fn mark(&self) -> TrailMark {
        self.trail.mark()
    }

    /// Number of removals after `mark`.
    #[must_use]
    pub fn removals_since(&self, mark: TrailMark) -> usize {
        self.trail.len().saturating_sub(mark.0)
    }

    /// Remove one value and trail the mutation.
    pub fn remove(&mut self, var: VarId, value: u16) -> bool {
        if self.doms[var.0].remove(value) {
            self.trail.push(TrailEntry { var, value });
            true
        } else {
            false
        }
    }

    /// Restrict a variable to `allowed`, returning whether it changed.
    pub fn intersect(&mut self, var: VarId, allowed: &Dom) -> bool {
        let remove = self
            .domain(var)
            .iter()
            .filter(|value| !allowed.contains(*value))
            .collect::<Vec<_>>();
        let changed = !remove.is_empty();
        for value in remove {
            self.remove(var, value);
        }
        changed
    }

    /// Assign exactly one value by removing all alternatives.
    pub fn assign(&mut self, var: VarId, value: u16) -> bool {
        if !self.domain(var).contains(value) {
            return false;
        }
        let remove = self
            .domain(var)
            .iter()
            .filter(|candidate| *candidate != value)
            .collect::<Vec<_>>();
        for candidate in remove {
            self.remove(var, candidate);
        }
        true
    }

    /// Restore the bit-for-bit state at `mark`.
    pub fn undo_to(&mut self, mark: TrailMark) {
        let restored = self.trail.pop_after(mark).collect::<Vec<_>>();
        for entry in restored {
            self.doms[entry.var.0].insert(entry.value);
        }
    }

    /// Domains in variable order.
    #[must_use]
    pub fn domains(&self) -> &[Dom] {
        &self.doms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn bitset_operations_cover_word_boundaries() {
        let mut dom = Dom::from_values([0, 63, 64, 127, 128, 255]);
        assert_eq!(dom.len(), 6);
        assert_eq!(dom.min(), Some(0));
        assert_eq!(dom.max(), Some(255));
        assert_eq!(
            dom.iter().collect::<Vec<_>>(),
            vec![0, 63, 64, 127, 128, 255]
        );
        assert!(dom.remove(64));
        assert!(!dom.remove(64));
        assert!(!dom.contains(64));
    }

    #[test]
    fn singleton_is_exact() {
        assert_eq!(Dom::from_values([17]).is_singleton(), Some(17));
        assert_eq!(Dom::from_values([17, 18]).is_singleton(), None);
        assert_eq!(Dom::empty().is_singleton(), None);
    }

    proptest! {
        #[test]
        fn trail_restores_bit_for_bit(removals in proptest::collection::vec(0_u16..128, 0..300)) {
            let original = Dom::from_values(0_u16..128);
            let mut store = DomStore::new(vec![original]);
            let mark = store.mark();
            for value in removals {
                store.remove(VarId(0), value);
            }
            store.undo_to(mark);
            prop_assert_eq!(store.domain(VarId(0)).words(), original.words());
        }
    }
}
