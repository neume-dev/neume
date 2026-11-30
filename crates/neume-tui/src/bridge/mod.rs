//! Bridge between the UI thread and the rest of the workspace.
//!
//! The UI thread is purely a renderer. It reads from a typed
//! [`snapshot::Snapshot`] pulled at 30 Hz and writes only through the
//! [`live::Command`] channel; both directions are non-blocking so the
//! audio thread is never gated on the terminal.

pub mod dsl;
pub mod live;
pub mod rt;
pub mod snapshot;
