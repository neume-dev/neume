//! Revisioned live application commands, queries, and bounded subscriptions.

#![doc(html_root_url = "https://docs.rs/neume-control/0.1.0")]

// The implementation is split into focused owner and protocol modules.
mod application;
mod jsonrpc;

pub use application::*;
pub use jsonrpc::*;
