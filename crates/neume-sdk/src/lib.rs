//! Native C boundary for prepared Neume note lanes.
//!
//! Musical state remains with the score and scheduler. An embedding host owns
//! the output clock, provides its output buffers and serializes access to each
//! instance. Admission, preparation and disposal happen on the control side.

#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::ffi::{CStr, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::slice;

use neume_engine::frame_timeline::{RenderSpan, RenderTimeline};
use neume_engine::render_batch::{
    RENDER_BATCH_HEADER_BYTES, RENDER_EVENT_BYTES, RenderBatch, RenderBatchLimits, RenderEvent,
    RenderEventKind,
};
use neume_engine::synth::{SynthProgramAssignment, prepare_default_synth};
use neume_synth::patch::PatchField;
use neume_synth::{DRUM_CHANNEL, DefaultSynth, TuningTable};

const MAX_TRACKS: u16 = 16;
const MAX_BLOCK_FRAMES: u32 = 2048;
const MAX_PACKET_EVENTS: u16 = 16;
const MAX_QUEUED_EVENTS: usize = 256;
const _: () = assert!(MAX_QUEUED_EVENTS <= neume_synth::synth::EVENT_QUEUE_LEN);
const MAX_PACKET_BYTES: usize =
    RENDER_BATCH_HEADER_BYTES + MAX_PACKET_EVENTS as usize * RENDER_EVENT_BYTES;

const OK: i32 = 0;
const INVALID_ARGUMENT: i32 = 1;
const INVALID_PACKET: i32 = 2;
const QUEUE_FULL: i32 = 3;
const UNSUPPORTED_EVENT: i32 = 4;
const TIMELINE_REJECTED: i32 = 5;
const WRONG_WINDOW: i32 = 6;
const RENDER_FAULT: i32 = 7;

/// Borrowed create-time configuration, in packet handle order.
#[repr(C)]
pub struct TrackConfig {
    /// Null-terminated UTF-8 name of a built-in preset.
    pub preset: *const c_char,
    /// Zero-based MIDI channel, unique within this renderer.
    pub channel: u8,
}

struct Track {
    preset: String,
    channel: u8,
}

struct Lane {
    generation: u32,
    synth: DefaultSynth,
    pending: VecDeque<RenderEvent>,
}

impl Lane {
    fn prepare(
        generation: u32,
        sample_rate: u32,
        tracks: &[Track],
        tuning: Option<&str>,
        scratch: &mut [f32],
    ) -> Result<Box<Self>, i32> {
        let mut synth = prepare_default_synth(
            sample_rate as f32,
            tuning,
            tracks.iter().map(|track| SynthProgramAssignment {
                track: &track.preset,
                preset: &track.preset,
                channel: track.channel,
            }),
        )
        .map_err(|_| INVALID_ARGUMENT)?;
        synth.set_bypass_master_chain(true);
        // Warm the portable synth's scratch storage at the largest allowed block.
        synth.render_block(scratch, (scratch.len() / 2) as u32);
        Ok(Box::new(Self {
            generation,
            synth,
            pending: VecDeque::with_capacity(MAX_QUEUED_EVENTS),
        }))
    }

    fn render(&mut self, span: RenderSpan, output: &mut [f32], tracks: &[Track]) {
        let mut cursor = 0;
        while self
            .pending
            .front()
            .is_some_and(|event| event.frame < span.end_frame)
        {
            let Some(event) = self.pending.pop_front() else {
                break;
            };
            let frame = (event.frame - span.start_frame) as usize;
            let offset = (frame - cursor) as u32;
            match event.kind {
                RenderEventKind::NoteOn {
                    channel,
                    key,
                    velocity,
                } => self.synth.note_on(channel, key, velocity, offset),
                RenderEventKind::NoteOff { channel, key } => {
                    self.synth.note_off(channel, key, offset);
                }
                RenderEventKind::Parameter { id, value } => {
                    self.synth
                        .render_block(&mut output[cursor * 2..frame * 2], offset);
                    cursor = frame;
                    let channel = tracks[usize::from(event.handle)].channel;
                    let field = PatchField::from_id(id).expect("admission validated the ID");
                    self.synth.set_patch_field(channel, field, value);
                }
                _ => unreachable!("admission accepts only notes and patch fields"),
            }
        }
        let remaining = (output.len() / 2 - cursor) as u32;
        self.synth
            .render_block(&mut output[cursor * 2..], remaining);
    }
}

