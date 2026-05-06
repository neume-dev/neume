//! Genre and tradition recipe data.
//!
//! Each module here is a *pure-data* port of a legacy
//! `neume.genres.recipes.*` Python file. Adding a new tradition
//! recipe in any module is a single new constant entry plus a
//! one-line lookup-table addition; there is no class hierarchy and
//! no logic above the data.
//!
//! Today the crate ships the three lightest modules: groove
//! templates (used by [`neume_lens::apply_groove_template`]), bass
//! velocity-tier cells, and named per-bar step-position patterns.

#![doc(html_root_url = "https://docs.rs/neume-genres/0.0.0")]

pub mod bass_cells;
pub mod groove_templates;
pub mod positions;

pub use crate::bass_cells::{
    BassCell, DEEPTECH_CELLS, DEEPTECH_SPARSE_CELLS, VelTier, deeptech_cell, deeptech_sparse_cell,
};
pub use crate::groove_templates::{GROOVE_TEMPLATES, groove_template};
pub use crate::positions::{
    BASS_VOICING_PATTERNS, BassVoicingPattern, BassVoicingTriple, POSITION_PATTERNS,
    PositionPattern, bass_voicing, position_pattern,
};
