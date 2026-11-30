//! Device-independent transport, bounded event admission, and metronome.

use std::sync::atomic::{AtomicU64, Ordering};

use neume_core::ticks::Ticks;

use crate::click::ClickSynth;
use crate::scheduler::{
    DispatchedEvent, RealtimeScheduler, SchedEvent, ScheduleCommand, Scheduler,
};
use crate::transport::Transport;

const SCHEDULE_FEED_CAPACITY: usize = Scheduler::DEFAULT_CAPACITY;
const DISPATCH_BUFFER_CAPACITY: usize = SCHEDULE_FEED_CAPACITY * 2;

/// Owns timing, scheduled-event dispatch, and metronome state between audio blocks.
///
/// An adapter advances the transport with its own frame clock, passes the
/// resulting tick range to the kernel, and consumes the dispatched events.
/// Allocate dispatch storage before starting the render loop.
pub struct AudioKernel {
    transport: Transport,
    schedule_tx: crossbeam_channel::Sender<ScheduleCommand>,
    schedule_rx: crossbeam_channel::Receiver<ScheduleCommand>,
    scheduler: RealtimeScheduler,
    dropped_schedule_events: AtomicU64,
    click: ClickSynth,
}

impl AudioKernel {
    /// Allocate callback queues and bind them to the supplied transport.
    pub fn new(transport: Transport) -> Self {
        let sample_rate = transport.sample_rate().max(1) as f32;
        let (schedule_tx, schedule_rx) = crossbeam_channel::bounded(SCHEDULE_FEED_CAPACITY);
        Self {
            transport,
            schedule_tx,
            schedule_rx,
            scheduler: RealtimeScheduler::new(SCHEDULE_FEED_CAPACITY),
            dropped_schedule_events: AtomicU64::new(0),
            click: ClickSynth::new(sample_rate),
        }
    }

    /// The atomically controlled metronome.
    pub const fn click(&self) -> &ClickSynth {
        &self.click
    }

    /// Shared transport handle.
    #[must_use]
    pub fn transport(&self) -> &Transport {
        &self.transport
    }

