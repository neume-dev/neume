//! Fixed binary batches of prepared, absolute-frame render events.
//!
//! The sender resolves targets to dense handles in an epoch and supplies
//! ordered events. A receiver validates bytes against its own resource budget
//! before admitting a batch. The validated view borrows the packet, so taking
//! a block's events requires no memory allocation or binary reassembly.

use std::ops::Range;

/// Version of the scheduled-lane record format.
pub const RENDER_BATCH_VERSION: u16 = 1;
/// Number of bytes in the fixed header.
pub const RENDER_BATCH_HEADER_BYTES: usize = 48;
/// Number of bytes in each event record.
pub const RENDER_EVENT_BYTES: usize = 24;

const MAGIC: &[u8; 4] = b"NEUB";
const CHECKSUM_OFFSET: usize = 40;

/// Resource profile supplied by the receiver of the batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderBatchLimits {
    /// Maximum event count in one batch.
    pub events: u16,
    /// Number of valid epoch-local handles. Handle zero is the first.
    pub handles: u16,
}

/// Identity and coverage declared by a scheduled batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderBatchHeader {
    /// Sounding clock epoch.
    pub epoch: u32,
    /// Generation of the schedule within the epoch.
    pub generation: u32,
    /// Batch sequence within the generation.
    pub sequence: u32,
    /// First covered absolute frame.
    pub start_frame: u64,
    /// Exclusive end of coverage.
    pub end_frame: u64,
}

/// Prepared event for one absolute audio frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderEvent {
    /// Absolute sample frame in the epoch.
    pub frame: u64,
    /// Stable ordering within events of equal frame and priority.
    pub ordinal: u32,
    /// Epoch-local target assigned during graph preparation.
    pub handle: u16,
    /// Operation and fixed-width payload.
    pub kind: RenderEventKind,
}

/// Prepared MIDI or parameter event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RenderEventKind {
    /// Release an active note.
    NoteOff {
        /// Zero-based MIDI channel.
        channel: u8,
        /// MIDI key number.
        key: u8,
    },
    /// Write a MIDI control change.
    ControlChange {
        /// Zero-based MIDI channel.
        channel: u8,
        /// MIDI controller number.
        controller: u8,
        /// MIDI controller value.
        value: u8,
    },
    /// Set a channel's 14-bit pitch bend.
    PitchBend {
        /// Zero-based MIDI channel.
        channel: u8,
        /// Unsigned bend with center at 8192.
        value: u16,
    },
    /// Write pressure to an entire MIDI channel.
    ChannelPressure {
        /// Zero-based MIDI channel.
        channel: u8,
        /// MIDI pressure value.
        value: u8,
    },
    /// Write a resolved numeric target parameter.
    Parameter {
        /// Target-local parameter identifier.
        id: u16,
        /// Parameter value checked for finiteness at admission.
        value: f32,
    },
    /// Start a note with positive velocity.
    NoteOn {
        /// Zero-based MIDI channel.
        channel: u8,
        /// MIDI key number.
        key: u8,
        /// Nonzero MIDI velocity.
        velocity: u8,
    },
}

impl RenderEventKind {
    // The first operation leaves the output to be reused by the last one when
    // the caller places both at the same frame. Interior tags share priority.
    fn priority(self) -> u8 {
        match self {
            Self::NoteOff { .. } => 0,
            Self::NoteOn { .. } => 2,
            _ => 1,
        }
    }

    fn fields(self) -> (u8, u8, u32, u32) {
        let midi_pair = |first: u8, second: u8| u32::from(u16::from_le_bytes([first, second]));
        match self {
            Self::NoteOff { channel, key } => (1, channel, u32::from(key), 0),
            Self::ControlChange {
                channel,
                controller,
                value,
            } => (2, channel, midi_pair(controller, value), 0),
            Self::PitchBend { channel, value } => (3, channel, u32::from(value), 0),
            Self::ChannelPressure { channel, value } => (4, channel, u32::from(value), 0),
            Self::Parameter { id, value } => (5, 0, value.to_bits(), u32::from(id)),
            Self::NoteOn {
                channel,
                key,
                velocity,
            } => (6, channel, midi_pair(key, velocity), 0),
        }
    }