/// Opaque native renderer. The C header exposes only pointers to this type.
pub struct Renderer {
    sample_rate: u32,
    max_block_frames: u32,
    tracks: Vec<Track>,
    tuning: Option<String>,
    timeline: RenderTimeline,
    active: Box<Lane>,
    // At the generation cut, the old lane moves here. The callback never
    // frees it. The next stage, reset or destroy reclaims it on the host side.
    other: Option<Box<Lane>>,
    scratch: Vec<f32>,
}

impl Renderer {
    fn prepare(
        sample_rate: u32,
        max_block_frames: u32,
        tracks: Vec<Track>,
        tuning: Option<String>,
        epoch: u32,
        generation: u32,
        start_frame: u64,
    ) -> Result<Self, i32> {
        let mut scratch = vec![0.0; max_block_frames as usize * 2];
        let active = Lane::prepare(
            generation,
            sample_rate,
            &tracks,
            tuning.as_deref(),
            &mut scratch,
        )?;
        Ok(Self {
            sample_rate,
            max_block_frames,
            tracks,
            tuning,
            timeline: RenderTimeline::new(epoch, generation, start_frame),
            active,
            other: None,
            scratch,
        })
    }

    fn admit(&mut self, bytes: &[u8]) -> i32 {
        let limits = RenderBatchLimits {
            events: MAX_PACKET_EVENTS,
            handles: self.tracks.len() as u16,
        };
        let Ok(batch) = RenderBatch::decode(bytes, limits) else {
            return INVALID_PACKET;
        };
        let generation = batch.header().generation;
        let lane = if self.active.generation == generation {
            &mut self.active
        } else {
            let Some(lane) = self
                .other
                .as_mut()
                .filter(|lane| lane.generation == generation)
            else {
                return TIMELINE_REJECTED;
            };
            lane
        };
        let event_count = batch.events().len();
        if event_count > MAX_QUEUED_EVENTS - lane.pending.len() {
            return QUEUE_FULL;
        }
        for event in batch.events() {
            let channel = self.tracks[usize::from(event.handle)].channel;
            let supported = match event.kind {
                RenderEventKind::NoteOn {
                    channel: assigned, ..
                }
                | RenderEventKind::NoteOff {
                    channel: assigned, ..
                } => channel == assigned,
                RenderEventKind::Parameter { id, value } => {
                    channel != DRUM_CHANNEL
                        && PatchField::from_id(id).is_some_and(|field| {
                            let (min, max) = field.range();
                            (min..=max).contains(&value)
                        })
                }
                _ => false,
            };
            if !supported {
                return UNSUPPORTED_EVENT;
            }
        }
        if self.timeline.admit(batch).is_err() {
            return TIMELINE_REJECTED;
        }
        lane.pending.extend(batch.events());
        OK
    }

    fn stage(&mut self, generation: u32, activation_frame: u64, ready_through: u64) -> i32 {
        let Ok(lane) = Lane::prepare(
            generation,
            self.sample_rate,
            &self.tracks,
            self.tuning.as_deref(),
            &mut self.scratch,
        ) else {
            return RENDER_FAULT;
        };
        if self
            .timeline
            .stage_generation(generation, activation_frame, ready_through)
            .is_err()
        {
            return TIMELINE_REJECTED;
        }
        self.other = Some(lane);
        OK
    }

    fn reset(&mut self, epoch: u32, generation: u32, start_frame: u64) -> i32 {
        let Ok(lane) = Lane::prepare(
            generation,
            self.sample_rate,
            &self.tracks,
            self.tuning.as_deref(),
            &mut self.scratch,
        ) else {
            return RENDER_FAULT;
        };
        if self
            .timeline
            .reset_epoch(epoch, generation, start_frame)
            .is_err()
        {
            return TIMELINE_REJECTED;
        }
        self.active = lane;
        self.other = None;
        OK
    }

    fn render(&mut self, start_frame: u64, left: &mut [f32], right: &mut [f32]) -> i32 {
        left.fill(0.0);
        right.fill(0.0);
        if start_frame != self.timeline.next_frame() {
            return WRONG_WINDOW;
        }
        let Ok(spans) = self.timeline.advance(left.len() as u32) else {
            return RENDER_FAULT;
        };
        for span in spans.into_iter().flatten() {
            if span.generation != self.active.generation {
                let Some(next) = self.other.as_mut() else {
                    return RENDER_FAULT;
                };
                std::mem::swap(&mut self.active, next);
            }
            let start = (span.start_frame - start_frame) as usize;
            let end = (span.end_frame - start_frame) as usize;
            let stereo = &mut self.scratch[..(end - start) * 2];
            self.active.render(span, stereo, &self.tracks);
            for ((left, right), frame) in left[start..end]
                .iter_mut()
                .zip(&mut right[start..end])
                .zip(stereo.chunks_exact(2))
            {
                *left = frame[0];
                *right = frame[1];
            }
        }
        OK
    }
}

