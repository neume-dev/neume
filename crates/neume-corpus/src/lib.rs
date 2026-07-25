//! Repertoire ingestion and checked feature-distribution pooling.
//!
//! Score parsing is delegated to `neume-foreign`'s registered grammars and
//! dedicated score importers. Feature extraction is delegated to registered
//! `neume-analysis` analyzers. This crate owns only corpus-level marshalling,
//! sufficient statistics, and persistence.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod corpus;

pub use corpus::{
    CorpusError, FeatureDistribution, MAX_FEATURE_DIMS, commit_distributions, distill,
    distributions_from_schema, distributions_olog, distributions_to_schema, ingest,
};
