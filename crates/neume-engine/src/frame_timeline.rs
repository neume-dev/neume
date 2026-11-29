//! Admit complete frame batches and select the generation for each render span.

use crate::render_batch::RenderBatch;

/// A nonempty half-open render span and the generation allowed to sound in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderSpan {
    /// Active scheduled generation.
    pub generation: u32,
    /// Inclusive first frame.
    pub start_frame: u64,
    /// Exclusive last frame.
    pub end_frame: u64,
}

/// Failure to admit a batch or advance a render window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderTimelineError {
    /// Batch belongs to an earlier or unknown render epoch.
    #[error("render epoch mismatch")]
    WrongEpoch,
    /// Generation is stale or was never staged.
    #[error("render generation is inactive")]
    WrongGeneration,
    /// A batch was duplicated, skipped, or arrived out of sequence.
    #[error("render batch sequence mismatch")]
    WrongSequence,
    /// Coverage must start exactly at the end of the previous admitted batch.
    #[error("render batch coverage is discontinuous")]
    Discontinuity,
    /// New coverage has already passed its activation point or is empty.
    #[error("invalid render generation activation range")]
    ActivationRange,
    /// No successor has been staged or a staged successor was already armed.
    #[error("no unarmed render generation")]
    NoUnarmedSuccessor,
    /// Old or successor coverage is too short to arm the transition.
    #[error("render generation activation is waiting for coverage")]
    ActivationNotReady,
    /// The stream ran out of prepared work.
    #[error("render coverage ends before the requested block")]
    Underrun,
    /// The renderer has latched a fault. A new epoch is required.
    #[error("render timeline requires a new epoch")]
    Faulted,
    /// Frame or sequence space cannot wrap.
    #[error("render clock or sequence exhausted")]
    Exhausted,
}

#[derive(Clone, Copy, Debug)]
struct Coverage {
    generation: u32,
    next_sequence: u32,
    end_frame: u64,
}

