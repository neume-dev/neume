//! Standard MIDI File (Type 0) writer.

use std::path::Path;

use midly::num::{u4, u7, u15, u24, u28};
use midly::{
    Format, Header, MetaMessage, MidiMessage, PitchBend, Smf, Timing, Track, TrackEvent,
    TrackEventKind,
};
use neume_core::ticks::{Meter, Ticks};
use neume_core::{
    CycleForm, Event, MidiEvent, MidiPitchScope, Pattern, PitchBendEvent, PitchBendRange,
    PitchGesture, PitchGestureApproximation, PitchGestureError, PitchGestureEvidence,
    PitchGestureTarget, StrokeClass,
};

use crate::control::{ControlEvent, ControlPattern};
use crate::report::TargetDiagnosticDescriptor;

/// Export-report diagnostics owned by the ordinary MIDI writer.
pub const MIDI_REPORT_DIAGNOSTICS: &[TargetDiagnosticDescriptor] = &[
    TargetDiagnosticDescriptor::new(
        "neume_output::midi",
        "midi.section_structure_not_emitted",
        "SMF output does not encode Neume section identities or boundaries",
    ),
    TargetDiagnosticDescriptor::new(
        "neume_output::midi",
        "midi.sends_effects_not_emitted",
        "SMF output does not encode Neume sends or effects",
    ),
];

/// Errors raised while writing a MIDI file.
#[derive(Debug, thiserror::Error)]
pub enum MidiWriteError {
    /// A typed continuous pitch gesture could not be represented under the
    /// caller's explicit target policy.
    #[error(transparent)]
    PitchGesture(#[from] PitchGestureError),
    /// The supplied tempo did not fit into the 24-bit microseconds-per-
    /// quarter-note field of a `MetaMessage::Tempo`.
    #[error("tempo {bpm} BPM is out of the MIDI tempo range")]
    TempoOutOfRange {
        /// The offending tempo, in beats per minute.
        bpm: f64,
    },
    /// `ppq` did not fit into the 15-bit ticks-per-quarter-note field
    /// of an SMF metric `Timing`.
    #[error("PPQ {ppq} does not fit into a 15-bit metric SMF timing field")]
    PpqOutOfRange {
        /// The offending PPQ value.
        ppq: u32,
    },
    /// I/O error while creating directories or writing the file.
    #[error("MIDI write I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Explicit ordinary MIDI capabilities and approximation policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiPitchGestureOptions {
    /// Symmetric pitch-bend sensitivity configured through RPN 0,0.
    pub bend_range: PitchBendRange,
    /// Required acknowledgement of channel-wide MIDI pitch semantics.
    pub scope: MidiPitchScope,
    /// Finite curve sampling and overflow behavior.
    pub approximation: PitchGestureApproximation,
}

/// One tempo change on a Standard MIDI File's conductor timeline.
///
/// A caller materialises a program's tempo automation (including ramps
/// sampled to a staircase) into a chronological slice of these; the
/// writer emits one `MetaMessage::Tempo` per entry at its tick.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TempoChange {
    /// Absolute tick at which this BPM takes effect.
    pub tick: Ticks,
    /// BPM in force from `tick` until the next change.
    pub bpm: f64,
}

/// File-level metadata forwarded into a Standard MIDI File.
///
/// `title`, when non-empty, is used as the track name whenever the
/// caller passes an empty `track_name`. `composer` and `album`, when
/// present, are emitted as a single `MetaMessage::Copyright` meta at
/// tick 0. `meter` is emitted as a `MetaMessage::TimeSignature` meta
/// at tick 0. `tempo`, when non-empty, drives the tempo timeline: the
/// entry at tick 0 sets the header `Tempo` meta and every later entry
/// emits an additional `Tempo` meta at its tick. An empty `tempo`
/// falls back to a single header `Tempo` from the `bpm` argument.
#[derive(Copy, Clone, Debug, Default)]
pub struct MidiMetadata<'a> {
    /// Work title. Used as the track-name fallback when the explicit
    /// `track_name` is empty.
    pub title: &'a str,
    /// Composer credit, emitted into the copyright meta.
    pub composer: &'a str,
    /// Album/collection credit, emitted into the copyright meta.
    pub album: &'a str,
    /// Time signature emitted as a `MetaMessage::TimeSignature` at
    /// tick 0. Defaults to 4/4 via [`Meter::standard`].
    pub meter: Meter,
    /// Optional grouped cycle emitted as marker metadata at group onsets.
    pub cycle: Option<&'a CycleForm>,
    /// Chronological tempo timeline. Empty means "one constant tempo
    /// from the `bpm` argument".
    pub tempo: &'a [TempoChange],
}