/// Prepare a renderer using the layouts in `neume_sdk.h`.
///
/// # Safety
/// `out` points to a writable handle slot. `tracks` points to `track_count`
/// initialized configurations, each with a valid C string for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_create(
    sample_rate: u32,
    max_block_frames: u32,
    tracks: *const TrackConfig,
    track_count: u16,
    epoch: u32,
    generation: u32,
    start_frame: u64,
    out: *mut *mut Renderer,
) -> i32 {
    // SAFETY: The caller supplies the slots described by both create APIs.
    unsafe {
        neume_renderer_create_tuned(
            sample_rate,
            max_block_frames,
            tracks,
            track_count,
            ptr::null(),
            epoch,
            generation,
            start_frame,
            out,
        )
    }
}

/// Prepare a renderer for owner keys under an exact named tuning table.
///
/// # Safety
/// `out` points to a writable handle slot. `tracks` points to `track_count`
/// initialized configurations. Each preset and non-null tuning name is a
/// valid C string for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_create_tuned(
    sample_rate: u32,
    max_block_frames: u32,
    tracks: *const TrackConfig,
    track_count: u16,
    tuning: *const c_char,
    epoch: u32,
    generation: u32,
    start_frame: u64,
    out: *mut *mut Renderer,
) -> i32 {
    if out.is_null() || !out.is_aligned() {
        return INVALID_ARGUMENT;
    }
    // SAFETY: The host supplies a writable handle slot.
    unsafe { out.write(ptr::null_mut()) };
    if tracks.is_null()
        || !tracks.is_aligned()
        || !(1..=MAX_TRACKS).contains(&track_count)
        || !(8_000..=192_000).contains(&sample_rate)
        || !(1..=MAX_BLOCK_FRAMES).contains(&max_block_frames)
    {
        return INVALID_ARGUMENT;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let tuning = if tuning.is_null() {
            None
        } else {
            // SAFETY: The host supplies a live null-terminated name.
            let Ok(name) = unsafe { CStr::from_ptr(tuning) }.to_str() else {
                return INVALID_ARGUMENT;
            };
            if TuningTable::named(name).is_none() {
                return INVALID_ARGUMENT;
            }
            Some(name.to_owned())
        };
        let mut configs = Vec::with_capacity(usize::from(track_count));
        let mut assigned = [false; MAX_TRACKS as usize];
        // SAFETY: The host supplies this whole initialized array for this call.
        let tracks = unsafe { slice::from_raw_parts(tracks, usize::from(track_count)) };
        for track in tracks {
            let index = usize::from(track.channel);
            if index >= assigned.len() || assigned[index] || track.preset.is_null() {
                return INVALID_ARGUMENT;
            }
            // SAFETY: The host supplies a live null-terminated string.
            let Ok(preset) = unsafe { CStr::from_ptr(track.preset) }.to_str() else {
                return INVALID_ARGUMENT;
            };
            assigned[index] = true;
            configs.push(Track {
                preset: preset.to_owned(),
                channel: track.channel,
            });
        }
        match Renderer::prepare(
            sample_rate,
            max_block_frames,
            configs,
            tuning,
            epoch,
            generation,
            start_frame,
        ) {
            Ok(renderer) => {
                // SAFETY: The host supplies a writable, disjoint handle slot.
                unsafe { out.write(Box::into_raw(Box::new(renderer))) };
                OK
            }
            Err(status) => status,
        }
    }))
    .unwrap_or(RENDER_FAULT)
}

/// Admit a prepared note and parameter packet, borrowing its bytes for the call.
///
/// # Safety
/// A non-null renderer is live and exclusively borrowed. The packet points to
/// `length` initialized immutable bytes disjoint from the renderer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_admit(
    renderer: *mut Renderer,
    packet: *const u8,
    length: usize,
) -> i32 {
    if packet.is_null() || length > MAX_PACKET_BYTES {
        return INVALID_PACKET;
    }
    // SAFETY: The host guarantees a live and exclusive renderer for this call.
    let Some(renderer) = (unsafe { renderer.as_mut() }) else {
        return INVALID_ARGUMENT;
    };
    // SAFETY: The packet is fully initialized and disjoint from the renderer.
    renderer.admit(unsafe { slice::from_raw_parts(packet, length) })
}