    fn from_fields(tag: u8, channel: u8, payload: u32, extra: u32) -> Option<Self> {
        if channel > 15 || (tag != 5 && extra != 0) {
            return None;
        }
        let [first, second, high, highest] = payload.to_le_bytes();
        let midi_pair = high == 0 && highest == 0 && first <= 127 && second <= 127;
        match tag {
            1 if payload <= 127 => Some(Self::NoteOff {
                channel,
                key: first,
            }),
            2 if midi_pair => Some(Self::ControlChange {
                channel,
                controller: first,
                value: second,
            }),
            3 if payload <= 16_383 => Some(Self::PitchBend {
                channel,
                value: payload as u16,
            }),
            4 if payload <= 127 => Some(Self::ChannelPressure {
                channel,
                value: first,
            }),
            5 if channel == 0
                && u16::try_from(extra).is_ok()
                && f32::from_bits(payload).is_finite() =>
            {
                Some(Self::Parameter {
                    id: extra as u16,
                    value: f32::from_bits(payload),
                })
            }
            6 if midi_pair && second != 0 => Some(Self::NoteOn {
                channel,
                key: first,
                velocity: second,
            }),
            _ => None,
        }
    }
}

/// Rejection before a batch can be admitted to the render queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderBatchError {
    /// Missing or invalid framing, flags, or reserved bytes.
    #[error("invalid render batch layout")]
    Layout,
    /// The header uses an unsupported ABI.
    #[error("unsupported render batch ABI version {0}")]
    Version(u16),
    /// Event count exceeds the supplied budget.
    #[error("render batch exceeds the event budget")]
    Capacity,
    /// A sender's output storage is too short.
    #[error("render packet buffer needs {needed} bytes")]
    OutputSize {
        /// Minimum output size for the encoded batch.
        needed: usize,
    },
    /// An encoded byte differed from the checksum.
    #[error("render batch checksum mismatch")]
    Checksum,
    /// Coverage must contain at least one frame.
    #[error("invalid render batch coverage")]
    Coverage,
    /// Event has an invalid operation, target, or frame.
    #[error("invalid render event at index {0}")]
    Event(usize),
    /// Event tuples must be sorted by frame, priority, then ordinal.
    #[error("render event out of order or duplicated at index {0}")]
    Order(usize),
}

/// Validated scheduled-lane packet borrowing the original wire storage.
#[derive(Clone, Copy, Debug)]
pub struct RenderBatch<'a> {
    header: RenderBatchHeader,
    records: &'a [u8],
}

impl<'a> RenderBatch<'a> {
    /// Decode and validate one complete packet using the local resource profile.
    pub fn decode(bytes: &'a [u8], limits: RenderBatchLimits) -> Result<Self, RenderBatchError> {
        let Some(fixed) = bytes.get(..RENDER_BATCH_HEADER_BYTES) else {
            return Err(RenderBatchError::Layout);
        };
        if &fixed[..4] != MAGIC
            || read::<2>(fixed, 6) != [0; 2]
            || read::<2>(fixed, 22) != [0; 2]
            || read::<4>(fixed, 44) != [0; 4]
        {
            return Err(RenderBatchError::Layout);
        }
        let version = u16::from_le_bytes(read(fixed, 4));
        if version != RENDER_BATCH_VERSION {
            return Err(RenderBatchError::Version(version));
        }
        let count = u16::from_le_bytes(read(fixed, 20));
        if count > limits.events {
            return Err(RenderBatchError::Capacity);
        }
        let records = &bytes[RENDER_BATCH_HEADER_BYTES..];
        if records.len() != usize::from(count) * RENDER_EVENT_BYTES {
            return Err(RenderBatchError::Layout);
        }
        if checksum(bytes) != u32::from_le_bytes(read(fixed, CHECKSUM_OFFSET)) {
            return Err(RenderBatchError::Checksum);
        }
        let header = RenderBatchHeader {
            epoch: u32::from_le_bytes(read(fixed, 8)),
            generation: u32::from_le_bytes(read(fixed, 12)),
            sequence: u32::from_le_bytes(read(fixed, 16)),
            start_frame: u64::from_le_bytes(read(fixed, 24)),
            end_frame: u64::from_le_bytes(read(fixed, 32)),
        };
        validate_events(
            header,
            records.chunks_exact(RENDER_EVENT_BYTES).map(decode_event),
            limits,
        )?;
        Ok(Self { header, records })
    }

