//! Execute the scheduled-lane wire format through the portable synth engines.

use neume_engine::frame_timeline::{RenderSpan, RenderTimeline};
use neume_engine::render_batch::{
    RENDER_BATCH_HEADER_BYTES, RENDER_EVENT_BYTES, RenderBatch, RenderBatchHeader,
    RenderBatchLimits, RenderEvent, RenderEventKind,
};
use neume_engine::synth::TrackSynth;
use neume_synth::patch::VoiceKindTag;
use neume_synth::presets;

const QUANTUM: u64 = 128;
const START_FRAME: u64 = 1_024;
const LOCAL_ONSET: u64 = 64;

fn main() {
    let fixtures = [
        ("default", VoiceKindTag::Subtractive, 0, 60),
        ("fm_epiano", VoiceKindTag::Fm, 0, 60),
        ("square_lead", VoiceKindTag::Wavetable, 0, 60),
        ("piano_hit", VoiceKindTag::Sample, 0, 60),
        ("kick909_bus", VoiceKindTag::Drum, 0, 36),
        ("default", VoiceKindTag::Subtractive, 9, 36),
    ];
    for (preset, expected_kind, channel, key) in fixtures {
        assert_eq!(
            presets::lookup(preset).unwrap().params.voice_kind,
            expected_kind
        );
        check_render(preset, channel, key);
    }
}

fn check_render(preset: &str, channel: u8, key: u8) {
    let events = [
        RenderEvent {
            frame: START_FRAME + LOCAL_ONSET,
            ordinal: 0,
            handle: 0,
            kind: RenderEventKind::NoteOn {
                channel,
                key,
                velocity: 100,
            },
        },
        RenderEvent {
            frame: START_FRAME + QUANTUM + LOCAL_ONSET,
            ordinal: 1,
            handle: 0,
            kind: RenderEventKind::NoteOff { channel, key },
        },
    ];
    let header = RenderBatchHeader {
        epoch: 1,
        generation: 2,
        sequence: 0,
        start_frame: START_FRAME,
        end_frame: START_FRAME + 2 * QUANTUM,
    };
    let limits = RenderBatchLimits {
        events: 2,
        handles: 1,
    };
    let mut packet = [0_u8; RENDER_BATCH_HEADER_BYTES + 2 * RENDER_EVENT_BYTES];
    let length = RenderBatch::encode(header, &events, limits, &mut packet).unwrap();
    let batch = RenderBatch::decode(&packet[..length], limits).unwrap();
    assert_eq!(batch.header(), header);
    let mut timeline = RenderTimeline::new(header.epoch, header.generation, START_FRAME);
    timeline.admit(batch).unwrap();

    let mut track = TrackSynth::new(preset, channel).unwrap();
    track.activate(48_000.0).unwrap();
    let mut output = [0.0_f32; QUANTUM as usize * 2];
    for frame in [START_FRAME, START_FRAME + QUANTUM] {
        let span = RenderSpan {
            generation: header.generation,
            start_frame: frame,
            end_frame: frame + QUANTUM,
        };
        assert_eq!(
            timeline.advance(QUANTUM as u32).unwrap(),
            [Some(span), None]
        );
        let events = batch.events_in_frames(span.start_frame..span.end_frame);
        assert_eq!(events.len(), 1);
        assert!(track.render(&mut output, |synth, _| {
            for event in events {
                let offset = (event.frame - frame) as u32;
                match event.kind {
                    RenderEventKind::NoteOn {
                        channel,
                        key,
                        velocity,
                    } => synth.note_on(channel, key, velocity, offset),
                    RenderEventKind::NoteOff { channel, key } => {
                        synth.note_off(channel, key, offset);
                    }
                    _ => unreachable!("only note events in the fixture"),
                }
            }
        }));
        assert!(output.iter().all(|sample| sample.is_finite()));
        if frame == START_FRAME {
            let (before, after) = output.split_at(2 * LOCAL_ONSET as usize);
            assert!(before.iter().all(|sample| *sample == 0.0));
            assert!(after.iter().any(|sample| sample.abs() > 1.0e-6), "{preset}");
        }
    }
}