/// Prepare a successor generation outside the callback.
///
/// # Safety
/// A non-null renderer is live and exclusively borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_stage(
    renderer: *mut Renderer,
    generation: u32,
    activation_frame: u64,
    ready_through: u64,
) -> i32 {
    // SAFETY: The host guarantees a live and exclusive renderer for this call.
    let Some(renderer) = (unsafe { renderer.as_mut() }) else {
        return INVALID_ARGUMENT;
    };
    catch_unwind(AssertUnwindSafe(|| {
        renderer.stage(generation, activation_frame, ready_through)
    }))
    .unwrap_or(RENDER_FAULT)
}

/// Arm the already admitted successor for its specified activation frame.
///
/// # Safety
/// A non-null renderer is live and exclusively borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_arm(renderer: *mut Renderer) -> i32 {
    // SAFETY: The host guarantees a live and exclusive renderer for this call.
    let Some(renderer) = (unsafe { renderer.as_mut() }) else {
        return INVALID_ARGUMENT;
    };
    renderer
        .timeline
        .arm_generation()
        .map_or(TIMELINE_REJECTED, |()| OK)
}

/// Move the renderer to a fresh epoch outside the callback.
///
/// # Safety
/// A non-null renderer is live and exclusively borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_reset(
    renderer: *mut Renderer,
    epoch: u32,
    generation: u32,
    start_frame: u64,
) -> i32 {
    // SAFETY: The host guarantees a live and exclusive renderer for this call.
    let Some(renderer) = (unsafe { renderer.as_mut() }) else {
        return INVALID_ARGUMENT;
    };
    catch_unwind(AssertUnwindSafe(|| {
        renderer.reset(epoch, generation, start_frame)
    }))
    .unwrap_or(RENDER_FAULT)
}

/// Render one contiguous sample window into the host's planar stereo buffers.
///
/// # Safety
/// A non-null renderer is live and exclusively borrowed. For a nonzero valid
/// frame count, each output is valid for `frames` floats and both outputs
/// are disjoint from each other and from the renderer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_render(
    renderer: *mut Renderer,
    start_frame: u64,
    frames: u32,
    left: *mut f32,
    right: *mut f32,
) -> i32 {
    // SAFETY: The host guarantees a live and exclusive renderer for this call.
    let Some(renderer) = (unsafe { renderer.as_mut() }) else {
        return INVALID_ARGUMENT;
    };
    if frames == 0 {
        return if start_frame == renderer.timeline.next_frame() {
            OK
        } else {
            WRONG_WINDOW
        };
    }
    let samples = frames as usize;
    if frames > renderer.max_block_frames
        || left.is_null()
        || right.is_null()
        || !left.is_aligned()
        || !right.is_aligned()
        || left.addr().abs_diff(right.addr()) < samples * size_of::<f32>()
    {
        return INVALID_ARGUMENT;
    }
    // SAFETY: The caller provides both disjoint output buffers and holds them
    // exclusively until rendering returns. Initialize them before creating slices.
    unsafe {
        left.write_bytes(0, samples);
        right.write_bytes(0, samples);
        renderer.render(
            start_frame,
            slice::from_raw_parts_mut(left, samples),
            slice::from_raw_parts_mut(right, samples),
        )
    }
}

/// Dispose of a native renderer outside the audio callback.
///
/// # Safety
/// A non-null handle was returned by create, is live, and has no outstanding
/// operations or other owners. It must never be passed again after destruction.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn neume_renderer_destroy(renderer: *mut Renderer) {
    if !renderer.is_null() {
        // SAFETY: This is the single release of a handle from Box::into_raw.
        drop(unsafe { Box::from_raw(renderer) });
    }
}

#[cfg(test)]
mod tests {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    use neume_engine::render_batch::RenderBatchHeader;

    use super::*;

    struct CountingAllocator;

    thread_local! {
        static TRACKED: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    }

