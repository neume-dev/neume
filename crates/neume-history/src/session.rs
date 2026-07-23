//! Program-shaped writer over the composition revision DAG.

use std::path::Path;

use neume_dsl::ast::Program;
use neume_dsl::bridge::{BridgeError, program_schema};

use crate::{History, HistoryError, MergeOutcome, Revision};

/// Errors raised by [`SessionHistory`].
#[derive(Debug, thiserror::Error)]
pub enum SessionHistoryError {
    /// Program-to-schema lowering failed.
    #[error(transparent)]
    Bridge(#[from] BridgeError),
    /// Revision storage or traversal failed.
    #[error(transparent)]
    History(#[from] HistoryError),
    /// An operation requiring a committed HEAD saw an empty history.
    #[error("history has no revisions")]
    NoRevisions,
    /// Bisect endpoints did not satisfy the good/bad contract.
    #[error(
        "bisect requires a good revision where the predicate is false and a bad revision where it is true"
    )]
    InvalidBisectBounds,
}

/// Result alias for session-history operations.
pub type Result<T> = std::result::Result<T, SessionHistoryError>;

/// A persistent program history with a stable commit author.
pub struct SessionHistory {
    history: History,
    author: String,
}

impl SessionHistory {
    /// Open an existing history, or initialize one at a fresh path.
    ///
    /// # Errors
    ///
    /// Returns a storage error if the repository cannot be opened or
    /// initialized.
    pub fn open(store_path: &Path, author: &str) -> Result<Self> {
        let history = if store_path.join(".panproto").exists() {
            History::open(store_path)?
        } else {
            History::init(store_path)?
        };
        Ok(Self {
            history,
            author: author.to_owned(),
        })
    }

    /// Commit a program unless its schema already equals HEAD.
    ///
    /// # Errors
    ///
    /// Returns a lowering or storage error.
    pub fn commit_program(&mut self, program: &Program, message: &str) -> Result<Revision> {
        let schema = program_schema(program)?;
        if let Some(head) = self.history.head()? {
            let head_schema = self.history.schema_at(head)?;
            if panproto_vcs::hash::hash_schema(&head_schema).map_err(HistoryError::from)?
                == panproto_vcs::hash::hash_schema(&schema).map_err(HistoryError::from)?
            {
                return Ok(head);
            }
        }
        Ok(self.history.commit_schema(&schema, message, &self.author)?)
    }

    /// Create a named jam branch at a revision.
    ///
    /// # Errors
    ///
    /// Returns a storage error when the ref cannot be created.
    pub fn branch_jam(&mut self, name: &str, at: Revision) -> Result<()> {
        Ok(self.history.branch(name, at)?)
    }

    /// Merge a named branch into the checked-out branch.
    ///
    /// # Errors
    ///
    /// Returns a storage or merge error.
    pub fn merge_take(&mut self, branch: &str) -> Result<MergeOutcome> {
        Ok(self.history.merge(branch, &self.author)?)
    }

    /// Return the revision that introduced the section covering a bar.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty history, an uncovered bar, or a
    /// storage failure.
    pub fn blame_bar(&self, bar: u32) -> Result<Revision> {
        let head = self
            .history
            .head()?
            .ok_or(SessionHistoryError::NoRevisions)?;
        Ok(self
            .history
            .blame_vertex(head, &format!("bar.{bar}"))?
            .revision)
    }

    /// Find the first revision on the good-to-bad path for which a
    /// regression predicate is true.
    ///
    /// # Errors
    ///
    /// Returns an error if no DAG path exists, storage fails, or the
    /// endpoints violate the false-at-good/true-at-bad contract.
    pub fn bisect_regression<P>(
        &self,
        good: Revision,
        bad: Revision,
        mut predicate: P,
    ) -> Result<Revision>
    where
        P: FnMut(Revision) -> bool,
    {
        if predicate(good) || !predicate(bad) {
            return Err(SessionHistoryError::InvalidBisectBounds);
        }
        let path = self.history.path(good, bad)?;
        let mut low = 1;
        let mut high = path.len() - 1;
        while low < high {
            let middle = low + (high - low) / 2;
            if predicate(path[middle]) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        Ok(path[low])
    }

    /// Borrow the underlying history facade for log and inspection.
    #[must_use]
    pub const fn history(&self) -> &History {
        &self.history
    }

    /// Mutably borrow the underlying history facade.
    #[must_use]
    pub const fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }
}
