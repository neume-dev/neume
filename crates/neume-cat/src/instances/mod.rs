//! Bundled mathematical instances of the categorical theories.
//!
//! These are mathematical objects, not cultural artifacts. `Z12` is the cyclic
//! group of order 12 (the chromatic interval group of 12-TET); `Zn<N>` generalizes
//! to any finite cyclic group. Specific musical conventions are user-authored
//! `.neu` genres that bind to these instances by name through the recipe
//! fibration exposed by `neume-recipe`.

pub mod additive_coalgebra;
pub mod clock_groupoid;
pub mod cyclic_list_comonad;
pub mod cyclic_tower2;
pub mod density_action;
pub mod ensemble_operad;
pub mod free_abelian;
pub mod indiscrete_groupoid;
pub mod modal_frame;
pub mod n_edo;
pub mod onset_set;
pub mod option_applicative;
pub mod option_default_merge;
pub mod option_monad;
pub mod phase_coalgebra;
pub mod plr_groupoid;
pub mod rational_warp;
pub mod series;
pub mod sieve;
pub mod temporal_media;
pub mod twelve_tet;
pub mod weighted_path;
pub mod z3_coalgebra;
pub mod zn;