    // SAFETY: Every allocation operation delegates to System unchanged.
    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = TRACKED.try_with(|counts| {
                if let Some((allocations, frees)) = counts.get() {
                    counts.set(Some((allocations + 1, frees)));
                }
            });
            // SAFETY: The layout is forwarded unchanged to System.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            let _ = TRACKED.try_with(|counts| {
                if let Some((allocations, frees)) = counts.get() {
                    counts.set(Some((allocations, frees + 1)));
                }
            });
            // SAFETY: The live pointer and allocation layout came from System.
            unsafe { System.dealloc(pointer, layout) };
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    fn prepare(preset: &str, channel: u8) -> Renderer {
        Renderer::prepare(
            48_000,
            2048,
            vec![Track {
                channel,
                preset: preset.to_owned(),
            }],
            None,
            1,
            1,
            0,
        )
        .unwrap()
    }

    fn encode(header: RenderBatchHeader, events: &[RenderEvent]) -> Vec<u8> {
        let mut packet = vec![0; MAX_PACKET_BYTES];
        let length = RenderBatch::encode(
            header,
            events,
            RenderBatchLimits {
                events: MAX_PACKET_EVENTS,
                handles: 1,
            },
            &mut packet,
        )
        .unwrap();
        packet.truncate(length);
        packet
    }

    fn note(frame: u64, channel: u8, key: u8, ordinal: u32) -> RenderEvent {
        RenderEvent {
            frame,
            ordinal,
            handle: 0,
            kind: RenderEventKind::NoteOn {
                channel,
                key,
                velocity: 100,
            },
        }
    }

    #[test]
    fn sounding_blocks_and_generation_cut_allocate_and_free_nothing() {
        for (preset, channel, key) in [
            ("fm_bell", 0, 69),
            ("soft_lead", 0, 71),
            ("ambient_drone", 0, 60),
            ("piano_hit", 0, 60),
            ("default", 9, 36),
        ] {
            let mut renderer = prepare(preset, channel);
            let active = RenderBatchHeader {
                epoch: 1,
                generation: 1,
                sequence: 0,
                start_frame: 0,
                end_frame: 2048,
            };
            let next = RenderBatchHeader {
                generation: 2,
                start_frame: 1024,
                ..active
            };
            assert_eq!(
                renderer.admit(&encode(active, &[note(32, channel, key, 0)])),
                OK
            );
            assert_eq!(renderer.stage(2, 1024, 2048), OK);
            assert_eq!(renderer.admit(&encode(next, &[])), OK);
            renderer.timeline.arm_generation().unwrap();
            let mut left = [0.0; 2048];
            let mut right = [0.0; 2048];
            TRACKED.set(Some((0, 0)));
            let status = renderer.render(0, &mut left, &mut right);
            let counts = TRACKED.take();
            assert_eq!(status, OK);
            assert_eq!(counts, Some((0, 0)), "{preset}");
            assert!(left[32..1024].iter().any(|value| value.abs() > 1e-6));
            assert!(
                left[..32]
                    .iter()
                    .chain(&left[1024..])
                    .all(|value| *value == 0.0)
            );
            assert!(
                right[..32]
                    .iter()
                    .chain(&right[1024..])
                    .all(|value| *value == 0.0)
            );
        }
    }

    #[test]
    fn queue_rejection_leaves_coverage_available_for_retry() {
        let mut renderer = prepare("default", 0);
        for sequence in 0..16 {
            let start_frame = u64::from(sequence) * 16;
            let header = RenderBatchHeader {
                epoch: 1,
                generation: 1,
                sequence,
                start_frame,
                end_frame: start_frame + 16,
            };
            let events: [RenderEvent; 16] =
                std::array::from_fn(|index| note(start_frame + index as u64, 0, 60, index as u32));
            assert_eq!(renderer.admit(&encode(header, &events)), OK);
        }
        let header = RenderBatchHeader {
            epoch: 1,
            generation: 1,
            sequence: 16,
            start_frame: 256,
            end_frame: 257,
        };
        let next = encode(header, &[note(256, 0, 69, 0)]);
        assert_eq!(renderer.admit(&next), QUEUE_FULL);
        assert_eq!(renderer.render(0, &mut [0.0; 256], &mut [0.0; 256]), OK);
        assert_eq!(renderer.admit(&next), OK);
        let wrong_channel = encode(
            RenderBatchHeader {
                sequence: 17,
                start_frame: 257,
                end_frame: 258,
                ..header
            },
            &[note(257, 2, 69, 0)],
        );
        assert_eq!(renderer.admit(&wrong_channel), UNSUPPORTED_EVENT);
        assert_eq!(renderer.render(256, &mut [0.0; 1], &mut [0.0; 1]), OK);
    }

    #[test]
    fn cutoff_changes_a_sounding_voice_at_the_declared_frame_without_allocation() {
        let mut unchanged = prepare("soft_lead", 0);
        let mut controlled = prepare("soft_lead", 0);
        let header = RenderBatchHeader {
            epoch: 1,
            generation: 1,
            sequence: 0,
            start_frame: 0,
            end_frame: 2048,
        };
        let lead = note(0, 0, 71, 0);
        let parameter = RenderEvent {
            frame: 1024,
            ordinal: 1,
            handle: 0,
            kind: RenderEventKind::Parameter {
                id: PatchField::Cutoff.id(),
                value: 20.0,
            },
        };
        let invalid = RenderEvent {
            kind: RenderEventKind::Parameter {
                id: u16::MAX,
                value: 20.0,
            },
            ..parameter
        };
        assert_eq!(unchanged.admit(&encode(header, &[lead])), OK);
        assert_eq!(
            controlled.admit(&encode(header, &[lead, invalid])),
            UNSUPPORTED_EVENT
        );
        assert_eq!(controlled.admit(&encode(header, &[lead, parameter])), OK);
        let mut base = [0.0; 2048];
        let mut marked = [0.0; 2048];
        let mut right = [0.0; 2048];
        assert_eq!(unchanged.render(0, &mut base, &mut right), OK);
        TRACKED.set(Some((0, 0)));
        let result = controlled.render(0, &mut marked, &mut right);
        let counts = TRACKED.take();
        assert_eq!(result, OK);
        assert_eq!(counts, Some((0, 0)));
        assert_eq!(&base[..1024], &marked[..1024]);
        let energy = |values: &[f32]| values.iter().map(|value| value * value).sum::<f32>();
        assert!(energy(&marked[1792..]) < energy(&base[1792..]) * 0.5);
    }

    #[cfg(feature = "fixtures")]
    #[test]
    fn tuned_owner_note_reaches_the_audio_at_both_sample_rates() {
        // Isolate the source degree from the lead in the committed owner
        // fixture. Use a steady probe preset for the frequency measurement.
        let owner: serde_json::Value = serde_json::from_str(include_str!(
            "../../../examples/integrations/shared/fixtures/yaman-in-teental.json"
        ))
        .unwrap();
        for rate in [44_100, 48_000_u32] {
            let preview = owner["previews"]
                .as_array()
                .unwrap()
                .iter()
                .find(|preview| {
                    preview["sample_rate"] == rate && preview["renderer_tuning"] == "sruti_22"
                })
                .unwrap();
            let probe = preview["notes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|note| note["voice"] == "gat")
                .unwrap();
            let key = probe["source_key"].as_u64().unwrap() as u8;
            assert_eq!(probe["output_key"], key);
            let expected = probe["tuning_projection"]["source_micro_hz"]
                .as_f64()
                .unwrap()
                / 1e6;
            let mut renderer = Renderer::prepare(
                rate,
                1024,
                vec![Track {
                    channel: 0,
                    preset: "hollow_flute".to_owned(),
                }],
                Some("sruti_22".to_owned()),
                1,
                1,
                0,
            )
            .unwrap();
            let header = RenderBatchHeader {
                epoch: 1,
                generation: 1,
                sequence: 0,
                start_frame: 0,
                end_frame: u64::from(rate),
            };
            assert_eq!(renderer.admit(&encode(header, &[note(0, 0, key, 0)])), OK);
            let mut left = vec![0.0; rate as usize];
            let mut right = vec![0.0; rate as usize];
            for (index, (left, right)) in left
                .chunks_mut(1024)
                .zip(right.chunks_mut(1024))
                .enumerate()
            {
                assert_eq!(renderer.render((index * 1024) as u64, left, right), OK);
            }
            let crossings: Vec<_> = left[(rate / 2) as usize..]
                .windows(2)
                .enumerate()
                .filter(|(_, samples)| samples[0] <= 0.0 && samples[1] > 0.0)
                .map(|(index, samples)| {
                    index as f64 + f64::from(-samples[0]) / f64::from(samples[1] - samples[0])
                })
                .collect();
            let measured = (crossings.len() - 1) as f64 * f64::from(rate)
                / (crossings.last().unwrap() - crossings.first().unwrap());
            let error_cents = 1_200.0 * (measured / expected).log2();
            println!(
                "{rate} Hz host: expected {expected:.4} Hz, measured {measured:.4} Hz ({error_cents:+.4} cents)"
            );
            assert!(
                error_cents.abs() < 1.0,
                "{rate} Hz host: expected {expected:.4} Hz, measured {measured:.4} Hz ({error_cents:+.4} cents)"
            );
        }
    }
}
