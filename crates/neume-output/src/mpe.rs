//! Standard MIDI File writer for per-note microtonal expression.
//!
//! Pitch realization delegates to KEY-02's [`neume_rt::try_retune`] and
//! [`neume_rt::ChannelPool`]. This module only serializes the validated note
//! and bend streams that realization produces.

use std::path::Path;

use midly::num::{u4, u7, u15};
use midly::{
    Format, Header, MetaMessage, MidiMessage, PitchBend, Smf, Timing, Track, TrackEvent,
    TrackEventKind,
};
use neume_core::{
    DegreeEvent, MidiEvent, Pattern, PitchBendEvent, PitchBendRange, PitchGesture,
    PitchGestureApproximation, PitchGestureError, PitchGestureEvidence, PitchGestureTarget, Ticks,
};
use neume_rt::{ChannelPool, RetuneError};
use neume_synth::TuningTable;

use crate::midi::{
    AbsoluteEvent, Priority, bpm_to_tempo_us, control_events, cycle_marker_events, finish_track,
    tempo_change_events, time_signature_meta,
};
use crate::report::TargetDiagnosticDescriptor;
use crate::{ControlPattern, MidiMetadata, MidiWriteError};

/// Export-report diagnostics owned by the MPE writer.
pub const MPE_REPORT_DIAGNOSTICS: &[TargetDiagnosticDescriptor] = &[
    TargetDiagnosticDescriptor::new(
        "neume_output::mpe",
        "mpe.source_voice_identity_flattened",
        "MPE output combines source voices in one Type 0 track",
    ),
    TargetDiagnosticDescriptor::new(
        "neume_output::mpe",
        "mpe.source_channel_reassigned",
        "MPE output replaces source channels with lower-zone member channels",
    ),
    TargetDiagnosticDescriptor::new(
        "neume_output::mpe",
        "mpe.sends_effects_not_emitted",
        "MPE output does not encode Neume sends or effects",
    ),
];

/// Failures while realizing or writing an MPE Standard MIDI File.
#[derive(Debug, thiserror::Error)]
pub enum MpeWriteError {
    /// A typed continuous pitch gesture could not be represented.
    #[error(transparent)]
    PitchGesture(#[from] PitchGestureError),
    /// Degree realization exhausted the configured channels or bend range.
    #[error(transparent)]
    Retune(#[from] RetuneError),
    /// Shared MIDI metadata/control serialization failed.
    #[error(transparent)]
    Midi(#[from] MidiWriteError),
    /// The tempo cannot fit the SMF 24-bit tempo field.
    #[error("tempo {bpm} BPM is out of the MIDI tempo range")]
    TempoOutOfRange {
        /// Requested tempo.
        bpm: f64,
    },
    /// SMF metric timing supports PPQ values in `1..=32767`.
    #[error("PPQ {ppq} does not fit into a 15-bit metric SMF timing field")]
    PpqOutOfRange {
        /// Requested PPQ.
        ppq: u32,
    },
    /// An imported event tick cannot fit the SMF delta field.
    #[error("MPE event delta {delta} exceeds the SMF 28-bit field")]
    TickOutOfRange {
        /// Unencodable event delta.
        delta: Ticks,
    },
    /// A note end could not be represented on the canonical signed timeline.
    #[error("MPE note start {start} plus duration {duration} exceeds the canonical tick range")]
    EventEndOutOfRange {
        /// Note onset.
        start: Ticks,
        /// Note duration.
        duration: Ticks,
    },
    /// A lower-zone MPE pool must contain consecutive member channels 2..N+1.
    #[error(
        "MPE lower-zone members must be consecutive zero-based channels 1..={expected_max}; got {channels:?}"
    )]
    InvalidZoneChannels {
        /// Expected final zero-based member channel.
        expected_max: u8,
        /// Configured allocator channels.
        channels: Vec<u8>,
    },
    /// MPE pitch-bend sensitivity must fit the MIDI RPN data-entry bytes.
    #[error("MPE pitch-bend range {semitones} semitones cannot be encoded by RPN 0,0")]
    BendRangeOutOfRange {
        /// Configured symmetric bend range.
        semitones: f32,
    },
    /// File creation or writing failed.
    #[error("MPE write I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// No independently controllable member channel remained at a note onset.
    #[error("no MPE member channel is available at tick {tick}")]
    GestureChannelPoolExhausted {
        /// Tick at which allocation failed.
        tick: Ticks,
    },
    /// A pitch gesture did not identify a note in the supplied pattern.
    #[error(
        "pitch gesture {gesture_id} has no host note at tick {tick}, pitch {pitch}, channel {channel}"
    )]
    GestureHostMissing {
        /// Stable source gesture identity.
        gesture_id: neume_core::SemanticId,
        /// Expected note onset.
        tick: Ticks,
        /// Expected source pitch.
        pitch: u8,
        /// Expected source channel.
        channel: u8,
    },
    /// More than one note matched a gesture's source anchor.
    #[error(
        "pitch gesture {gesture_id} has multiple host notes at tick {tick}, pitch {pitch}, channel {channel}"
    )]
    GestureHostAmbiguous {
        /// Stable source gesture identity.
        gesture_id: neume_core::SemanticId,
        /// Ambiguous note onset.
        tick: Ticks,
        /// Ambiguous source pitch.
        pitch: u8,
        /// Ambiguous source channel.
        channel: u8,
    },
    /// A continuous-pitch MPE target needs at least one member channel.
    #[error("MPE pitch gesture target has no member channels")]
    EmptyGestureZone,
}

