//! Reproducible stochastic primitives for composition and performance.

#![doc(html_root_url = "https://docs.rs/neume-stoch/0.1.0")]

pub mod mass;
pub mod seed;

pub use mass::{Mass, MassError};
pub use seed::{SeedLabel, SeedPath};