impl Coverage {
    const fn new(generation: u32, start_frame: u64) -> Self {
        Self {
            generation,
            next_sequence: 0,
            end_frame: start_frame,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Successor {
    coverage: Coverage,
    activation_frame: u64,
    ready_through: u64,
    armed: bool,
}

/// Bounded frame coverage and generation authority for one render stream.
///
/// The transport owns packet storage. This timeline checks packet identities
/// on admission and tells the renderer which generation may sound in each
/// part of a block. A stream has one current generation and at most one
/// prepared successor.
#[derive(Debug)]
pub struct RenderTimeline {
    epoch: u32,
    next_frame: u64,
    active: Coverage,
    successor: Option<Successor>,
    faulted: bool,
}

impl RenderTimeline {
    /// Open an epoch at an explicit frame anchor and generation.
    #[must_use]
    pub const fn new(epoch: u32, generation: u32, frame: u64) -> Self {
        Self {
            epoch,
            next_frame: frame,
            active: Coverage::new(generation, frame),
            successor: None,
            faulted: false,
        }
    }

    /// First frame the renderer may request from this epoch.
    #[must_use]
    pub const fn next_frame(&self) -> u64 {
        self.next_frame
    }

    /// Move to a fresh epoch after a seek, stop, or output restart.
    pub fn reset_epoch(
        &mut self,
        epoch: u32,
        generation: u32,
        frame: u64,
    ) -> Result<(), RenderTimelineError> {
        if epoch <= self.epoch {
            return Err(RenderTimelineError::WrongEpoch);
        }
        *self = Self::new(epoch, generation, frame);
        Ok(())
    }

    /// Stage a new generation and the minimum complete coverage needed at activation.
    ///
    /// A newer unarmed generation can replace an earlier unarmed stage.
    pub fn stage_generation(
        &mut self,
        generation: u32,
        activation_frame: u64,
        ready_through: u64,
    ) -> Result<(), RenderTimelineError> {
        self.check_active()?;
        if activation_frame < self.next_frame || ready_through <= activation_frame {
            return Err(RenderTimelineError::ActivationRange);
        }
        if generation <= self.active.generation
            || self
                .successor
                .is_some_and(|next| next.armed || generation <= next.coverage.generation)
        {
            return Err(RenderTimelineError::WrongGeneration);
        }
        self.successor = Some(Successor {
            coverage: Coverage::new(generation, activation_frame),
            activation_frame,
            ready_through,
            armed: false,
        });
        Ok(())
    }

    /// Admit one validated batch to either active or prepared future coverage.
    pub fn admit(&mut self, batch: RenderBatch<'_>) -> Result<(), RenderTimelineError> {
        self.check_active()?;
        let header = batch.header();
        if header.epoch != self.epoch {
            return Err(RenderTimelineError::WrongEpoch);
        }
        let coverage = if header.generation == self.active.generation {
            &mut self.active
        } else {
            &mut self
                .successor
                .as_mut()
                .filter(|next| next.coverage.generation == header.generation)
                .ok_or(RenderTimelineError::WrongGeneration)?
                .coverage
        };
        if header.sequence != coverage.next_sequence {
            return Err(RenderTimelineError::WrongSequence);
        }
        if header.start_frame != coverage.end_frame {
            return Err(RenderTimelineError::Discontinuity);
        }
        coverage.next_sequence = coverage
            .next_sequence
            .checked_add(1)
            .ok_or(RenderTimelineError::Exhausted)?;
        coverage.end_frame = header.end_frame;
        Ok(())
    }

    /// Arm the transition only after both sides of the boundary are covered.
    pub fn arm_generation(&mut self) -> Result<(), RenderTimelineError> {
        self.check_active()?;
        let next = self
            .successor
            .as_mut()
            .filter(|next| !next.armed)
            .ok_or(RenderTimelineError::NoUnarmedSuccessor)?;
        if next.activation_frame < self.next_frame {
            return Err(RenderTimelineError::ActivationRange);
        }
        if self.active.end_frame < next.activation_frame
            || next.coverage.end_frame < next.ready_through
        {
            return Err(RenderTimelineError::ActivationNotReady);
        }
        next.armed = true;
        Ok(())
    }

    /// Select up to two frame spans for one block, advancing the frame clock.
    ///
    /// An underrun latches a fault before returning any span for the block.
    /// After a successful transition, callbacks admit only the new generation.
    pub fn advance(&mut self, frames: u32) -> Result<[Option<RenderSpan>; 2], RenderTimelineError> {
        self.check_active()?;
        let start = self.next_frame;
        let end = start
            .checked_add(u64::from(frames))
            .ok_or(RenderTimelineError::Exhausted)?;
        if start == end {
            return Ok([None, None]);
        }
        let spans = if let Some(next) = self
            .successor
            .filter(|next| next.armed && next.activation_frame < end)
        {
            if end > next.coverage.end_frame {
                return self.underrun(end);
            }
            let split = next.activation_frame;
            let old_generation = self.active.generation;
            self.active = next.coverage;
            self.successor = None;
            let new = Some(RenderSpan {
                generation: self.active.generation,
                start_frame: split,
                end_frame: end,
            });
            if start == split {
                [new, None]
            } else {
                [
                    Some(RenderSpan {
                        generation: old_generation,
                        start_frame: start,
                        end_frame: split,
                    }),
                    new,
                ]
            }
        } else {
            if end > self.active.end_frame {
                return self.underrun(end);
            }
            [
                Some(RenderSpan {
                    generation: self.active.generation,
                    start_frame: start,
                    end_frame: end,
                }),
                None,
            ]
        };
        self.next_frame = end;
        Ok(spans)
    }

    fn check_active(&self) -> Result<(), RenderTimelineError> {
        if self.faulted {
            return Err(RenderTimelineError::Faulted);
        }
        Ok(())
    }

    fn underrun(&mut self, end_frame: u64) -> Result<[Option<RenderSpan>; 2], RenderTimelineError> {
        self.next_frame = end_frame;
        self.faulted = true;
        Err(RenderTimelineError::Underrun)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_batch::{RENDER_BATCH_HEADER_BYTES, RenderBatchHeader, RenderBatchLimits};

    fn admit_coverage(
        timeline: &mut RenderTimeline,
        epoch: u32,
        generation: u32,
        sequence: u32,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<(), RenderTimelineError> {
        let mut bytes = [0; RENDER_BATCH_HEADER_BYTES];
        let limits = RenderBatchLimits {
            events: 0,
            handles: 0,
        };
        let header = RenderBatchHeader {
            epoch,
            generation,
            sequence,
            start_frame,
            end_frame,
        };
        RenderBatch::encode(header, &[], limits, &mut bytes).unwrap();
        timeline.admit(RenderBatch::decode(&bytes, limits).unwrap())
    }

    #[test]
    fn a_mid_block_activation_cuts_off_the_old_generation_at_that_frame() {
        let mut timeline = RenderTimeline::new(2, 10, 0);
        admit_coverage(&mut timeline, 2, 10, 0, 0, 512).unwrap();
        timeline.stage_generation(11, 96, 256).unwrap();
        assert_eq!(
            timeline.arm_generation(),
            Err(RenderTimelineError::ActivationNotReady)
        );
        admit_coverage(&mut timeline, 2, 11, 0, 96, 256).unwrap();
        timeline.arm_generation().unwrap();
        assert_eq!(
            timeline.advance(128).unwrap(),
            [
                Some(RenderSpan {
                    generation: 10,
                    start_frame: 0,
                    end_frame: 96
                }),
                Some(RenderSpan {
                    generation: 11,
                    start_frame: 96,
                    end_frame: 128
                }),
            ]
        );
        assert_eq!(
            admit_coverage(&mut timeline, 2, 10, 1, 512, 640),
            Err(RenderTimelineError::WrongGeneration)
        );
        assert_eq!(timeline.advance(128).unwrap()[0].unwrap().generation, 11);
    }

    #[test]
    fn an_activation_at_the_boundary_owns_the_next_full_block() {
        let mut timeline = RenderTimeline::new(1, 0, 0);
        admit_coverage(&mut timeline, 1, 0, 0, 0, 128).unwrap();
        timeline.stage_generation(1, 128, 256).unwrap();
        admit_coverage(&mut timeline, 1, 1, 0, 128, 256).unwrap();
        timeline.arm_generation().unwrap();
        assert_eq!(timeline.advance(128).unwrap()[0].unwrap().generation, 0);
        assert_eq!(
            timeline.advance(128).unwrap(),
            [
                Some(RenderSpan {
                    generation: 1,
                    start_frame: 128,
                    end_frame: 256,
                }),
                None,
            ],
        );
    }

    #[test]
    fn a_gap_or_duplicate_is_rejected_and_underrun_requires_a_fresh_epoch() {
        let mut timeline = RenderTimeline::new(1, 2, 128);
        assert_eq!(
            admit_coverage(&mut timeline, 1, 2, 0, 192, 256),
            Err(RenderTimelineError::Discontinuity)
        );
        admit_coverage(&mut timeline, 1, 2, 0, 128, 256).unwrap();
        assert_eq!(
            admit_coverage(&mut timeline, 1, 2, 0, 256, 384),
            Err(RenderTimelineError::WrongSequence)
        );
        assert_eq!(timeline.advance(256), Err(RenderTimelineError::Underrun));
        assert_eq!(
            admit_coverage(&mut timeline, 1, 2, 1, 256, 384),
            Err(RenderTimelineError::Faulted)
        );
        timeline.reset_epoch(2, 1, 0).unwrap();
        assert_eq!(
            admit_coverage(&mut timeline, 1, 2, 1, 256, 384),
            Err(RenderTimelineError::WrongEpoch)
        );
        admit_coverage(&mut timeline, 2, 1, 0, 0, 128).unwrap();
        assert_eq!(timeline.advance(128).unwrap()[0].unwrap().generation, 1);
    }
}