/// MPE-assigned note and bend streams plus stable realization evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct MpeGestureRealization {
    /// Notes remapped to independently controlled member channels.
    pub notes: Pattern<MidiEvent>,
    /// Per-note pitch bend stream.
    pub bends: Pattern<PitchBendEvent>,
    /// One audit record per input gesture.
    pub evidence: Vec<PitchGestureEvidence>,
}

/// Self-contained MPE capabilities for continuous pitch realization.
#[derive(Clone, Debug, PartialEq)]
pub struct MpePitchGestureOptions {
    member_channels: Vec<u8>,
    bend_range: PitchBendRange,
    approximation: PitchGestureApproximation,
}

impl MpePitchGestureOptions {
    /// Validate lower-zone member channels, bend range, and approximation.
    ///
    /// # Errors
    ///
    /// Returns [`MpeWriteError::InvalidZoneChannels`] unless channels are the
    /// consecutive zero-based lower-zone members `1..=N`.
    pub fn new(
        member_channels: impl IntoIterator<Item = u8>,
        bend_range: PitchBendRange,
        approximation: PitchGestureApproximation,
    ) -> Result<Self, MpeWriteError> {
        let member_channels = member_channels.into_iter().collect::<Vec<_>>();
        if member_channels.is_empty() {
            return Err(MpeWriteError::EmptyGestureZone);
        }
        if member_channels.len() > 15 {
            return Err(MpeWriteError::InvalidZoneChannels {
                expected_max: 15,
                channels: member_channels,
            });
        }
        let expected = (1..=member_channels.len() as u8).collect::<Vec<_>>();
        if member_channels != expected {
            return Err(MpeWriteError::InvalidZoneChannels {
                expected_max: expected.last().copied().unwrap_or(0),
                channels: member_channels,
            });
        }
        Ok(Self {
            member_channels,
            bend_range,
            approximation,
        })
    }

    /// Consecutive lower-zone member channels.
    #[must_use]
    pub fn member_channels(&self) -> &[u8] {
        &self.member_channels
    }

    /// Symmetric pitch-bend range.
    #[must_use]
    pub const fn bend_range(&self) -> PitchBendRange {
        self.bend_range
    }

    /// Explicit finite curve approximation.
    #[must_use]
    pub const fn approximation(&self) -> PitchGestureApproximation {
        self.approximation
    }
}

