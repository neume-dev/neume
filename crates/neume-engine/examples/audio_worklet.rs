//! Fixed-memory, single-voice Web Audio feasibility probe.

// The exception covers the Wasm export attributes and the native test allocator.
// The host writes through instance-owned storage and supplies no Rust pointers.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;

use neume_engine::frame_timeline::RenderTimeline;
use neume_engine::render_batch::{
    RENDER_BATCH_HEADER_BYTES, RENDER_EVENT_BYTES, RenderBatch, RenderBatchHeader,
    RenderBatchLimits, RenderEvent, RenderEventKind,
};
use neume_engine::synth::TrackSynth;

const MAX_FRAMES: usize = 256;
const MAX_EVENTS: usize = 32;
const PACKET_BYTES: usize = RENDER_BATCH_HEADER_BYTES + MAX_EVENTS * RENDER_EVENT_BYTES;
const LIMITS: RenderBatchLimits = RenderBatchLimits {
    events: MAX_EVENTS as u16,
    handles: 1,
};
const FIXTURES: [(&str, u8, u8); 6] = [
    ("default", 0, 60),
    ("fm_epiano", 0, 60),
    ("square_lead", 0, 60),
    ("piano_hit", 0, 60),
    ("snare909_bus", 0, 38),
    ("default", 9, 36),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
enum Status {
    Ok = 0,
    Unavailable = 1,
    InvalidPacket = 2,
    QueueFull = 3,
    UnsupportedEvent = 4,
    TimelineRejected = 5,
    WrongWindow = 6,
    RenderFault = 7,
}

struct Renderer {
    instrument: TrackSynth,
    timeline: RenderTimeline,
    pending: VecDeque<RenderEvent>,
    inbox: [u8; PACKET_BYTES],
    output: [f32; MAX_FRAMES * 2],
}

impl Renderer {
    fn prepare(preset: &str, channel: u8, sample_rate: f32) -> Result<Self, String> {
        let mut instrument = TrackSynth::new(preset, channel)?;
        instrument.activate(sample_rate)?;
        let mut output = [0.0; MAX_FRAMES * 2];
        // Size the synth's lazy scratch buffers before the first timed block.
        instrument.render(&mut output, |_, _| {});
        Ok(Self {
            instrument,
            timeline: RenderTimeline::new(1, 1, 0),
            pending: VecDeque::with_capacity(MAX_EVENTS),
            inbox: [0; PACKET_BYTES],
            output,
        })
    }

    fn admit(&mut self, length: usize) -> Status {
        let Some(bytes) = self.inbox.get(..length) else {
            return Status::InvalidPacket;
        };
        let Ok(batch) = RenderBatch::decode(bytes, LIMITS) else {
            return Status::InvalidPacket;
        };
        if batch.events().len() > MAX_EVENTS - self.pending.len() {
            return Status::QueueFull;
        }
        if batch.events().any(|event| {
            !matches!(
                event.kind,
                RenderEventKind::NoteOn { channel, .. } | RenderEventKind::NoteOff { channel, .. }
                    if channel == self.instrument.channel()
            )
        }) {
            return Status::UnsupportedEvent;
        }
        if self.timeline.admit(batch).is_err() {
            return Status::TimelineRejected;
        }
        self.pending.extend(batch.events());
        Status::Ok
    }

    fn render(&mut self, frame: u64, frames: u32) -> Status {
        if frames == 0 || frames as usize > MAX_FRAMES || frame != self.timeline.next_frame() {
            return Status::WrongWindow;
        }
        let Ok([Some(span), None]) = self.timeline.advance(frames) else {
            return Status::RenderFault;
        };
        let rendered = self.instrument.render(
            &mut self.output[..frames as usize * 2],
            |synth, _channel| {
                while self
                    .pending
                    .front()
                    .is_some_and(|event| event.frame < span.end_frame)
                {
                    let event = self.pending.pop_front().expect("front was present");
                    let offset = (event.frame - span.start_frame) as u32;
                    match event.kind {
                        RenderEventKind::NoteOn {
                            channel,
                            key,
                            velocity,
                        } => synth.note_on(channel, key, velocity, offset),
                        RenderEventKind::NoteOff { channel, key } => {
                            synth.note_off(channel, key, offset);
                        }
                        _ => unreachable!("admission accepts only note events"),
                    }
                }
            },
        );
        if rendered {
            Status::Ok
        } else {
            Status::RenderFault
        }
    }
}

fn write_fixture(index: usize, sequence: u32, output: &mut [u8]) -> usize {
    let Some(&(_, channel, key)) = FIXTURES.get(index) else {
        return 0;
    };
    if sequence >= 2 {
        return 0;
    }
    let start = u64::from(sequence) * 256;
    let events = [
        RenderEvent {
            frame: start + 64,
            ordinal: 0,
            handle: 0,
            kind: RenderEventKind::NoteOn {
                channel,
                key,
                velocity: 100,
            },
        },
        RenderEvent {
            frame: start + 192,
            ordinal: 1,
            handle: 0,
            kind: RenderEventKind::NoteOff { channel, key },
        },
    ];
    let header = RenderBatchHeader {
        epoch: 1,
        generation: 1,
        sequence,
        start_frame: start,
        end_frame: start + 256,
    };
    RenderBatch::encode(header, &events, LIMITS, output).expect("fixture output fits")
}

thread_local! {
    static VOICE: RefCell<Option<Renderer>> = const { RefCell::new(None) };
}

fn with_voice<T>(fallback: T, access: impl FnOnce(&mut Renderer) -> T) -> T {
    VOICE.with(|voice| voice.borrow_mut().as_mut().map_or(fallback, access))
}

/// Prepare a fresh instance on the worklet control path.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_init(sample_rate: f32, fixture: usize) -> u32 {
    let Some(&(preset, channel, _)) = FIXTURES.get(fixture) else {
        return Status::Unavailable as u32;
    };
    if !sample_rate.is_finite() || !(8_000.0..=96_000.0).contains(&sample_rate) {
        return Status::Unavailable as u32;
    }
    VOICE.with(|voice| {
        let mut voice = voice.borrow_mut();
        if voice.is_some() {
            return Status::Unavailable as u32;
        }
        let Ok(renderer) = Renderer::prepare(preset, channel, sample_rate) else {
            return Status::Unavailable as u32;
        };
        *voice = Some(renderer);
        Status::Ok as u32
    })
}

