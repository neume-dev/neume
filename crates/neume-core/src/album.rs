//! An album: an ordered collection of [`Composition`]s.

use serde::{Deserialize, Serialize};

use crate::composition::Composition;

/// A named ordered set of compositions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Album {
    /// Album title.
    pub title: String,
    /// Tracks in playback order.
    pub tracks: Vec<Composition>,
}

impl Album {
    /// Construct an album.
    pub fn new(title: impl Into<String>, tracks: Vec<Composition>) -> Self {
        Self {
            title: title.into(),
            tracks,
        }
    }

    /// Number of tracks.
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    /// `true` iff the album has no tracks.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }
}