    /// Encode one validated batch into caller-owned storage.
    ///
    /// Returns the byte count. An error leaves the output unchanged.
    pub fn encode(
        header: RenderBatchHeader,
        events: &[RenderEvent],
        limits: RenderBatchLimits,
        output: &mut [u8],
    ) -> Result<usize, RenderBatchError> {
        if events.len() > usize::from(limits.events) {
            return Err(RenderBatchError::Capacity);
        }
        let needed = RENDER_BATCH_HEADER_BYTES + events.len() * RENDER_EVENT_BYTES;
        let Some(bytes) = output.get_mut(..needed) else {
            return Err(RenderBatchError::OutputSize { needed });
        };
        validate_events(header, events.iter().copied().map(Some), limits)?;
        bytes[..RENDER_BATCH_HEADER_BYTES].fill(0);
        bytes[..4].copy_from_slice(MAGIC);
        write(bytes, 4, RENDER_BATCH_VERSION.to_le_bytes());
        write(bytes, 8, header.epoch.to_le_bytes());
        write(bytes, 12, header.generation.to_le_bytes());
        write(bytes, 16, header.sequence.to_le_bytes());
        write(bytes, 20, (events.len() as u16).to_le_bytes());
        write(bytes, 24, header.start_frame.to_le_bytes());
        write(bytes, 32, header.end_frame.to_le_bytes());
        for (record, event) in bytes[RENDER_BATCH_HEADER_BYTES..]
            .chunks_exact_mut(RENDER_EVENT_BYTES)
            .zip(events)
        {
            let (tag, channel, payload, extra) = event.kind.fields();
            write(record, 0, event.frame.to_le_bytes());
            write(record, 8, event.ordinal.to_le_bytes());
            write(record, 12, event.handle.to_le_bytes());
            record[14] = tag;
            record[15] = channel;
            write(record, 16, payload.to_le_bytes());
            write(record, 20, extra.to_le_bytes());
        }
        let digest = checksum(bytes);
        write(bytes, CHECKSUM_OFFSET, digest.to_le_bytes());
        Ok(needed)
    }

    /// Borrow the packet identity and frame coverage.
    #[must_use]
    pub const fn header(self) -> RenderBatchHeader {
        self.header
    }

