//! Resolved mixer sources shared by rendering and output adapters.

/// A stereo source in one prepared mixer layout.
///
/// Indices refer to the track or group order of that layout. Resolve authored
/// names again when the layout changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MixBus {
    /// Ordinary MIDI or audio track, indexed in track order.
    Track(usize),
    /// Submix group, indexed in group order.
    Group(usize),
    /// Send return, indexed in track order.
    Send(usize),
    /// Master bus at the stage selected by the caller.
    Master,
}
