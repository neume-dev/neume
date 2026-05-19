//! An album: an ordered collection of [`Composition`]s.

use serde::{Deserialize, Serialize};

use crate::composition::Composition;
use crate::event::Event;

/// A named ordered set of compositions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "E: Event", deserialize = "E: Event"))]
pub struct Album<E: Event> {
    /// Album title.
    pub title: String,
    /// Tracks in playback order.
    pub tracks: Vec<Composition<E>>,
}

impl<E: Event> Default for Album<E> {
    fn default() -> Self {
        Self {
            title: String::new(),
            tracks: Vec::new(),
        }
    }
}

impl<E: Event> Album<E> {
    /// Construct an album.
    pub fn new(title: impl Into<String>, tracks: Vec<Composition<E>>) -> Self {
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
