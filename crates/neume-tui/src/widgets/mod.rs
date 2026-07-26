//! Renderable panels.
//!
//! Each submodule renders one rectangular region of the screen. The
//! widgets read from [`crate::app::App`] (which itself reads from the
//! [`crate::bridge::snapshot::Snapshot`]) and write through
//! [`ratatui::Frame`]; none of them touch the engine directly.

pub mod ast_inspector;
pub mod command_bar;
pub mod completion_popup;
pub mod diagnostic_pane;
pub mod effect_picker;
pub mod genre_tree;
pub mod handler_pane;
pub mod help_overlay;
pub mod instrument_picker;
pub mod language_view_picker;
pub mod log_pane;
pub mod lufs;
pub mod meter_strip;
pub mod midi_monitor;
pub mod plugin_pane;
pub mod preset_picker;
pub mod scope;
pub mod session_grid;
pub mod source_pane;
pub mod spectrum;
pub mod status_bar;
pub mod structure_inspector;
pub mod timeline;
pub mod title;
pub mod transform_chain;
pub mod transport_bar;
pub mod tutorial_overlay;
pub mod undo_list;