    /// Iterate over all validated events in time and priority order.
    pub fn events(self) -> impl ExactSizeIterator<Item = RenderEvent> + 'a {
        self.events_in(0..(self.records.len() / RENDER_EVENT_BYTES))
    }

    /// Iterate over a half-open frame range without allocating or scanning older events.
    pub fn events_in_frames(
        self,
        frames: Range<u64>,
    ) -> impl ExactSizeIterator<Item = RenderEvent> + 'a {
        let start = self.lower_bound_frame(frames.start);
        let end = self.lower_bound_frame(frames.end).max(start);
        self.events_in(start..end)
    }

    fn events_in(self, range: Range<usize>) -> impl ExactSizeIterator<Item = RenderEvent> + 'a {
        self.records[range.start * RENDER_EVENT_BYTES..range.end * RENDER_EVENT_BYTES]
            .chunks_exact(RENDER_EVENT_BYTES)
            .map(|record| decode_event(record).expect("validated event record"))
    }

    fn lower_bound_frame(self, frame: u64) -> usize {
        let mut lo = 0;
        let mut hi = self.records.len() / RENDER_EVENT_BYTES;
        while lo < hi {
            let mid = lo.midpoint(hi);
            let candidate = u64::from_le_bytes(read(self.records, mid * RENDER_EVENT_BYTES));
            if candidate < frame {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

fn validate_events(
    header: RenderBatchHeader,
    events: impl Iterator<Item = Option<RenderEvent>>,
    limits: RenderBatchLimits,
) -> Result<(), RenderBatchError> {
    let frames = header.start_frame..header.end_frame;
    if frames.is_empty() {
        return Err(RenderBatchError::Coverage);
    }
    let mut previous = None;
    for (index, event) in events.enumerate() {
        let event = event.ok_or(RenderBatchError::Event(index))?;
        let (tag, channel, payload, extra) = event.kind.fields();
        if !frames.contains(&event.frame)
            || event.handle >= limits.handles
            || RenderEventKind::from_fields(tag, channel, payload, extra).is_none()
        {
            return Err(RenderBatchError::Event(index));
        }
        let order = (event.frame, event.kind.priority(), event.ordinal);
        if previous.is_some_and(|last| last >= order) {
            return Err(RenderBatchError::Order(index));
        }
        previous = Some(order);
    }
    Ok(())
}

fn decode_event(record: &[u8]) -> Option<RenderEvent> {
    Some(RenderEvent {
        frame: u64::from_le_bytes(read(record, 0)),
        ordinal: u32::from_le_bytes(read(record, 8)),
        handle: u16::from_le_bytes(read(record, 12)),
        kind: RenderEventKind::from_fields(
            record[14],
            record[15],
            u32::from_le_bytes(read(record, 16)),
            u32::from_le_bytes(read(record, 20)),
        )?,
    })
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut digest = crc32fast::Hasher::new();
    digest.update(&bytes[..CHECKSUM_OFFSET]);
    digest.update(&bytes[CHECKSUM_OFFSET + 4..]);
    digest.finalize()
}

fn read<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    bytes[offset..offset + N]
        .try_into()
        .expect("fixed-width render field")
}

fn write<const N: usize>(bytes: &mut [u8], offset: usize, field: [u8; N]) {
    bytes[offset..offset + N].copy_from_slice(&field);
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: RenderBatchHeader = RenderBatchHeader {
        epoch: 0x0000_babe,
        generation: 4,
        sequence: 2,
        start_frame: 128,
        end_frame: 384,
    };
    const LIMITS: RenderBatchLimits = RenderBatchLimits {
        events: 4,
        handles: 2,
    };

    fn events() -> [RenderEvent; 4] {
        use RenderEventKind::{ControlChange, NoteOff, NoteOn, Parameter};
        [
            RenderEvent {
                frame: 128,
                ordinal: 3,
                handle: 0,
                kind: NoteOff {
                    channel: 1,
                    key: 60,
                },
            },
            RenderEvent {
                frame: 128,
                ordinal: 1,
                handle: 1,
                kind: ControlChange {
                    channel: 1,
                    controller: 64,
                    value: 127,
                },
            },
            RenderEvent {
                frame: 128,
                ordinal: 2,
                handle: 0,
                kind: NoteOn {
                    channel: 1,
                    key: 62,
                    velocity: 63,
                },
            },
            RenderEvent {
                frame: 256,
                ordinal: 4,
                handle: 1,
                kind: Parameter {
                    id: 511,
                    value: -0.25,
                },
            },
        ]
    }

    #[test]
    fn wire_layout_round_trips_and_adjacent_blocks_partition_the_batch() {
        let events = events();
        let mut storage = [0_u8; 160];
        let size = RenderBatch::encode(HEADER, &events, LIMITS, &mut storage).unwrap();
        assert_eq!(size, 48 + 24 * 4);
        assert_eq!(&storage[..12], b"NEUB\x01\0\0\0\xbe\xba\0\0");
        assert_eq!(
            &storage[48..72],
            &[
                128, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 1, 1, 60, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        let batch = RenderBatch::decode(&storage[..size], LIMITS).unwrap();
        assert_eq!(batch.header(), HEADER);
        assert!(batch.events().eq(events));
        assert!(
            batch
                .events_in_frames(128..256)
                .eq(events[..3].iter().copied())
        );
        assert!(
            batch
                .events_in_frames(256..384)
                .eq(events[3..].iter().copied())
        );
        assert_eq!(batch.events_in_frames(128..128).len(), 0);
    }

    #[test]
    fn invalid_packets_are_rejected_before_a_worklet_can_admit_them() {
        let mut storage = [0_u8; 160];
        let size = RenderBatch::encode(HEADER, &events(), LIMITS, &mut storage).unwrap();
        assert!(matches!(
            RenderBatch::decode(&storage[..size - 1], LIMITS),
            Err(RenderBatchError::Layout)
        ));
        assert!(matches!(
            RenderBatch::decode(
                &storage[..size],
                RenderBatchLimits {
                    events: 3,
                    handles: 2
                }
            ),
            Err(RenderBatchError::Capacity)
        ));
        storage[8] ^= 1;
        assert!(matches!(
            RenderBatch::decode(&storage[..size], LIMITS),
            Err(RenderBatchError::Checksum)
        ));
        storage[8] ^= 1;
        storage[48 + 14] = 17;
        let digest = checksum(&storage[..size]);
        write(&mut storage, CHECKSUM_OFFSET, digest.to_le_bytes());
        assert!(matches!(
            RenderBatch::decode(&storage[..size], LIMITS),
            Err(RenderBatchError::Event(0))
        ));
    }

    #[test]
    fn rejecting_an_unsorted_or_out_of_range_batch_does_not_change_output() {
        let mut storage = [9_u8; 160];
        let mut events = events();
        events.swap(0, 1);
        assert_eq!(
            RenderBatch::encode(HEADER, &events, LIMITS, &mut storage),
            Err(RenderBatchError::Order(1))
        );
        assert_eq!(storage, [9_u8; 160]);
        events.swap(0, 1);
        events[3].frame = HEADER.end_frame;
        assert_eq!(
            RenderBatch::encode(HEADER, &events, LIMITS, &mut storage),
            Err(RenderBatchError::Event(3))
        );
        assert_eq!(storage, [9_u8; 160]);
        events[3].frame = HEADER.end_frame - 1;
        events[3].kind = RenderEventKind::Parameter {
            id: 1,
            value: f32::INFINITY,
        };
        assert_eq!(
            RenderBatch::encode(HEADER, &events, LIMITS, &mut storage),
            Err(RenderBatchError::Event(3))
        );
        assert_eq!(storage, [9_u8; 160]);
    }
}
