//! Regression at the DSL and engine scheduler boundary.

use neume_engine::{SchedEvent, Scheduler, Transport};

#[test]
fn weighted_mini_notation_dispatches_at_expected_ticks_across_blocks() {
    let program = neume_dsl::parse("voice phrase with synth :pluck = \"c4@2 [e4@2 g4] c5\"\n")
        .expect("weighted mini-notation parses in a voice");
    let schedule = neume_dsl::schedule(&program).expect("weighted voice schedules");
    let mut scheduler = Scheduler::new();
    scheduler.schedule_pattern(&schedule.voices["phrase"], 0, "lead");
    let transport = Transport::new();

    let events = [(0, 960), (960, 1280), (1280, 1440), (1440, 1921)]
        .into_iter()
        .flat_map(|(start, end)| scheduler.dispatch(start, end, 256, &transport))
        .map(|entry| match entry.event {
            SchedEvent::NoteOn {
                key, destination, ..
            } => {
                assert_eq!(destination, "lead");
                (entry.tick, key, true)
            }
            SchedEvent::NoteOff {
                key, destination, ..
            } => {
                assert_eq!(destination, "lead");
                (entry.tick, key, false)
            }
            ref event => panic!("unexpected scheduled event {event:?}"),
        })
        .collect::<Vec<_>>();

    assert_eq!(
        events,
        [
            (0, 60, true),
            (960, 60, false),
            (960, 64, true),
            (1280, 64, false),
            (1280, 67, true),
            (1440, 67, false),
            (1440, 72, true),
            (1920, 72, false),
        ]
    );
}
