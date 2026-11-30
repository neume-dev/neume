//! Prepare scheduled MIDI events from the core's signal queries.
//!
//! Preparation owns and materializes each query window. Run it on the
//! control side before admitting the events to the bounded scheduler.

use neume_core::{SignalSpec, TickRange, Ticks};

use crate::SchedEvent;

/// Sample a signal into MIDI continuous-controller events.
///
/// Bipolar signals map `-1.0..=1.0` to `0..=127`. A non-degenerate
/// [`SignalSpec::Segments`] envelope uses its authored minimum and maximum so
/// the complete envelope spans the destination range.
#[must_use]
pub fn signal_to_cc(
    signal: &SignalSpec,
    cc: u8,
    channel: u8,
    range: TickRange,
    step: Ticks,
    destination: &str,
) -> Vec<(Ticks, SchedEvent)> {
    discretize(signal, range, step, |value| SchedEvent::Cc {
        channel: channel.min(15),
        cc: cc.min(127),
        value: quantize_u7(normalize(signal, value)),
        destination: destination.to_owned().into(),
    })
}

/// Sample a signal into signed 14-bit MIDI pitch-bend events.
///
/// Values below zero use the MIDI negative extent of 8192 steps; values at
/// or above zero use the positive extent of 8191 steps.
#[must_use]
pub fn signal_to_pitch_bend(
    signal: &SignalSpec,
    channel: u8,
    range: TickRange,
    step: Ticks,
    destination: &str,
) -> Vec<(Ticks, SchedEvent)> {
    discretize(signal, range, step, |value| {
        let bipolar = normalize(signal, value).mul_add(2.0, -1.0);
        let value = if bipolar < 0.0 {
            (bipolar * 8192.0).round()
        } else {
            (bipolar * 8191.0).round()
        } as i16;
        SchedEvent::PitchBend {
            channel: channel.min(15),
            value,
            destination: destination.to_owned().into(),
        }
    })
}

/// Sample a signal into MIDI channel-pressure events.
#[must_use]
pub fn signal_to_channel_pressure(
    signal: &SignalSpec,
    channel: u8,
    range: TickRange,
    step: Ticks,
    destination: &str,
) -> Vec<(Ticks, SchedEvent)> {
    discretize(signal, range, step, |value| SchedEvent::ChannelPressure {
        channel: channel.min(15),
        value: quantize_u7(normalize(signal, value)),
        destination: destination.to_owned().into(),
    })
}

fn discretize<F>(
    signal: &SignalSpec,
    range: TickRange,
    step: Ticks,
    mut event: F,
) -> Vec<(Ticks, SchedEvent)>
where
    F: FnMut(f64) -> SchedEvent,
{
    let Some(step) = step.checked_abs().filter(|step| *step > 0) else {
        return Vec::new();
    };
    signal
        .to_query(step)
        .query(range)
        .into_iter()
        .map(|sample| (sample.start_tick(), event(sample.value())))
        .collect()
}