    /// Schedule an event at the given absolute tick.
    pub fn schedule(&self, tick: Ticks, event: SchedEvent) {
        let command = self.scheduler.stamp(tick, event);
        if self.schedule_tx.try_send(command).is_err() {
            self.dropped_schedule_events.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Return the generation stamped onto new schedule submissions.
    ///
    /// The value starts at zero and increases only after successful calls to
    /// [`cut_schedule_generation`](Self::cut_schedule_generation).
    #[must_use]
    pub fn schedule_generation(&self) -> u64 {
        self.scheduler.generation()
    }

    /// Invalidate every queued event from the current schedule generation.
    ///
    /// This is an O(1), allocation-free callback-side commit primitive. The
    /// successful atomic update is the cut point: producer submissions stamped
    /// before it are discarded on the callback even when they reach the feed
    /// afterward, while submissions stamped after it remain eligible. Stale
    /// queue entries are released incrementally by the next bounded scheduler
    /// pump.
    ///
    /// Call this from the same callback execution context that pumps blocks,
    /// before pumping the first block of a replacement session. This ordering
    /// prevents an already-produced dispatch batch from crossing the session
    /// commit. The method returns the new generation, or `None` only if the
    /// `u64` generation space has been exhausted. Exhaustion never wraps and
    /// leaves the active generation unchanged.
    #[must_use]
    pub fn cut_schedule_generation(&self) -> Option<u64> {
        self.scheduler.cut_generation()
    }

    /// Number of schedule submissions that could not dispatch.
    ///
    /// This includes full bounded storage, events made stale by a forward seek,
    /// dispatch scratch overflow, and events invalidated by a schedule
    /// generation cut.
    #[must_use]
    pub fn dropped_schedule_events(&self) -> u64 {
        self.dropped_schedule_events.load(Ordering::Relaxed)
    }

    /// Maximum number of events waiting in the control-to-audio feed.
    #[must_use]
    pub const fn schedule_feed_capacity(&self) -> usize {
        SCHEDULE_FEED_CAPACITY
    }

    /// Required capacity for an allocation-free dispatch scratch
    /// buffer.
    ///
    /// This covers a full deferred queue plus a full incoming feed.
    /// Callers driving an audio callback should allocate a
    /// `Vec<DispatchedEvent>` with at least this capacity before the
    /// stream starts, then reuse it with
    /// [`pump_block_window_into`](Self::pump_block_window_into).
    #[must_use]
    pub const fn dispatch_buffer_capacity(&self) -> usize {
        DISPATCH_BUFFER_CAPACITY
    }

    /// Dispatch one audio block into caller-owned, preallocated storage.
    ///
    /// `batch` is cleared and reused without growing. Events that do
    /// not fit in its existing capacity are counted by
    /// [`dropped_schedule_events`](Self::dropped_schedule_events).
    /// Allocate at least [`dispatch_buffer_capacity`](Self::dispatch_buffer_capacity)
    /// entries before starting the audio stream to cover the kernel's
    /// complete bounded pending-event set.
    pub fn pump_block_window_into(
        &self,
        start: Ticks,
        end: Ticks,
        block_size: u32,
        batch: &mut Vec<DispatchedEvent>,
    ) {
        let dropped = self.scheduler.dispatch_into(
            &self.schedule_rx,
            start,
            end,
            block_size,
            &self.transport,
            batch,
        );
        self.dropped_schedule_events
            .fetch_add(dropped, Ordering::Relaxed);
        // Beat-boundary click triggers. Compute every beat boundary
        // tick that falls in `[start, end)` and fire the click synth.
        // The count-in click is handled separately by
        // pump_count_in_clicks.
        if end > start {
            let ppq = self.transport.ppq().max(1);
            let beat_ticks = Ticks::from(ppq);
            let bpb = self.transport.beats_per_bar().max(1);
            let mut t = start - (start.rem_euclid(beat_ticks));
            if t < start {
                t += beat_ticks;
            }
            while t < end {
                let beat_in_bar = ((t / beat_ticks) as u32).rem_euclid(bpb) + 1;
                self.click.trigger(beat_in_bar);
                t += beat_ticks;
            }
        }
    }

    /// Fire one click trigger. Exposed so callers driving a count-in
    /// (which holds the transport tick at 0) can still produce audible
    /// beats.
    pub fn trigger_click(&self, beat_in_bar_one_based: u32) {
        self.click.trigger(beat_in_bar_one_based);
    }

    /// Render the click synth into `out` (interleaved stereo,
    /// `2 * frames` long). Existing samples are summed, not replaced.
    pub fn process_click_into(&self, out: &mut [f32], frames: u32) -> u32 {
        let sr = self.transport.sample_rate();
        if sr > 0 {
            self.click.set_sample_rate(sr as f32);
        }
        self.click.process_block(out, frames)
    }

    /// Fire the count-in metronome for the block the driver just
    /// advanced. `count_in_elapsed` is how many count-in frames had
    /// elapsed before this block began and `count_in_frames` is how many
    /// this block consumed, both taken from
    /// [`Transport::advance_block`](crate::Transport::advance_block); a
    /// click fires for every beat boundary in the pre-advance span
    /// `[count_in_elapsed, count_in_elapsed + count_in_frames)`, so the
    /// frame-0 downbeat and the final count-in beat both land in the
    /// block that actually covers them. Beats are spaced by the current
    /// BPM / sample rate / meter.
    pub fn pump_count_in_clicks(&self, count_in_elapsed: u64, count_in_frames: u64) {
        if count_in_frames == 0 {
            return;
        }
        let sr = self.transport.sample_rate();
        let bpm = self.transport.bpm();
        let bpb = self.transport.beats_per_bar().max(1);
        if sr == 0 || bpm <= 0.0 {
            return;
        }
        let beat_frames = (60.0 * f64::from(sr) / bpm).round() as u64;
        if beat_frames == 0 {
            return;
        }
        let block_end = count_in_elapsed + count_in_frames;
        // First beat boundary at or after the pre-advance elapsed frame.
        let first_index = count_in_elapsed.div_ceil(beat_frames);
        let mut beat_frame = first_index * beat_frames;
        while beat_frame < block_end {
            let beat_in_bar = (beat_frame / beat_frames) as u32;
            let beat_in_bar = beat_in_bar.rem_euclid(bpb) + 1;
            self.trigger_click(beat_in_bar);
            beat_frame += beat_frames;
        }
    }
}