impl MidiMetadata<'_> {
    /// Assemble the copyright-meta text from `composer`/`album`.
    /// Returns an empty string when both are absent, in which case no
    /// copyright meta is emitted.
    pub(crate) fn copyright_text(&self) -> String {
        match (self.composer.is_empty(), self.album.is_empty()) {
            (false, false) => format!("{}, {}", self.composer, self.album),
            (false, true) => self.composer.to_owned(),
            (true, false) => self.album.to_owned(),
            (true, true) => String::new(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Priority {
    #[cfg_attr(not(feature = "mpe"), allow(dead_code))]
    MpeSetup = 0,
    Marker = 1,
    Tempo = 2,
    NoteOff = 3,
    PitchBend = 4,
    ControlChange = 5,
    NoteOn = 6,
    NoteOffInstant = 7,
}

#[derive(Debug)]
pub(crate) struct AbsoluteEvent<'a> {
    pub(crate) tick: Ticks,
    pub(crate) priority: Priority,
    pub(crate) kind: TrackEventKind<'a>,
}

/// Build a `MetaMessage::TimeSignature` from a [`Meter`].
///
/// The SMF denominator is stored as a power of two: `beat_unit = 4`
/// (quarter) encodes as `2`, `beat_unit = 8` (eighth) as `3`, and so
/// on. Non-power-of-two beat units round down to the nearest power via
/// `trailing_zeros`. The MIDI clock fields use the conventional `24`
/// clocks per metronome click and `8` thirty-second notes per quarter.
pub(crate) fn time_signature_meta(meter: Meter) -> MetaMessage<'static> {
    let numerator = meter.beats_per_bar.clamp(1, 255) as u8;
    let denominator_pow2 = meter.beat_unit.max(1).trailing_zeros().min(255) as u8;
    MetaMessage::TimeSignature(numerator, denominator_pow2, 24, 8)
}

pub(crate) fn cycle_marker_events(cycle: &CycleForm) -> Vec<AbsoluteEvent<'_>> {
    cycle
        .group_boundaries()
        .into_iter()
        .zip(cycle.group_labels())
        .map(|(tick, label)| {
            let text: &[u8] = match label {
                StrokeClass::Anchor => b"cycle:anchor",
                StrokeClass::Stressed => b"cycle:stressed",
                StrokeClass::Unstressed => b"cycle:unstressed",
                StrokeClass::Khali => b"cycle:khali",
                StrokeClass::Open(name) => name.as_bytes(),
            };
            AbsoluteEvent {
                tick,
                priority: Priority::Marker,
                kind: TrackEventKind::Meta(MetaMessage::Marker(text)),
            }
        })
        .collect()
}

pub(crate) fn bpm_to_tempo_us(bpm: f64) -> Result<u24, MidiWriteError> {
    let tempo = 60_000_000.0 / bpm;
    if !tempo.is_finite() || tempo <= 0.0 || tempo > f64::from(0x00FF_FFFFu32) {
        return Err(MidiWriteError::TempoOutOfRange { bpm });
    }
    Ok(u24::from(tempo as u32))
}

/// Assemble the note-on/note-off and continuous-controller events for a
/// single voice as chronologically unsorted [`AbsoluteEvent`]s. The
/// caller sorts them (with any conductor-track metas) before emitting.
/// Zero-velocity events are skipped; controller channels, numbers, and
/// values are clamped to their MIDI ranges.
fn note_and_cc_events(
    pattern: &Pattern<MidiEvent>,
    controls: &[ControlPattern],
) -> Vec<AbsoluteEvent<'static>> {
    let mut events: Vec<AbsoluteEvent<'static>> = Vec::with_capacity(pattern.len() * 2);
    for ev in pattern.events() {
        if ev.velocity() == 0 {
            continue;
        }
        events.push(AbsoluteEvent {
            tick: ev.start_tick(),
            priority: Priority::NoteOn,
            kind: TrackEventKind::Midi {
                channel: u4::from(ev.channel()),
                message: MidiMessage::NoteOn {
                    key: u7::from(ev.pitch()),
                    vel: u7::from(ev.velocity()),
                },
            },
        });
        events.push(AbsoluteEvent {
            tick: ev.end_tick(),
            priority: if ev.duration_ticks() == 0 {
                Priority::NoteOffInstant
            } else {
                Priority::NoteOff
            },
            kind: TrackEventKind::Midi {
                channel: u4::from(ev.channel()),
                message: MidiMessage::NoteOff {
                    key: u7::from(ev.pitch()),
                    vel: u7::from(0),
                },
            },
        });
    }
    events.extend(control_events(controls));
    events
}

/// Assemble controller events without requiring a note-pattern type.
pub(crate) fn control_events(controls: &[ControlPattern]) -> Vec<AbsoluteEvent<'static>> {
    let mut events = Vec::new();
    for cp in controls {
        for cc in &cp.events {
            events.push(AbsoluteEvent {
                tick: cc.start_tick,
                priority: Priority::ControlChange,
                kind: TrackEventKind::Midi {
                    channel: u4::from(cc.channel.min(15)),
                    message: MidiMessage::Controller {
                        controller: u7::from(cc.cc_number.min(127)),
                        value: u7::from(cc.value.min(127)),
                    },
                },
            });
        }
    }
    events
}

/// Assemble the interior tempo-change metas (every entry after tick 0)
/// as [`AbsoluteEvent`]s. The tick-0 entry, when present, sets the
/// header `Tempo` meta and is handled by the caller, so it is skipped
/// here. A ramp arrives already sampled to a staircase of entries.
pub(crate) fn tempo_change_events(
    tempo: &[TempoChange],
) -> Result<Vec<AbsoluteEvent<'static>>, MidiWriteError> {
    let mut events: Vec<AbsoluteEvent<'static>> = Vec::new();
    for change in tempo {
        if change.tick <= 0 {
            continue;
        }
        events.push(AbsoluteEvent {
            tick: change.tick,
            priority: Priority::Tempo,
            kind: TrackEventKind::Meta(MetaMessage::Tempo(bpm_to_tempo_us(change.bpm)?)),
        });
    }
    Ok(events)
}