/// Realize gestures through self-contained MPE target capabilities.
pub fn realize_mpe_gestures_with_options(
    pattern: &Pattern<MidiEvent>,
    gestures: &[PitchGesture],
    options: &MpePitchGestureOptions,
) -> Result<MpeGestureRealization, MpeWriteError> {
    let mut pool = ChannelPool::try_new(options.member_channels.iter().copied())?;
    pool.set_bend_range(options.bend_range.semitones())?;
    realize_mpe_gestures(pattern, gestures, &pool, options.approximation)
}

/// Allocate MPE member channels and realize continuous pitch gestures.
///
/// A gesture identifies its host by source onset, pitch, and channel. Every
/// overlapping note receives a distinct MPE member channel, even when two
/// gestures request the same pitch curve.
pub fn realize_mpe_gestures(
    pattern: &Pattern<MidiEvent>,
    gestures: &[PitchGesture],
    pool: &ChannelPool,
    approximation: PitchGestureApproximation,
) -> Result<MpeGestureRealization, MpeWriteError> {
    validate_mpe_capabilities(pool)?;
    let bend_range = PitchBendRange::new(pool.bend_range())?;
    let mut active = Vec::<(Ticks, u8)>::new();
    let mut assignments = Vec::with_capacity(pattern.len());
    let mut notes = Vec::with_capacity(pattern.len());
    for note in pattern.events() {
        active.retain(|(end, _)| *end > note.start_tick());
        let channel = pool
            .channels()
            .iter()
            .copied()
            .find(|candidate| active.iter().all(|(_, used)| used != candidate))
            .ok_or(MpeWriteError::GestureChannelPoolExhausted {
                tick: note.start_tick(),
            })?;
        let end = note.start_tick().checked_add(note.duration_ticks()).ok_or(
            MpeWriteError::EventEndOutOfRange {
                start: note.start_tick(),
                duration: note.duration_ticks(),
            },
        )?;
        active.push((end, channel));
        assignments.push((note.start_tick(), note.pitch(), note.channel(), channel));
        notes.push(
            MidiEvent::new(
                note.start_tick(),
                note.duration_ticks(),
                note.pitch(),
                note.velocity(),
                channel,
            )
            .expect("MPE allocation preserves validated note fields"),
        );
    }

    let mut bends = Vec::new();
    let mut evidence = Vec::with_capacity(gestures.len());
    for gesture in gestures {
        let matches = assignments
            .iter()
            .filter(|(tick, pitch, source, _)| {
                *tick == gesture.start_tick()
                    && *pitch == gesture.source_pitch()
                    && *source == gesture.source_channel()
            })
            .map(|(_, _, _, assigned)| *assigned)
            .collect::<Vec<_>>();
        let assigned = match matches.as_slice() {
            [assigned] => *assigned,
            [] => {
                return Err(MpeWriteError::GestureHostMissing {
                    gesture_id: gesture.id(),
                    tick: gesture.start_tick(),
                    pitch: gesture.source_pitch(),
                    channel: gesture.source_channel(),
                });
            }
            _ => {
                return Err(MpeWriteError::GestureHostAmbiguous {
                    gesture_id: gesture.id(),
                    tick: gesture.start_tick(),
                    pitch: gesture.source_pitch(),
                    channel: gesture.source_channel(),
                });
            }
        };
        let target = PitchGestureTarget::mpe(pool.channels().iter().copied(), bend_range)?
            .assigned_channel(assigned)?;
        let realized = gesture.realize(&target, approximation)?;
        let (gesture_bends, gesture_evidence) = realized.into_parts();
        bends.extend(gesture_bends);
        evidence.push(gesture_evidence);
    }
    bends.sort_by_key(|bend| (bend.start_tick(), bend.channel(), bend.value()));
    Ok(MpeGestureRealization {
        notes: Pattern::from_events(notes, pattern.name.clone()),
        bends: Pattern::from_events(bends, format!("{}:mpe-gestures", pattern.name)),
        evidence,
    })
}