fn normalize(signal: &SignalSpec, value: f64) -> f64 {
    let unit = if let Some((lo, hi)) = signal.authored_range() {
        (value - lo) / (hi - lo)
    } else {
        value.mul_add(0.5, 0.5)
    };
    if unit.is_finite() {
        unit.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn quantize_u7(unit: f64) -> u8 {
    (unit * 127.0).round() as u8
}

#[cfg(test)]
mod tests {
    use neume_core::{Ease, SegPoint};

    use super::*;
    use crate::{Scheduler, Transport};

    #[test]
    fn sine_cc_matches_the_bipolar_contour() {
        let signal = SignalSpec::Sine {
            period: 480,
            phase: 0.0,
        };
        let events = signal_to_cc(&signal, 74, 3, TickRange::new(0, 480), 120, "midi:out");
        let values = events
            .iter()
            .map(|(_, event)| match event {
                SchedEvent::Cc { value, .. } => *value,
                other => panic!("expected CC, got {other:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(values, vec![64, 127, 64, 0]);
        assert!(matches!(
            &events[0].1,
            SchedEvent::Cc {
                channel: 3,
                cc: 74,
                destination,
                ..
            } if destination == "midi:out"
        ));
    }

    #[test]
    fn pitch_bend_uses_the_full_signed_range() {
        let signal = SignalSpec::Segments(vec![
            SegPoint {
                at: 0,
                value: -1.0,
                curve: Ease::Linear,
            },
            SegPoint {
                at: 1,
                value: 0.0,
                curve: Ease::Linear,
            },
            SegPoint {
                at: 2,
                value: 1.0,
                curve: Ease::Linear,
            },
        ]);
        let events = signal_to_pitch_bend(&signal, 0, TickRange::new(0, 3), 1, "synth:default");
        let values = events
            .iter()
            .map(|(_, event)| match event {
                SchedEvent::PitchBend { value, .. } => *value,
                other => panic!("expected pitch bend, got {other:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(values, vec![-8192, 0, 8191]);
    }

    #[test]
    fn segments_map_their_authored_range_to_u7() {
        let signal = SignalSpec::Segments(vec![
            SegPoint {
                at: 0,
                value: 10.0,
                curve: Ease::Linear,
            },
            SegPoint {
                at: 20,
                value: 20.0,
                curve: Ease::Linear,
            },
        ]);
        let values =
            signal_to_channel_pressure(&signal, 0, TickRange::new(0, 21), 10, "synth:default")
                .into_iter()
                .map(|(_, event)| match event {
                    SchedEvent::ChannelPressure { value, .. } => value,
                    other => panic!("expected channel pressure, got {other:?}"),
                })
                .collect::<Vec<_>>();
        assert_eq!(values, vec![0, 64, 127]);
    }

    #[test]
    fn constants_are_normalized_controls() {
        let signal = SignalSpec::Const(0.25);
        let events = signal_to_cc(&signal, 1, 0, TickRange::new(0, 1), 1, "out");
        assert!(matches!(
            events.as_slice(),
            [(0, SchedEvent::Cc { value: 32, .. })]
        ));
    }

    #[test]
    fn invalid_steps_emit_nothing() {
        let signal = SignalSpec::Const(0.0);
        assert!(signal_to_cc(&signal, 1, 0, TickRange::new(0, 10), 0, "out").is_empty());
        assert!(signal_to_cc(&signal, 1, 0, TickRange::new(0, 10), Ticks::MIN, "out").is_empty());
    }

    #[test]
    fn subdivided_signal_queries_produce_the_same_scheduled_midi_trace() {
        let signal = SignalSpec::Saw { period: 5 };
        let prepare =
            |start, end| signal_to_cc(&signal, 74, 3, TickRange::new(start, end), -3, "midi:out");
        let prepared_whole = prepare(0, 13);
        let prepared_parts = [(0, 5), (5, 10), (10, 13)]
            .into_iter()
            .flat_map(|(start, end)| prepare(start, end));
        let mut whole = Scheduler::new();
        let mut parts = Scheduler::new();
        for (tick, event) in prepared_whole {
            whole.schedule(tick, event);
        }
        for (tick, event) in prepared_parts {
            parts.schedule(tick, event);
        }
        let transport = Transport::new();
        let mut trace = Vec::new();
        for (start, end) in [(0, 5), (5, 10), (10, 13)] {
            let events = parts.dispatch(start, end, 100, &transport);
            assert_eq!(events, whole.dispatch(start, end, 100, &transport));
            trace.extend(events.into_iter().map(|entry| match entry.event {
                SchedEvent::Cc {
                    channel: 3,
                    cc: 74,
                    value,
                    destination,
                } if destination == "midi:out" => (entry.tick, entry.frame_offset, value),
                ref event => panic!("unexpected scheduled event {event:?}"),
            }));
        }
        assert_eq!(
            trace,
            [
                (0, 0, 0),
                (3, 60, 76),
                (6, 20, 25),
                (9, 80, 102),
                (12, 66, 51)
            ]
        );
        let signed_ticks = prepare(-4, 2)
            .into_iter()
            .map(|(tick, _)| tick)
            .collect::<Vec<_>>();
        assert_eq!(signed_ticks, [-3, 0]);
    }

    #[test]
    fn repeated_random_signal_discretization_is_identical() {
        let signal = SignalSpec::RandHold { seed: 42, step: 7 };
        let range = TickRange::new(-50, 100);
        assert_eq!(
            signal_to_cc(&signal, 1, 0, range, 3, "out"),
            signal_to_cc(&signal, 1, 0, range, 3, "out")
        );
    }
}