/// Delta-encode `events` (already sorted chronologically) into `track`,
/// then append an End-of-Track meta padded so the track spans at least
/// `min_end_tick` absolute ticks. Padding keeps every track in a Type 1
/// arrangement the same length even when a voice finishes early.
pub(crate) fn finish_track<'a>(
    track: &mut Track<'a>,
    events: Vec<AbsoluteEvent<'a>>,
    min_end_tick: Option<Ticks>,
) {
    let mut current: Ticks = 0;
    for ev in events {
        let delta = (ev.tick - current).max(0) as u32;
        track.push(TrackEvent {
            delta: u28::from(delta),
            kind: ev.kind,
        });
        current = ev.tick;
    }
    let eot_delta = match min_end_tick {
        Some(end) if end > current => (end - current) as u32,
        _ => 0,
    };
    track.push(TrackEvent {
        delta: u28::from(eot_delta),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
}

/// Write `pattern` (and any optional `controls`) as a Type 0 SMF at
/// `path`.
///
/// `track_name` overrides the MIDI track name; an empty string falls
/// back to `pattern.name` and finally to `"neume"`. The tempo is
/// embedded as a `MetaMessage::Tempo`; consumers that honour embedded
/// tempo (most DAWs) will play the file back at `bpm`.
///
/// `min_end_tick` optionally pads the End-of-Track meta event to at
/// least the given absolute tick. Without it, EOT lands at the last
/// note-off, which means voices that finish early (e.g. one that
/// plays only a 21-bar climax window inside a 1195-bar arrangement)
/// produce SMF files of different lengths than peer voices in the
/// same arrangement. Passing the arrangement's total tick count
/// keeps every per-voice MIDI file the same length, which is what
/// DAWs need when each voice is imported onto its own track.
///
/// This forwards no file metadata; call [`write_midi_with_metadata`]
/// to embed a title, composer, or album.
pub fn write_midi(
    pattern: &Pattern<MidiEvent>,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
    min_end_tick: Option<Ticks>,
) -> Result<(), MidiWriteError> {
    write_midi_with_metadata(
        pattern,
        path,
        bpm,
        ppq,
        track_name,
        controls,
        min_end_tick,
        &MidiMetadata::default(),
    )
}

/// Write `pattern` as a Type 0 SMF, embedding file [`MidiMetadata`].
///
/// Behaves exactly like [`write_midi`] for the note, control, tempo,
/// and End-of-Track content. In addition:
///
/// - When `track_name` is empty and `meta.title` is non-empty, the
///   title becomes the track name (before the `pattern.name` and
///   `"neume"` fallbacks).
/// - When `meta.composer` or `meta.album` is present, a
///   `MetaMessage::Copyright` carrying `"composer, album"` (whichever
///   are present) is emitted at tick 0.
/// - `meta.meter` is emitted as a `MetaMessage::TimeSignature` at
///   tick 0 (defaulting to 4/4).
// Keep the simple writer's scalar calling convention aligned with
// `write_midi` and the bend-capable variant.  `MidiMetadata` already
// collects the extensible file-level concerns; wrapping these stable
// transport arguments in a second options layer would only duplicate it.
#[allow(clippy::too_many_arguments)]
pub fn write_midi_with_metadata(
    pattern: &Pattern<MidiEvent>,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
    min_end_tick: Option<Ticks>,
    meta: &MidiMetadata<'_>,
) -> Result<(), MidiWriteError> {
    write_midi_with_metadata_and_bends(
        pattern,
        &Pattern::from_events([], "pitch bends"),
        path,
        bpm,
        ppq,
        track_name,
        controls,
        min_end_tick,
        meta,
    )
}

/// Write a Type 0 MIDI file with an explicit pitch-bend stream alongside
/// notes, controllers, tempo, and metadata.
#[allow(clippy::too_many_arguments)]
pub fn write_midi_with_metadata_and_bends(
    pattern: &Pattern<MidiEvent>,
    bends: &Pattern<PitchBendEvent>,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
    min_end_tick: Option<Ticks>,
    meta: &MidiMetadata<'_>,
) -> Result<(), MidiWriteError> {
    if ppq == 0 || ppq > 0x7FFF {
        return Err(MidiWriteError::PpqOutOfRange { ppq });
    }

    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let header = Header::new(Format::SingleTrack, Timing::Metrical(u15::from(ppq as u16)));

    let resolved_name = if !track_name.is_empty() {
        track_name.to_owned()
    } else if !meta.title.is_empty() {
        meta.title.to_owned()
    } else if !pattern.name.is_empty() {
        pattern.name.clone()
    } else {
        "neume".to_owned()
    };

    let copyright = meta.copyright_text();

    // The header tempo comes from the tick-0 timeline entry when a
    // tempo timeline is supplied, falling back to the `bpm` argument.
    let header_bpm = meta
        .tempo
        .iter()
        .find(|c| c.tick <= 0)
        .map_or(bpm, |c| c.bpm);
    let tempo = bpm_to_tempo_us(header_bpm)?;

    // Later tempo entries interleave into the event stream as
    // additional `Tempo` metas alongside the voice's note and CC events.
    let mut events: Vec<AbsoluteEvent<'_>> = tempo_change_events(meta.tempo)?;
    if let Some(cycle) = meta.cycle {
        events.extend(cycle_marker_events(cycle));
    }
    events.extend(note_and_cc_events(pattern, controls));
    events.extend(pitch_bend_events(bends));
    events.sort_by_key(|e| (e.tick, e.priority as u8));

    let mut track: Track<'_> = Track::new();
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::TrackName(resolved_name.as_bytes())),
    });
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::Tempo(tempo)),
    });
    let time_sig = time_signature_meta(meta.meter);
    track.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(time_sig),
    });
    if !copyright.is_empty() {
        track.push(TrackEvent {
            delta: u28::from(0u32),
            kind: TrackEventKind::Meta(MetaMessage::Copyright(copyright.as_bytes())),
        });
    }

    finish_track(&mut track, events, min_end_tick);

    let smf = Smf {
        header,
        tracks: vec![track],
    };
    smf.save(path_ref)?;
    Ok(())
}