fn validate_mpe_capabilities(pool: &ChannelPool) -> Result<(), MpeWriteError> {
    let expected_channels: Vec<u8> = (1..=pool.channels().len() as u8).collect();
    if pool.channels() != expected_channels {
        return Err(MpeWriteError::InvalidZoneChannels {
            expected_max: expected_channels.last().copied().unwrap_or(0),
            channels: pool.channels().to_vec(),
        });
    }
    if !pool.bend_range().is_finite() || pool.bend_range() <= 0.0 || pool.bend_range() > 127.99 {
        return Err(MpeWriteError::BendRangeOutOfRange {
            semitones: pool.bend_range(),
        });
    }
    Ok(())
}

/// Write tuning-relative notes as a Type 0 MPE Standard MIDI File.
///
/// A private clone of `pool` is placed in exclusive-note mode, preserving the
/// caller's allocator state while guaranteeing that overlapping notes never
/// share a member channel. Per-channel pitch bends precede note-on messages at
/// each onset, and note-offs precede bend resets at each release.
pub fn write_mpe(
    pattern: &Pattern<DegreeEvent>,
    tuning: &TuningTable,
    pool: &ChannelPool,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
) -> Result<(), MpeWriteError> {
    write_mpe_with_metadata(
        pattern,
        tuning,
        pool,
        path,
        bpm,
        ppq,
        track_name,
        &[],
        None,
        &MidiMetadata::default(),
    )
}

/// Write an MPE file while preserving the standard MIDI control,
/// conductor-metadata, tempo, cycle, and End-of-Track abstractions.
#[allow(clippy::too_many_arguments)]
pub fn write_mpe_with_metadata(
    pattern: &Pattern<DegreeEvent>,
    tuning: &TuningTable,
    pool: &ChannelPool,
    path: impl AsRef<Path>,
    bpm: f64,
    ppq: u32,
    track_name: &str,
    controls: &[ControlPattern],
    min_end_tick: Option<Ticks>,
    meta: &MidiMetadata<'_>,
) -> Result<(), MpeWriteError> {
    if ppq == 0 || ppq > 0x7fff {
        return Err(MpeWriteError::PpqOutOfRange { ppq });
    }
    validate_mpe_capabilities(pool)?;
    // Retuning schedules releases from the canonical event end, so reject
    // an unrepresentable end before handing the pattern to the allocator.
    for event in pattern.events() {
        event
            .start_tick()
            .checked_add(event.duration_ticks())
            .ok_or(MpeWriteError::EventEndOutOfRange {
                start: event.start_tick(),
                duration: event.duration_ticks(),
            })?;
    }
    let mut mpe_pool = pool.clone();
    mpe_pool.set_exclusive_notes(true);
    let (notes, bends) = neume_rt::try_retune(pattern, tuning, &mut mpe_pool)?;

    let mut absolute = Vec::with_capacity(notes.len() * 2 + bends.len());
    for note in notes.events() {
        let end_tick = note.start_tick().checked_add(note.duration_ticks()).ok_or(
            MpeWriteError::EventEndOutOfRange {
                start: note.start_tick(),
                duration: note.duration_ticks(),
            },
        )?;
        absolute.push(AbsoluteEvent {
            tick: note.start_tick(),
            priority: Priority::NoteOn,
            kind: TrackEventKind::Midi {
                channel: u4::from(note.channel()),
                message: MidiMessage::NoteOn {
                    key: u7::from(note.pitch()),
                    vel: u7::from(note.velocity()),
                },
            },
        });
        absolute.push(AbsoluteEvent {
            tick: end_tick,
            priority: if note.duration_ticks() == 0 {
                Priority::NoteOffInstant
            } else {
                Priority::NoteOff
            },
            kind: TrackEventKind::Midi {
                channel: u4::from(note.channel()),
                message: MidiMessage::NoteOff {
                    key: u7::from(note.pitch()),
                    vel: u7::from(0),
                },
            },
        });
    }
    for bend in bends.events() {
        absolute.push(AbsoluteEvent {
            tick: bend.start_tick(),
            priority: Priority::PitchBend,
            kind: TrackEventKind::Midi {
                channel: u4::from(bend.channel()),
                message: MidiMessage::PitchBend {
                    bend: PitchBend::from_int(bend.value()),
                },
            },
        });
    }
    absolute.extend(tempo_change_events(meta.tempo)?);
    if let Some(cycle) = meta.cycle {
        absolute.extend(cycle_marker_events(cycle));
    }
    absolute.extend(control_events(controls));
    absolute.extend(mpe_setup_events(pool));
    absolute.sort_by_key(|event| (event.tick, event.priority as u8));

    let resolved_name = if track_name.is_empty() {
        if !meta.title.is_empty() {
            meta.title
        } else if pattern.name.is_empty() {
            "neume MPE"
        } else {
            pattern.name.as_str()
        }
    } else {
        track_name
    };
    let header_bpm = meta
        .tempo
        .iter()
        .find(|change| change.tick <= 0)
        .map_or(bpm, |change| change.bpm);
    let tempo = bpm_to_tempo_us(header_bpm)?;
    let copyright = meta.copyright_text();
    let mut track: Track<'_> = vec![
        TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::TrackName(resolved_name.as_bytes())),
        },
        TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(tempo)),
        },
        TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(time_signature_meta(meta.meter)),
        },
    ];
    if !copyright.is_empty() {
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Copyright(copyright.as_bytes())),
        });
    }
    let mut current = 0;
    for event in &absolute {
        let delta = event.tick.saturating_sub(current);
        if delta > 0x0fff_ffff {
            return Err(MpeWriteError::TickOutOfRange { delta });
        }
        current = event.tick;
    }
    if let Some(end) = min_end_tick {
        let delta = end.saturating_sub(current);
        if delta > 0x0fff_ffff {
            return Err(MpeWriteError::TickOutOfRange { delta });
        }
    }
    finish_track(&mut track, absolute, min_end_tick);

    let smf = Smf {
        header: Header::new(Format::SingleTrack, Timing::Metrical(u15::from(ppq as u16))),
        tracks: vec![track],
    };
    let path = path.as_ref();
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

