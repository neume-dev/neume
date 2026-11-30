//! Hierarchical, splittable random seeds.
//!
//! A [`SeedPath`] identifies a draw site by a root seed and an ordered
//! sequence of prefix-free labels. Each label is absorbed into a 32-byte
//! ChaCha key without reading from sibling streams.
//!
//! ## Reproducibility law
//!
//! - **Determinism:** realizing the same path twice yields identical streams.
//! - **Prefix-freeness:** distinct label sequences such as `["ab", "c"]` and
//!   `["a", "bc"]` derive distinct streams.
//! - **Sibling stability:** the stream at `p.child(a)` is a pure function of
//!   `p` and `a`, independent of draws made at `p.child(b)`.
//! - **Override coherence:** rebasing one subtree at an explicit root changes
//!   no stream outside that subtree.
//!
//! These laws are property-tested below. The carrier is infinite, so they are
//! not suitable for finite `check_model` certification.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

/// One component of a hierarchical seed path.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeedLabel {
    /// A semantic, edit-stable name.
    Name(String),
    /// An ordered occurrence or cycle index.
    Index(u64),
}

/// A root seed plus an ordered sequence of draw-site labels.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SeedPath {
    root: u64,
    labels: Vec<SeedLabel>,
}

impl SeedPath {
    /// Construct an empty path at `root`.
    #[must_use]
    pub const fn root(root: u64) -> Self {
        Self {
            root,
            labels: Vec::new(),
        }
    }

    /// Append one label without mutating this path.
    #[must_use]
    pub fn child(&self, label: SeedLabel) -> Self {
        let mut labels = self.labels.clone();
        labels.push(label);
        Self {
            root: self.root,
            labels,
        }
    }

    /// Rebase this subtree at an explicit root seed.
    ///
    /// The path labels are retained, while paths outside this returned value
    /// remain unchanged because [`SeedPath`] is immutable.
    #[must_use]
    pub fn rebase(&self, root: u64) -> Self {
        Self {
            root,
            labels: self.labels.clone(),
        }
    }

    /// Realize this path as a deterministic ChaCha8 stream.
    #[must_use]
    pub fn rng(&self) -> ChaCha8Rng {
        let mut root_rng = ChaCha8Rng::seed_from_u64(self.root);
        let mut key = [0_u8; 32];
        root_rng.fill_bytes(&mut key);

        for label in &self.labels {
            let encoded = encode_label(label);
            for chunk in encoded.chunks(32) {
                let mut block = [0_u8; 32];
                block[..chunk.len()].copy_from_slice(chunk);
                for (key_byte, block_byte) in key.iter_mut().zip(block) {
                    *key_byte ^= block_byte;
                }
                let mut absorb = ChaCha8Rng::from_seed(key);
                absorb.fill_bytes(&mut key);
            }
        }

        ChaCha8Rng::from_seed(key)
    }

    /// Draw the first `u64` from this path's stream.
    #[must_use]
    pub fn draw_u64(&self) -> u64 {
        self.rng().next_u64()
    }

    /// Root seed carried by this path.
    #[must_use]
    pub const fn root_seed(&self) -> u64 {
        self.root
    }

    /// Labels carried by this path in derivation order.
    #[must_use]
    pub fn labels(&self) -> &[SeedLabel] {
        &self.labels
    }
}

fn encode_label(label: &SeedLabel) -> Vec<u8> {
    match label {
        SeedLabel::Name(name) => {
            let mut encoded = Vec::with_capacity(9 + name.len());
            encoded.push(0x00);
            encoded.extend_from_slice(&(name.len() as u64).to_le_bytes());
            encoded.extend_from_slice(name.as_bytes());
            encoded
        }
        SeedLabel::Index(index) => {
            let mut encoded = Vec::with_capacity(9);
            encoded.push(0x01);
            encoded.extend_from_slice(&index.to_le_bytes());
            encoded
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rand_chacha::rand_core::Rng;

    fn stream(path: &SeedPath) -> [u64; 4] {
        let mut rng = path.rng();
        [
            rng.next_u64(),
            rng.next_u64(),
            rng.next_u64(),
            rng.next_u64(),
        ]
    }

    proptest! {
        #[test]
        fn determinism(root: u64, names in prop::collection::vec(".*", 0..8)) {
            let path = names.into_iter().fold(SeedPath::root(root), |path, name| {
                path.child(SeedLabel::Name(name))
            });
            prop_assert_eq!(stream(&path), stream(&path));
        }

        #[test]
        fn sibling_stability(root: u64, left: String, right: String) {
            let parent = SeedPath::root(root);
            let left_path = parent.child(SeedLabel::Name(left));
            let before = stream(&left_path);
            let _ = stream(&parent.child(SeedLabel::Name(right)));
            prop_assert_eq!(before, stream(&left_path));
        }

        #[test]
        fn override_coherence(root: u64, override_root: u64, name: String) {
            let parent = SeedPath::root(root);
            let outside = parent.child(SeedLabel::Name("outside".into()));
            let before = stream(&outside);
            let subtree = parent.child(SeedLabel::Name(name));
            let _ = stream(&subtree.rebase(override_root));
            prop_assert_eq!(before, stream(&outside));
        }

        #[test]
        fn name_and_index_tags_are_distinct(root: u64, index: u64) {
            let parent = SeedPath::root(root);
            let named = parent.child(SeedLabel::Name(index.to_string()));
            let indexed = parent.child(SeedLabel::Index(index));
            prop_assert_ne!(stream(&named), stream(&indexed));
        }

        #[test]
        fn prefix_free_name_sequences_derive_distinct_streams(root: u64) {
            let root = SeedPath::root(root);
            let left = root
                .child(SeedLabel::Name("ab".into()))
                .child(SeedLabel::Name("c".into()));
            let right = root
                .child(SeedLabel::Name("a".into()))
                .child(SeedLabel::Name("bc".into()));
            prop_assert_ne!(stream(&left), stream(&right));
        }
    }

    #[test]
    fn child_is_pure_append() {
        let parent = SeedPath::root(3).child(SeedLabel::Name("voice".into()));
        let child = parent.child(SeedLabel::Index(2));
        assert_eq!(parent.labels().len(), 1);
        assert_eq!(child.labels().len(), 2);
    }
}