/// Write target-independent pitch gestures to ordinary MIDI.
///
/// Unlike the low-level bend writer, this entry point requires a declared bend
/// range, a finite approximation, and an explicit channel sharing decision.
/// It configures Pitch Bend Sensitivity with RPN 0,0 on every affected channel
/// and returns stable evidence for every realized gesture.
#[allow(clippy::too_many_arguments)]
pub fn write_midi_with_metadata_and_gestures(
    pattern: &Pattern<MidiEvent>,
    gestures: &[PitchGesture],
    options: MidiPitchGestureOptions,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
    min_end_tick: Option<Ticks>,
    meta: &MidiMetadata<'_>,
) -> Result<Vec<PitchGestureEvidence>, MidiWriteError> {
    let mut bends = Vec::new();
    let mut evidence = Vec::with_capacity(gestures.len());
    let mut channels = Vec::new();
    for gesture in gestures {
        let channel = gesture.source_channel();
        if !channels.contains(&channel) {
            channels.push(channel);
        }
        let target = PitchGestureTarget::midi(channel, options.bend_range, options.scope)?;
        let realized = gesture.realize(&target, options.approximation)?;
        let (gesture_bends, gesture_evidence) = realized.into_parts();
        bends.extend(gesture_bends);
        evidence.push(gesture_evidence);
    }
    let bends = Pattern::from_events(bends, format!("{}:pitch-gestures", pattern.name));
    let mut configured_controls = controls.to_vec();
    configured_controls.extend(
        channels
            .into_iter()
            .map(|channel| pitch_bend_range_controls(channel, options.bend_range)),
    );
    write_midi_with_metadata_and_bends(
        pattern,
        &bends,
        path,
        bpm,
        ppq,
        track_name,
        &configured_controls,
        min_end_tick,
        meta,
    )?;
    Ok(evidence)
}

fn pitch_bend_range_controls(channel: u8, range: PitchBendRange) -> ControlPattern {
    let semitones = range.semitones().floor() as u8;
    let cents = ((range.semitones() - f32::from(semitones)) * 100.0).round() as u8;
    ControlPattern::new(
        format!("pitch-bend-range-ch{channel}"),
        [
            (101, 0),
            (100, 0),
            (6, semitones),
            (38, cents.min(99)),
            (101, 127),
            (100, 127),
        ]
        .into_iter()
        .map(|(cc_number, value)| ControlEvent {
            start_tick: 0,
            cc_number,
            value,
            channel,
        })
        .collect(),
    )
}

fn pitch_bend_events(bends: &Pattern<PitchBendEvent>) -> Vec<AbsoluteEvent<'static>> {
    bends
        .events()
        .iter()
        .map(|bend| AbsoluteEvent {
            tick: bend.start_tick(),
            priority: Priority::PitchBend,
            kind: TrackEventKind::Midi {
                channel: u4::from(bend.channel()),
                message: MidiMessage::PitchBend {
                    bend: PitchBend::from_int(bend.value()),
                },
            },
        })
        .collect()
}

/// Write `voices` as a Type 1 (parallel) Standard MIDI File at `path`,
/// one track per voice behind a leading conductor track.
///
/// The header is [`Format::Parallel`]. Track 0 is a conductor track
/// carrying only timeline metadata: a track name (`meta.title`, or
/// `"neume"` when the title is empty), the tempo timeline (a header
/// `Tempo` from the tick-0 timeline entry or the `bpm` argument, plus
/// one `Tempo` meta per later entry), the [`MetaMessage::TimeSignature`]
/// derived from `meta.meter`, and a [`MetaMessage::Copyright`] when
/// `meta.composer` or `meta.album` is present. Each following track
/// carries one voice: a [`MetaMessage::TrackName`] from the voice name
/// followed by that voice's note and continuous-controller events.
///
/// `controls_per_voice[i]` supplies the CC streams merged into voice
/// `i`'s track; a voice with no matching entry (or an empty slice) emits
/// notes only. `min_end_tick` pads every track's End-of-Track meta to at
/// least that absolute tick so the conductor track and all voice tracks
/// share one length, which is what a DAW needs when importing the
/// parallel tracks onto a shared timeline.
pub fn write_multi_voice_midi(
    voices: &[(&str, &Pattern<MidiEvent>)],
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    controls_per_voice: &[&[ControlPattern]],
    meta: &MidiMetadata<'_>,
    min_end_tick: Option<Ticks>,
) -> Result<(), MidiWriteError> {
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = encode_multi_voice_midi(voices, bpm, ppq, controls_per_voice, meta, min_end_tick)?;
    std::fs::write(path_ref, bytes)?;
    Ok(())
}