fn mpe_setup_events(pool: &ChannelPool) -> Vec<AbsoluteEvent<'static>> {
    fn controller(channel: u8, number: u8, value: u8) -> AbsoluteEvent<'static> {
        AbsoluteEvent {
            tick: 0,
            priority: Priority::MpeSetup,
            kind: TrackEventKind::Midi {
                channel: u4::from(channel),
                message: MidiMessage::Controller {
                    controller: u7::from(number),
                    value: u7::from(value),
                },
            },
        }
    }

    let mut events = Vec::with_capacity(5 + pool.channels().len() * 6);
    // MPE Configuration Message: RPN 0,6 on the lower-zone manager,
    // with the number of member channels in Data Entry MSB.
    events.extend([
        controller(0, 101, 0),
        controller(0, 100, 6),
        controller(0, 6, pool.channels().len() as u8),
        controller(0, 101, 127),
        controller(0, 100, 127),
    ]);

    let semitones = pool.bend_range().floor() as u8;
    let cents = ((pool.bend_range() - f32::from(semitones)) * 100.0).round() as u8;
    for &channel in pool.channels() {
        // Pitch Bend Sensitivity: RPN 0,0, followed by RPN null.
        events.extend([
            controller(channel, 101, 0),
            controller(channel, 100, 0),
            controller(channel, 6, semitones),
            controller(channel, 38, cents.min(99)),
            controller(channel, 101, 127),
            controller(channel, 100, 127),
        ]);
    }
    events
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};
    use neume_core::ticks::Meter;
    use neume_core::{
        DegreeEvent, MidiEvent, PitchGesture, PitchGestureApproximation, PitchGestureCurve,
        PitchRangeOverflow,
    };

    use super::*;
    use crate::{ControlEvent, TempoChange};

    #[test]
    fn continuous_gestures_follow_distinct_mpe_member_allocations() {
        let notes = Pattern::from_events(
            [
                MidiEvent::new(0, 480, 60, 100, 0).unwrap(),
                MidiEvent::new(0, 480, 64, 100, 0).unwrap(),
            ],
            "dyad",
        );
        let gestures = [60, 64].map(|pitch| {
            PitchGesture::new(
                0,
                480,
                0,
                pitch,
                PitchGestureCurve::smooth(0.0, 1.0).unwrap(),
            )
            .unwrap()
        });
        let realized = realize_mpe_gestures(
            &notes,
            &gestures,
            &ChannelPool::new([1, 2]),
            PitchGestureApproximation::new(8, PitchRangeOverflow::Reject).unwrap(),
        )
        .unwrap();
        assert_ne!(
            realized.notes.events()[0].channel(),
            realized.notes.events()[1].channel()
        );
        assert_eq!(realized.evidence.len(), 2);
        assert_eq!(
            realized
                .bends
                .events()
                .iter()
                .map(PitchBendEvent::channel)
                .collect::<HashSet<_>>(),
            HashSet::from([1, 2])
        );
    }

    #[test]
    fn mpe_channel_allocation_is_distinct_and_bend_local() {
        let degrees = Pattern::from_events(
            [
                DegreeEvent::new(0, 480, 0, 100, 0).unwrap(),
                DegreeEvent::new(0, 480, 1, 100, 0).unwrap(),
            ],
            "quarter-tone dyad",
        );
        let path = tempfile::NamedTempFile::new().unwrap();
        write_mpe(
            &degrees,
            &TuningTable::edo(24),
            &ChannelPool::new([1, 2, 3]),
            path.path(),
            120.0,
            480,
            "",
        )
        .unwrap();
        let bytes = std::fs::read(path.path()).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let mut note_channels = HashSet::new();
        let mut bends = HashMap::new();
        for event in &smf.tracks[0] {
            if let TrackEventKind::Midi { channel, message } = event.kind {
                match message {
                    MidiMessage::PitchBend { bend } => {
                        bends.entry(channel.as_int()).or_insert(bend.as_int());
                    }
                    MidiMessage::NoteOn { vel, .. } if vel.as_int() > 0 => {
                        assert!(note_channels.insert(channel.as_int()));
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(note_channels.len(), 2);
        assert_eq!(bends.len(), 2);
        assert_ne!(
            bends[&note_channels.iter().copied().min().unwrap()],
            bends[&note_channels.iter().copied().max().unwrap()]
        );
    }

    #[test]
    fn mpe_configures_lower_zone_and_member_bend_sensitivity() {
        let degrees = Pattern::from_events([DegreeEvent::new(0, 120, 0, 100, 0).unwrap()], "zone");
        let path = tempfile::NamedTempFile::new().unwrap();
        write_mpe(
            &degrees,
            &TuningTable::edo(12),
            &ChannelPool::new(1..16),
            path.path(),
            120.0,
            480,
            "",
        )
        .unwrap();
        let bytes = std::fs::read(path.path()).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let controllers: Vec<_> = smf.tracks[0]
            .iter()
            .filter_map(|event| match event.kind {
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::Controller { controller, value },
                } => Some((channel.as_int(), controller.as_int(), value.as_int())),
                _ => None,
            })
            .collect();
        assert!(controllers.starts_with(&[(0, 101, 0), (0, 100, 6), (0, 6, 15)]));
        assert!(
            controllers
                .windows(4)
                .any(|events| { events == [(9, 101, 0), (9, 100, 0), (9, 6, 2), (9, 38, 0)] })
        );
    }

    #[test]
    fn mpe_preserves_shared_midi_metadata_controls_and_arrangement_end() {
        let degrees =
            Pattern::from_events([DegreeEvent::new(120, 60, 0, 100, 0).unwrap()], "voice");
        let controls = [ControlPattern::new(
            "filter",
            vec![ControlEvent {
                start_tick: 240,
                cc_number: 74,
                value: 96,
                channel: 1,
            }],
        )];
        let tempo = [
            TempoChange {
                tick: 0,
                bpm: 100.0,
            },
            TempoChange {
                tick: 480,
                bpm: 140.0,
            },
        ];
        let metadata = MidiMetadata {
            title: "MPE Suite",
            composer: "Composer",
            album: "Collection",
            meter: Meter::new(3, 4),
            cycle: None,
            tempo: &tempo,
        };
        let path = tempfile::NamedTempFile::new().unwrap();
        write_mpe_with_metadata(
            &degrees,
            &TuningTable::edo(12),
            &ChannelPool::new(1..16),
            path.path(),
            120.0,
            480,
            "",
            &controls,
            Some(960),
            &metadata,
        )
        .unwrap();

        let bytes = std::fs::read(path.path()).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let track = &smf.tracks[0];
        assert!(track.iter().any(|event| matches!(
            event.kind,
            TrackEventKind::Meta(MetaMessage::TrackName(b"MPE Suite"))
        )));
        assert!(track.iter().any(|event| matches!(
            event.kind,
            TrackEventKind::Meta(MetaMessage::Copyright(b"Composer, Collection"))
        )));
        assert!(track.iter().any(|event| matches!(
            event.kind,
            TrackEventKind::Meta(MetaMessage::TimeSignature(3, 2, _, _))
        )));
        assert_eq!(
            track
                .iter()
                .filter(|event| matches!(event.kind, TrackEventKind::Meta(MetaMessage::Tempo(_))))
                .count(),
            2
        );
        assert!(track.iter().any(|event| matches!(
            event.kind,
            TrackEventKind::Midi {
                message: MidiMessage::Controller {
                    controller,
                    value
                },
                ..
            } if controller.as_int() == 74 && value.as_int() == 96
        )));
        let mut absolute_tick = 0_u32;
        for event in track {
            absolute_tick += event.delta.as_int();
            if matches!(event.kind, TrackEventKind::Meta(MetaMessage::EndOfTrack)) {
                break;
            }
        }
        assert_eq!(absolute_tick, 960);
    }

    #[test]
    fn mpe_reports_channel_exhaustion_for_overlapping_notes() {
        let degrees = Pattern::from_events(
            [
                DegreeEvent::new(0, 480, 0, 100, 1).unwrap(),
                DegreeEvent::new(0, 480, 1, 100, 1).unwrap(),
            ],
            "unrepresentable dyad",
        );
        let path = tempfile::NamedTempFile::new().unwrap();
        let error = write_mpe(
            &degrees,
            &TuningTable::edo(24),
            &ChannelPool::new([1]),
            path.path(),
            120.0,
            480,
            "",
        )
        .unwrap_err();
        assert!(matches!(
            error,
            MpeWriteError::Retune(RetuneError::PoolExhausted { tick: 0, .. })
        ));
    }

    #[test]
    fn zero_duration_mpe_note_turns_off_after_it_turns_on() {
        let degrees = Pattern::from_events([DegreeEvent::new(0, 0, 0, 100, 0).unwrap()], "instant");
        let path = tempfile::NamedTempFile::new().unwrap();
        write_mpe(
            &degrees,
            &TuningTable::edo(12),
            &ChannelPool::new([1]),
            path.path(),
            120.0,
            480,
            "",
        )
        .unwrap();
        let bytes = std::fs::read(path.path()).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        let note_messages: Vec<_> = smf.tracks[0]
            .iter()
            .filter_map(|event| match event.kind {
                TrackEventKind::Midi { message, .. } => match message {
                    MidiMessage::NoteOn { .. } | MidiMessage::NoteOff { .. } => Some(message),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert!(matches!(note_messages[0], MidiMessage::NoteOn { .. }));
        assert!(matches!(note_messages[1], MidiMessage::NoteOff { .. }));
    }

    #[test]
    fn mpe_rejects_unrepresentable_note_end_before_retuning() {
        let degrees = Pattern::from_events(
            [DegreeEvent::new(Ticks::MAX, 1, 0, 100, 0).unwrap()],
            "overflow",
        );
        let path = tempfile::NamedTempFile::new().unwrap();
        let error = write_mpe(
            &degrees,
            &TuningTable::edo(12),
            &ChannelPool::new([1]),
            path.path(),
            120.0,
            480,
            "",
        )
        .unwrap_err();
        assert!(matches!(error, MpeWriteError::EventEndOutOfRange { .. }));
    }
}