/// Byte capacity for one incoming scheduled packet.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_input_capacity() -> usize {
    PACKET_BYTES
}

/// Address of the instance's incoming packet buffer after initialization.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_input() -> usize {
    with_voice(0, |voice| voice.inbox.as_mut_ptr() as usize)
}

/// Frame capacity for one stereo output block.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_max_frames() -> usize {
    MAX_FRAMES
}

/// Address of the instance's interleaved stereo output after initialization.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_output() -> usize {
    with_voice(0, |voice| voice.output.as_ptr() as usize)
}

/// Encode one of two fixture batches into the staging buffer on the main instance.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_fixture(index: usize, sequence: u32) -> usize {
    with_voice(0, |voice| write_fixture(index, sequence, &mut voice.inbox))
}

/// Validate and enqueue an incoming packet outside the render callback.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_admit(length: usize) -> u32 {
    with_voice(Status::Unavailable, |voice| voice.admit(length)) as u32
}

/// Render one contiguous window, supplied as two 32-bit frame words.
#[unsafe(no_mangle)]
pub extern "C" fn neume_worklet_render(frame_low: u32, frame_high: u32, frames: u32) -> u32 {
    let frame = (u64::from(frame_high) << 32) | u64::from(frame_low);
    with_voice(Status::Unavailable, |voice| voice.render(frame, frames)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static ALLOCATIONS: Cell<Option<usize>> = const { Cell::new(None) };
    }

    struct CountingAllocator;

    // SAFETY: Allocations and frees retain the System allocator's pointers and
    // layouts. The thread-local counter is observational.
    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = ALLOCATIONS.try_with(|allocations| {
                if let Some(count) = allocations.get() {
                    allocations.set(Some(count + 1));
                }
            });
            // SAFETY: The layout is passed unchanged to the system allocator.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            // SAFETY: The pointer and layout came from the system allocator.
            unsafe { System.dealloc(pointer, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    #[test]
    fn repeated_or_skipped_windows_leave_the_audio_clock_and_queue_untouched() {
        let mut renderer = Renderer::prepare("default", 0, 48_000.0).unwrap();
        let length = write_fixture(0, 0, &mut renderer.inbox);
        assert_eq!(renderer.admit(length), Status::Ok);
        assert_eq!(renderer.render(128, 128), Status::WrongWindow);
        assert_eq!(renderer.render(0, 128), Status::Ok);
        let rendered = renderer.output.map(f32::to_bits);
        assert_eq!(renderer.render(0, 128), Status::WrongWindow);
        assert_eq!(renderer.output.map(f32::to_bits), rendered);
        assert_eq!(renderer.pending.len(), 1);
        assert_eq!(renderer.render(128, 128), Status::Ok);
        assert!(renderer.pending.is_empty());
        assert_eq!(renderer.render(256, 128), Status::RenderFault);
    }

    #[test]
    fn corrupt_oversized_and_out_of_order_packets_do_not_consume_coverage() {
        let mut renderer = Renderer::prepare("default", 0, 48_000.0).unwrap();
        let later = write_fixture(0, 1, &mut renderer.inbox);
        assert_eq!(renderer.admit(later), Status::TimelineRejected);
        assert_eq!(renderer.admit(PACKET_BYTES + 1), Status::InvalidPacket);
        let length = write_fixture(0, 0, &mut renderer.inbox);
        renderer.inbox[length - 1] ^= 1;
        assert_eq!(renderer.admit(length), Status::InvalidPacket);
        let length = write_fixture(0, 0, &mut renderer.inbox);
        assert_eq!(renderer.admit(length), Status::Ok);
        assert_eq!(renderer.admit(length), Status::TimelineRejected);
        assert_eq!(renderer.pending.len(), 2);
        assert_eq!(renderer.render(0, 256), Status::Ok);
        assert!(renderer.pending.is_empty());
    }

    #[test]
    fn full_queue_leaves_later_coverage_uncommitted_until_space_opens() {
        let mut renderer = Renderer::prepare("default", 0, 48_000.0).unwrap();
        let events = std::array::from_fn::<_, MAX_EVENTS, _>(|ordinal| RenderEvent {
            frame: 128,
            ordinal: ordinal as u32,
            handle: 0,
            kind: RenderEventKind::NoteOn {
                channel: 0,
                key: 48 + ordinal as u8,
                velocity: 100,
            },
        });
        let header = RenderBatchHeader {
            epoch: 1,
            generation: 1,
            sequence: 0,
            start_frame: 0,
            end_frame: 256,
        };
        let length = RenderBatch::encode(header, &events, LIMITS, &mut renderer.inbox).unwrap();
        let capacity = renderer.pending.capacity();
        assert_eq!(renderer.admit(length), Status::Ok);
        let later = write_fixture(0, 1, &mut renderer.inbox);
        assert_eq!(renderer.admit(later), Status::QueueFull);
        assert_eq!(renderer.render(0, 128), Status::Ok);
        assert_eq!(renderer.admit(later), Status::QueueFull);
        assert_eq!(renderer.render(128, 128), Status::Ok);
        assert_eq!(renderer.admit(later), Status::Ok);
        assert_eq!(renderer.pending.capacity(), capacity);
        assert_eq!(renderer.render(256, 256), Status::Ok);
        assert!(renderer.pending.is_empty());
    }

    #[test]
    fn first_sounding_blocks_for_all_engines_allocate_nothing() {
        for (index, (preset, channel, _)) in FIXTURES.into_iter().enumerate() {
            let mut renderer = Renderer::prepare(preset, channel, 48_000.0).unwrap();
            for sequence in 0..2 {
                let length = write_fixture(index, sequence, &mut renderer.inbox);
                assert_eq!(renderer.admit(length), Status::Ok);
            }
            ALLOCATIONS.set(Some(0));
            for frame in [0, 128, 256, 384] {
                assert_eq!(renderer.render(frame, 128), Status::Ok);
            }
            assert_eq!(ALLOCATIONS.take(), Some(0), "{preset} on {channel}");
        }
    }
}