/// Encode a Type 1 Standard MIDI File into deterministic bytes.
///
/// This is the binary framing owner used by the path writer and by semantic
/// translation routes.
pub fn encode_multi_voice_midi(
    voices: &[(&str, &Pattern<MidiEvent>)],
    bpm: f64,
    ppq: u32,
    controls_per_voice: &[&[ControlPattern]],
    meta: &MidiMetadata<'_>,
    min_end_tick: Option<Ticks>,
) -> Result<Vec<u8>, MidiWriteError> {
    if ppq == 0 || ppq > 0x7FFF {
        return Err(MidiWriteError::PpqOutOfRange { ppq });
    }

    let header = Header::new(Format::Parallel, Timing::Metrical(u15::from(ppq as u16)));

    // The header tempo comes from the tick-0 timeline entry when a
    // tempo timeline is supplied, falling back to the `bpm` argument.
    let header_bpm = meta
        .tempo
        .iter()
        .find(|c| c.tick <= 0)
        .map_or(bpm, |c| c.bpm);
    let header_tempo = bpm_to_tempo_us(header_bpm)?;

    let conductor_name = if meta.title.is_empty() {
        "neume".to_owned()
    } else {
        meta.title.to_owned()
    };
    let copyright = meta.copyright_text();

    let mut conductor: Track<'_> = Track::new();
    conductor.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::TrackName(conductor_name.as_bytes())),
    });
    conductor.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(MetaMessage::Tempo(header_tempo)),
    });
    conductor.push(TrackEvent {
        delta: u28::from(0u32),
        kind: TrackEventKind::Meta(time_signature_meta(meta.meter)),
    });
    if !copyright.is_empty() {
        conductor.push(TrackEvent {
            delta: u28::from(0u32),
            kind: TrackEventKind::Meta(MetaMessage::Copyright(copyright.as_bytes())),
        });
    }
    let mut conductor_events = tempo_change_events(meta.tempo)?;
    if let Some(cycle) = meta.cycle {
        conductor_events.extend(cycle_marker_events(cycle));
    }
    conductor_events.sort_by_key(|e| (e.tick, e.priority as u8));
    finish_track(&mut conductor, conductor_events, min_end_tick);

    // Resolve every voice's track name up front so the name storage
    // outlives the `TrackName` metas that borrow it.
    let resolved_names: Vec<String> = voices
        .iter()
        .map(|(name, pattern)| {
            if !name.is_empty() {
                (*name).to_owned()
            } else if !pattern.name.is_empty() {
                pattern.name.clone()
            } else {
                "neume".to_owned()
            }
        })
        .collect();

    let mut tracks: Vec<Track<'_>> = Vec::with_capacity(voices.len() + 1);
    tracks.push(conductor);

    for (i, (_name, pattern)) in voices.iter().enumerate() {
        let controls: &[ControlPattern] = controls_per_voice.get(i).copied().unwrap_or(&[]);
        let mut events = note_and_cc_events(pattern, controls);
        events.sort_by_key(|e| (e.tick, e.priority as u8));

        let mut track: Track<'_> = Track::new();
        track.push(TrackEvent {
            delta: u28::from(0u32),
            kind: TrackEventKind::Meta(MetaMessage::TrackName(resolved_names[i].as_bytes())),
        });
        finish_track(&mut track, events, min_end_tick);
        tracks.push(track);
    }

    let smf = Smf { header, tracks };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::{
        MidiEvent, MidiPitchScope, Pattern, PitchBendRange, PitchGesture,
        PitchGestureApproximation, PitchGestureCurve, PitchRangeOverflow,
    };

    #[test]
    fn ppq_out_of_range_is_rejected() {
        let p = Pattern::empty("p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        let err = write_midi(&p, &path, 120.0, 0, "", &[], None).unwrap_err();
        assert!(matches!(err, MidiWriteError::PpqOutOfRange { .. }));
    }

    #[test]
    fn in_memory_multi_voice_encoder_matches_path_writer() {
        let pattern = Pattern::from_events([MidiEvent::new(0, 480, 60, 93, 2).unwrap()], "voice");
        let voices = [("voice", &pattern)];
        let metadata = MidiMetadata {
            title: "Memory witness",
            ..MidiMetadata::default()
        };
        let encoded =
            encode_multi_voice_midi(&voices, 120.0, 480, &[], &metadata, Some(960)).unwrap();
        let file = tempfile::NamedTempFile::new().unwrap();
        write_multi_voice_midi(&voices, file.path(), 120.0, 480, &[], &metadata, Some(960))
            .unwrap();
        assert_eq!(encoded, std::fs::read(file.path()).unwrap());
    }

    #[test]
    fn negative_or_zero_bpm_is_rejected() {
        let p = Pattern::empty("p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        let err = write_midi(&p, &path, 0.0, 480, "", &[], None).unwrap_err();
        assert!(matches!(err, MidiWriteError::TempoOutOfRange { .. }));
    }

    #[test]
    fn empty_pattern_writes_a_valid_smf_with_meta_only() {
        let p = Pattern::empty("solo");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        write_midi(&p, &path, 120.0, 480, "", &[], None).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"MThd"));
    }

    #[test]
    fn explicit_pitch_bends_are_written_on_their_original_channel_and_tick() {
        let notes = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 3).unwrap()], "ornament");
        let bends = Pattern::from_events(
            [PitchBendEvent::new(120, 0, 2048, 3).unwrap()],
            "ornament:bends",
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ornament.mid");
        write_midi_with_metadata_and_bends(
            &notes,
            &bends,
            &path,
            120.0,
            480,
            "ornament",
            &[],
            None,
            &MidiMetadata::default(),
        )
        .unwrap();
        let bytes = std::fs::read(path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let mut tick = 0_u32;
        let bend = smf.tracks[0].iter().find_map(|event| {
            tick += u32::from(event.delta);
            match event.kind {
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::PitchBend { bend },
                } => Some((tick, channel.as_int(), bend.as_int())),
                _ => None,
            }
        });
        assert_eq!(bend, Some((120, 3, 2048)));
    }

    #[test]
    fn typed_midi_gesture_requires_and_records_channel_scope() {
        let notes = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 3).unwrap()], "gesture");
        let gestures =
            [
                PitchGesture::new(0, 480, 3, 60, PitchGestureCurve::smooth(0.0, 1.0).unwrap())
                    .unwrap(),
            ];
        let options = MidiPitchGestureOptions {
            bend_range: PitchBendRange::new(2.0).unwrap(),
            scope: MidiPitchScope::IsolatedChannel,
            approximation: PitchGestureApproximation::new(12, PitchRangeOverflow::Reject).unwrap(),
        };
        let file = tempfile::NamedTempFile::new().unwrap();
        let evidence = write_midi_with_metadata_and_gestures(
            &notes,
            &gestures,
            options,
            file.path(),
            120.0,
            480,
            "",
            &[],
            None,
            &MidiMetadata::default(),
        )
        .unwrap();
        assert_eq!(evidence.len(), 1);
        assert_eq!(
            evidence[0].midi_scope(),
            Some(MidiPitchScope::IsolatedChannel)
        );
        let bytes = std::fs::read(file.path()).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let controllers = smf.tracks[0]
            .iter()
            .filter_map(|event| match event.kind {
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::Controller { controller, value },
                } => Some((channel.as_int(), controller.as_int(), value.as_int())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            controllers
                .windows(4)
                .any(|events| { events == [(3, 101, 0), (3, 100, 0), (3, 6, 2), (3, 38, 0)] })
        );
    }

    #[test]
    fn pattern_round_trips_note_count() {
        let pat = Pattern::from_events(
            (0..4).map(|i| MidiEvent::new(i * 480, 240, 60 + i as u8, 100, 0).unwrap()),
            "p",
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.mid");
        write_midi(&pat, &path, 120.0, 480, "p", &[], None).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let track = &smf.tracks[0];
        let note_ons = track
            .iter()
            .filter(|e| matches!(
                e.kind,
                TrackEventKind::Midi { message: MidiMessage::NoteOn { vel, .. }, .. } if vel.as_int() > 0
            ))
            .count();
        assert_eq!(note_ons, 4);
    }

    #[test]
    fn metadata_title_names_track_when_track_name_empty() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "voicepat");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("titled.mid");
        let meta = MidiMetadata {
            title: "Quartet in C",
            composer: "",
            album: "",
            meter: Meter::standard(),
            cycle: None,
            tempo: &[],
        };
        write_midi_with_metadata(&pat, &path, 120.0, 480, "", &[], None, &meta).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let name = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                Some(String::from_utf8_lossy(b).into_owned())
            }
            _ => None,
        });
        assert_eq!(name.as_deref(), Some("Quartet in C"));
    }

    #[test]
    fn explicit_track_name_wins_over_metadata_title() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "voicepat");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("explicit.mid");
        let meta = MidiMetadata {
            title: "Quartet in C",
            composer: "",
            album: "",
            meter: Meter::standard(),
            cycle: None,
            tempo: &[],
        };
        write_midi_with_metadata(&pat, &path, 120.0, 480, "lead", &[], None, &meta).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let name = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                Some(String::from_utf8_lossy(b).into_owned())
            }
            _ => None,
        });
        assert_eq!(name.as_deref(), Some("lead"));
    }

    #[test]
    fn composer_and_album_emit_copyright_meta_at_tick_zero() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credited.mid");
        let meta = MidiMetadata {
            title: "",
            composer: "J. S. Bach",
            album: "Inventions and Sinfonias",
            meter: Meter::standard(),
            cycle: None,
            tempo: &[],
        };
        write_midi_with_metadata(&pat, &path, 120.0, 480, "p", &[], None, &meta).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let mut abs: u32 = 0;
        let mut copyright: Option<(u32, String)> = None;
        for e in &smf.tracks[0] {
            abs += u32::from(e.delta);
            if let TrackEventKind::Meta(MetaMessage::Copyright(b)) = e.kind {
                copyright = Some((abs, String::from_utf8_lossy(b).into_owned()));
            }
        }
        let (tick, text) = copyright.expect("copyright meta present");
        assert_eq!(tick, 0);
        assert!(text.contains("J. S. Bach"), "composer missing: {text}");
        assert!(
            text.contains("Inventions and Sinfonias"),
            "album missing: {text}"
        );
    }

    #[test]
    fn absent_credits_emit_no_copyright_meta() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.mid");
        write_midi_with_metadata(
            &pat,
            &path,
            120.0,
            480,
            "p",
            &[],
            None,
            &MidiMetadata::default(),
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let has_copyright = smf.tracks[0]
            .iter()
            .any(|e| matches!(e.kind, TrackEventKind::Meta(MetaMessage::Copyright(_))));
        assert!(!has_copyright);
    }

    #[test]
    fn default_write_midi_emits_four_four_time_signature() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ts.mid");
        write_midi(&pat, &path, 120.0, 480, "p", &[], None).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let ts = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => Some((n, d)),
            _ => None,
        });
        assert_eq!(ts, Some((4, 2)));
    }

    #[test]
    fn meter_metadata_emits_matching_time_signature() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("six_eight.mid");
        let meta = MidiMetadata {
            title: "",
            composer: "",
            album: "",
            meter: Meter::new(6, 8),
            cycle: None,
            tempo: &[],
        };
        write_midi_with_metadata(&pat, &path, 120.0, 480, "p", &[], None, &meta).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        // 6/8: numerator 6, denominator stored as log2(8) = 3.
        let ts = smf.tracks[0].iter().find_map(|e| match e.kind {
            TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => Some((n, d)),
            _ => None,
        });
        assert_eq!(ts, Some((6, 3)));
    }

    #[test]
    fn grouped_cycle_emits_khali_marker_at_output_boundary() {
        let pattern = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "tabla");
        let cycle = CycleForm::new(
            480,
            vec![4, 4, 4, 4],
            0,
            vec![
                StrokeClass::Anchor,
                StrokeClass::Stressed,
                StrokeClass::Khali,
                StrokeClass::Stressed,
            ],
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("teental.mid");
        let metadata = MidiMetadata {
            title: "",
            composer: "",
            album: "",
            meter: Meter::new(16, 4),
            cycle: Some(&cycle),
            tempo: &[],
        };
        write_midi_with_metadata(&pattern, &path, 120.0, 480, "tabla", &[], None, &metadata)
            .unwrap();
        let bytes = std::fs::read(path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let mut tick = 0_u32;
        let khali = smf.tracks[0].iter().find_map(|event| {
            tick += u32::from(event.delta);
            match event.kind {
                TrackEventKind::Meta(MetaMessage::Marker(text)) if text == b"cycle:khali" => {
                    Some(tick)
                }
                _ => None,
            }
        });
        assert_eq!(khali, Some(8 * 480));
    }

    /// Collect the (absolute-tick, microseconds-per-quarter) of every
    /// `Tempo` meta in a freshly written SMF, in track order.
    fn tempo_metas(path: &std::path::Path) -> Vec<(u32, u32)> {
        let bytes = std::fs::read(path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let mut abs: u32 = 0;
        let mut out = Vec::new();
        for e in &smf.tracks[0] {
            abs += u32::from(e.delta);
            if let TrackEventKind::Meta(MetaMessage::Tempo(us)) = e.kind {
                out.push((abs, us.as_int()));
            }
        }
        out
    }

    #[test]
    fn multi_tempo_timeline_emits_a_meta_per_point() {
        // Two-tempo program: 120 BPM from tick 0, 90 BPM from tick 1920.
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("two_tempo.mid");
        let tempo = [
            TempoChange {
                tick: 0,
                bpm: 120.0,
            },
            TempoChange {
                tick: 1920,
                bpm: 90.0,
            },
        ];
        let meta = MidiMetadata {
            title: "",
            composer: "",
            album: "",
            meter: Meter::standard(),
            cycle: None,
            tempo: &tempo,
        };
        write_midi_with_metadata(&pat, &path, 120.0, 480, "p", &[], None, &meta).unwrap();
        let metas = tempo_metas(&path);
        assert_eq!(metas.len(), 2, "expected two Tempo metas, got {metas:?}");
        assert_eq!(metas[0].0, 0);
        assert_eq!(metas[1].0, 1920);
        // 120 -> 90 BPM slows the tempo, so the second meta carries a
        // larger microseconds-per-quarter value.
        assert!(metas[1].1 > metas[0].1, "second tempo should be slower");
    }

    #[test]
    fn tempo_ramp_staircase_is_monotonic() {
        // A rising ramp sampled to a staircase: 60, 75, 90, 105, 120.
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 100, 0).unwrap()], "p");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ramp.mid");
        let tempo: Vec<TempoChange> = [60.0, 75.0, 90.0, 105.0, 120.0]
            .into_iter()
            .enumerate()
            .map(|(i, bpm)| TempoChange {
                tick: i as Ticks * 480,
                bpm,
            })
            .collect();
        let meta = MidiMetadata {
            title: "",
            composer: "",
            album: "",
            meter: Meter::standard(),
            cycle: None,
            tempo: &tempo,
        };
        write_midi_with_metadata(&pat, &path, 60.0, 480, "p", &[], None, &meta).unwrap();
        let metas = tempo_metas(&path);
        assert_eq!(metas.len(), 5, "expected five Tempo metas, got {metas:?}");
        // Ticks strictly increase; microseconds-per-quarter strictly
        // decrease as BPM rises (a monotonic staircase).
        for w in metas.windows(2) {
            assert!(w[1].0 > w[0].0, "ticks not increasing: {metas:?}");
            assert!(w[1].1 < w[0].1, "tempo not rising: {metas:?}");
        }
    }

    #[test]
    fn multi_voice_writes_parallel_smf_with_conductor_and_one_track_per_voice() {
        let lead = Pattern::from_events(
            [
                MidiEvent::new(0, 480, 60, 100, 0).unwrap(),
                MidiEvent::new(480, 480, 62, 100, 0).unwrap(),
            ],
            "lead",
        );
        let bass = Pattern::from_events([MidiEvent::new(0, 960, 36, 90, 1).unwrap()], "bass");
        let voices: Vec<(&str, &Pattern<MidiEvent>)> = vec![("lead", &lead), ("bass", &bass)];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("quartet.mid");
        let meta = MidiMetadata {
            title: "Duet",
            composer: "",
            album: "",
            meter: Meter::standard(),
            cycle: None,
            tempo: &[],
        };
        write_multi_voice_midi(&voices, &path, 120.0, 480, &[], &meta, None).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        // A Type 1 (parallel) header, one conductor track plus one track
        // per voice: 1 + 2 = 3.
        assert_eq!(smf.header.format, Format::Parallel);
        assert_eq!(smf.tracks.len(), voices.len() + 1);

        // The conductor track carries tempo and time-signature metas but
        // no note-on events.
        let conductor = &smf.tracks[0];
        let conductor_notes = conductor
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    TrackEventKind::Midi {
                        message: MidiMessage::NoteOn { .. },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(conductor_notes, 0, "conductor track must hold no notes");
        assert!(
            conductor
                .iter()
                .any(|e| matches!(e.kind, TrackEventKind::Meta(MetaMessage::Tempo(_)))),
            "conductor track must carry the tempo meta"
        );
        assert!(
            conductor
                .iter()
                .any(|e| matches!(e.kind, TrackEventKind::Meta(MetaMessage::TimeSignature(..)))),
            "conductor track must carry the time-signature meta"
        );

        // Each voice track names itself and carries only its own notes.
        let track_name = |trk: &midly::Track<'_>| -> Option<String> {
            trk.iter().find_map(|e| match e.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(b)) => {
                    Some(String::from_utf8_lossy(b).into_owned())
                }
                _ => None,
            })
        };
        assert_eq!(track_name(&smf.tracks[1]).as_deref(), Some("lead"));
        assert_eq!(track_name(&smf.tracks[2]).as_deref(), Some("bass"));
        let note_ons = |trk: &midly::Track<'_>| -> usize {
            trk.iter()
                .filter(|e| matches!(
                    e.kind,
                    TrackEventKind::Midi { message: MidiMessage::NoteOn { vel, .. }, .. } if vel.as_int() > 0
                ))
                .count()
        };
        assert_eq!(note_ons(&smf.tracks[1]), 2, "lead has two notes");
        assert_eq!(note_ons(&smf.tracks[2]), 1, "bass has one note");
    }

    #[test]
    fn multi_voice_min_end_tick_pads_every_track_to_the_same_length() {
        let long = Pattern::from_events([MidiEvent::new(0, 1920, 60, 100, 0).unwrap()], "long");
        let short = Pattern::from_events([MidiEvent::new(0, 240, 62, 100, 0).unwrap()], "short");
        let voices: Vec<(&str, &Pattern<MidiEvent>)> = vec![("long", &long), ("short", &short)];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("padded.mid");
        write_multi_voice_midi(
            &voices,
            &path,
            120.0,
            480,
            &[],
            &MidiMetadata::default(),
            Some(96_000),
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let total =
            |trk: &midly::Track<'_>| -> u32 { trk.iter().map(|te| u32::from(te.delta)).sum() };
        for trk in &smf.tracks {
            assert_eq!(total(trk), 96_000, "every track ends at the padded tick");
        }
    }

    #[test]
    fn multi_voice_merges_per_voice_control_streams() {
        use crate::control::{ControlEvent, ControlPattern};
        let a = Pattern::from_events([MidiEvent::new(0, 480, 60, 100, 0).unwrap()], "a");
        let b = Pattern::from_events([MidiEvent::new(0, 480, 62, 100, 1).unwrap()], "b");
        let voices: Vec<(&str, &Pattern<MidiEvent>)> = vec![("a", &a), ("b", &b)];
        let controls_b = vec![ControlPattern::new(
            "b mod",
            vec![ControlEvent {
                start_tick: 0,
                cc_number: 74,
                value: 64,
                channel: 1,
            }],
        )];
        let controls_per_voice: Vec<&[ControlPattern]> = vec![&[], &controls_b];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cc.mid");
        write_multi_voice_midi(
            &voices,
            &path,
            120.0,
            480,
            &controls_per_voice,
            &MidiMetadata::default(),
            None,
        )
        .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let controllers = |trk: &midly::Track<'_>| -> usize {
            trk.iter()
                .filter(|e| {
                    matches!(
                        e.kind,
                        TrackEventKind::Midi {
                            message: MidiMessage::Controller { .. },
                            ..
                        }
                    )
                })
                .count()
        };
        assert_eq!(controllers(&smf.tracks[1]), 0, "voice a has no controllers");
        assert_eq!(controllers(&smf.tracks[2]), 1, "voice b carries its CC");
    }

    #[test]
    fn min_end_tick_pads_eot_when_pattern_ends_early() {
        let pat = Pattern::from_events([MidiEvent::new(0, 240, 60, 80, 0).unwrap()], "short");
        let dir = tempfile::tempdir().unwrap();
        let short_path = dir.path().join("short.mid");
        let long_path = dir.path().join("long.mid");
        write_midi(&pat, &short_path, 120.0, 480, "p", &[], None).unwrap();
        write_midi(&pat, &long_path, 120.0, 480, "p", &[], Some(96_000)).unwrap();
        let short_bytes = std::fs::read(&short_path).unwrap();
        let long_bytes = std::fs::read(&long_path).unwrap();
        let smf_short = midly::Smf::parse(&short_bytes).unwrap();
        let smf_long = midly::Smf::parse(&long_bytes).unwrap();
        let total =
            |trk: &midly::Track<'_>| -> u32 { trk.iter().map(|te| u32::from(te.delta)).sum() };
        let s = total(&smf_short.tracks[0]);
        let l = total(&smf_long.tracks[0]);
        assert_eq!(l, s + (96_000 - 240) as u32);
    }
}
