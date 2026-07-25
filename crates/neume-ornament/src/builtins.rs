use std::f64::consts::TAU;

use neume_core::articulation::OrnamentGesture;
use neume_core::{Event, MidiEvent, PitchBendEvent, Ticks};
use neume_synth::TuningTable;

use crate::OrnamentRealize;

/// Built-in ornament families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinOrnament {
    /// Carnatic oscillation around the host.
    Kampita,
    /// Directed slide into the host.
    Jaru,
    /// Directed slide away from the host.
    Meend,
    /// Fast three-note neighboring cluster.
    Murki,
    /// Short grace touch before the host.
    Kan,
    /// Upper-neighbor alternation.
    Trill,
    /// Upper, host, lower, host figure.
    Turn,
    /// Host, lower, host figure.
    Mordent,
    /// Korean vibration followed by a release slide.
    Sigimsae,
    /// Timed silence created by shortening the host.
    Ma,
}

impl BuiltinOrnament {
    /// All built-in families in registry order.
    pub const ALL: &'static [Self] = &[
        Self::Kampita,
        Self::Jaru,
        Self::Meend,
        Self::Murki,
        Self::Kan,
        Self::Trill,
        Self::Turn,
        Self::Mordent,
        Self::Sigimsae,
        Self::Ma,
    ];
}

impl OrnamentRealize for BuiltinOrnament {
    fn name(&self) -> &str {
        match self {
            Self::Kampita => "kampita",
            Self::Jaru => "jaru",
            Self::Meend => "meend",
            Self::Murki => "murki",
            Self::Kan => "kan",
            Self::Trill => "trill",
            Self::Turn => "turn",
            Self::Mordent => "mordent",
            Self::Sigimsae => "sigimsae",
            Self::Ma => "ma",
        }
    }

    fn realize(
        &self,
        host: &MidiEvent,
        params: &[(String, f64)],
        tuning: &TuningTable,
        ppq: u32,
    ) -> OrnamentGesture {
        match self {
            Self::Kampita => kampita(host, params, tuning, ppq),
            Self::Jaru => directed_glide(host, params, tuning, true),
            Self::Meend => directed_glide(host, params, tuning, false),
            Self::Murki => murki(host, params, tuning),
            Self::Kan => kan(host, params, tuning),
            Self::Trill => trill(host, params, tuning),
            Self::Turn => turn(host, params, tuning),
            Self::Mordent => mordent(host, params, tuning),
            Self::Sigimsae => sigimsae(host, params, tuning, ppq),
            Self::Ma => ma(host, params),
        }
    }
}

fn parameter(params: &[(String, f64)], name: &str, default: f64) -> f64 {
    params
        .iter()
        .rev()
        .find_map(|(key, value)| (key == name && value.is_finite()).then_some(*value))
        .unwrap_or(default)
}

fn relative_degree(host: &MidiEvent, tuning: &TuningTable) -> i32 {
    i32::from(host.pitch()) - i32::from(tuning.base_key)
}

fn degree_semitones(host: &MidiEvent, tuning: &TuningTable, depth: f64) -> f64 {
    let whole = depth.abs().floor() as i32;
    let fraction = depth.abs() - f64::from(whole);
    let origin = relative_degree(host, tuning);
    let direction = if depth.is_sign_negative() { -1 } else { 1 };
    let first = tuning.degree_to_cents(origin);
    let whole_cents = tuning.degree_to_cents(origin + direction * whole) - first;
    let next_cents = tuning.degree_to_cents(origin + direction * (whole + 1))
        - tuning.degree_to_cents(origin + direction * whole);
    (whole_cents + fraction * next_cents) / 100.0
}

fn shifted_pitch(host: &MidiEvent, tuning: &TuningTable, degrees: f64) -> u8 {
    let semitones = degree_semitones(host, tuning, degrees).round() as i32;
    (i32::from(host.pitch()) + semitones).clamp(0, 127) as u8
}

fn subnote(host: &MidiEvent, start: Ticks, duration: Ticks, pitch: u8) -> MidiEvent {
    MidiEvent::new(
        start.max(0),
        duration.max(1),
        pitch,
        host.velocity(),
        host.channel(),
    )
    .expect("ornament sub-notes retain valid host MIDI fields")
}

fn partitioned_notes(host: &MidiEvent, degrees: &[f64], tuning: &TuningTable) -> Vec<MidiEvent> {
    let count = Ticks::try_from(degrees.len()).unwrap_or(1).max(1);
    let span = host.duration_ticks().max(count);
    degrees
        .iter()
        .enumerate()
        .map(|(index, degrees)| {
            let index = Ticks::try_from(index).unwrap_or(0);
            let start = host.start_tick() + span * index / count;
            let end = host.start_tick() + span * (index + 1) / count;
            subnote(
                host,
                start,
                end - start,
                shifted_pitch(host, tuning, *degrees),
            )
        })
        .collect()
}

fn kampita(
    host: &MidiEvent,
    params: &[(String, f64)],
    tuning: &TuningTable,
    ppq: u32,
) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0);
    let rate = parameter(params, "rate", 5.0).abs().max(0.25);
    let bend_range = parameter(params, "bend_range", 2.0).abs().max(0.000_1) as f32;
    let duration = host.duration_ticks().max(1);
    // At 120 BPM there are `2 * ppq` ticks per second. Quarter-cycle
    // sampling lands exactly on both sinusoidal peaks.
    let quarter_cycles =
        ((duration as f64 * rate * 4.0 / (f64::from(ppq.max(1)) * 2.0)).round() as u32).max(4);
    let semitone_depth = degree_semitones(host, tuning, depth).abs();
    let mut bends = Vec::with_capacity(quarter_cycles as usize + 2);
    for index in 0..=quarter_cycles {
        let tick = host.start_tick() + duration * Ticks::from(index) / Ticks::from(quarter_cycles);
        let phase = f64::from(index) * TAU / 4.0;
        let semitones = phase.sin() * semitone_depth;
        bends.push(PitchBendEvent::from_semitones(
            tick,
            0,
            semitones as f32,
            bend_range,
            host.channel(),
        ));
    }
    bends.push(PitchBendEvent::neutral(
        Event::end_tick(host),
        host.channel(),
    ));
    OrnamentGesture {
        notes: vec![*host],
        bends,
    }
}

fn directed_glide(
    host: &MidiEvent,
    params: &[(String, f64)],
    tuning: &TuningTable,
    into_host: bool,
) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0);
    let steps = parameter(params, "steps", 12.0).round().clamp(2.0, 128.0) as u32;
    let bend_range = parameter(params, "bend_range", 2.0).abs().max(0.000_1) as f32;
    let offset = degree_semitones(host, tuning, depth) as f32;
    let (from, to) = if into_host {
        (-offset, 0.0)
    } else {
        (0.0, offset)
    };
    let mut bends = PitchBendEvent::glide(
        host.start_tick(),
        host.duration_ticks(),
        from,
        to,
        bend_range,
        steps,
        host.channel(),
    );
    bends.push(PitchBendEvent::neutral(
        Event::end_tick(host),
        host.channel(),
    ));
    OrnamentGesture {
        notes: vec![*host],
        bends,
    }
}

fn murki(host: &MidiEvent, params: &[(String, f64)], tuning: &TuningTable) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0).abs();
    OrnamentGesture {
        notes: partitioned_notes(host, &[-depth, depth, 0.0], tuning),
        bends: Vec::new(),
    }
}

fn kan(host: &MidiEvent, params: &[(String, f64)], tuning: &TuningTable) -> OrnamentGesture {
    let depth = parameter(params, "depth", -1.0);
    let grace_fraction = parameter(params, "fraction", 0.2).clamp(0.05, 0.5);
    let grace_duration = ((host.duration_ticks() as f64 * grace_fraction).round() as Ticks).max(1);
    let host_duration = host.duration_ticks().saturating_sub(grace_duration).max(1);
    OrnamentGesture {
        notes: vec![
            subnote(
                host,
                host.start_tick(),
                grace_duration,
                shifted_pitch(host, tuning, depth),
            ),
            subnote(
                host,
                host.start_tick() + grace_duration,
                host_duration,
                host.pitch(),
            ),
        ],
        bends: Vec::new(),
    }
}

fn trill(host: &MidiEvent, params: &[(String, f64)], tuning: &TuningTable) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0);
    let repeats = parameter(params, "repeats", 4.0).round().clamp(1.0, 32.0) as usize;
    let degrees = (0..repeats * 2)
        .map(|index| if index % 2 == 0 { 0.0 } else { depth })
        .collect::<Vec<_>>();
    OrnamentGesture {
        notes: partitioned_notes(host, &degrees, tuning),
        bends: Vec::new(),
    }
}

fn turn(host: &MidiEvent, params: &[(String, f64)], tuning: &TuningTable) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0).abs();
    OrnamentGesture {
        notes: partitioned_notes(host, &[depth, 0.0, -depth, 0.0], tuning),
        bends: Vec::new(),
    }
}

fn mordent(host: &MidiEvent, params: &[(String, f64)], tuning: &TuningTable) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0).abs();
    OrnamentGesture {
        notes: partitioned_notes(host, &[0.0, -depth, 0.0], tuning),
        bends: Vec::new(),
    }
}

fn sigimsae(
    host: &MidiEvent,
    params: &[(String, f64)],
    tuning: &TuningTable,
    ppq: u32,
) -> OrnamentGesture {
    let depth = parameter(params, "depth", 1.0);
    let release = parameter(params, "release", 1.0);
    let split = host.duration_ticks() * 2 / 3;
    let vibrato_host = Event::with_timing(host, host.start_tick(), split);
    let mut gesture = kampita(&vibrato_host, params, tuning, ppq);
    let release_host = Event::with_timing(
        host,
        host.start_tick() + split,
        host.duration_ticks() - split,
    );
    let slide = directed_glide(
        &release_host,
        &[
            ("depth".to_owned(), depth * release),
            (
                "bend_range".to_owned(),
                parameter(params, "bend_range", 2.0),
            ),
        ],
        tuning,
        false,
    );
    gesture.bends.extend(slide.bends);
    gesture.notes = vec![*host];
    gesture
}

fn ma(host: &MidiEvent, params: &[(String, f64)]) -> OrnamentGesture {
    let sounding = parameter(params, "sounding", 0.6).clamp(0.0, 1.0);
    let duration = ((host.duration_ticks() as f64 * sounding).round() as Ticks).max(1);
    OrnamentGesture {
        notes: vec![Event::with_timing(host, host.start_tick(), duration)],
        bends: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_core::ticks::QUARTER;

    fn host() -> MidiEvent {
        MidiEvent::new(0, QUARTER, 69, 100, 0).unwrap()
    }

    #[test]
    fn kampita_depth_uses_unequal_sruti_interval() {
        let tuning = TuningTable::sruti_22();
        let gesture = kampita(
            &host(),
            &[
                ("depth".to_owned(), 1.0),
                ("rate".to_owned(), 5.0),
                ("bend_range".to_owned(), 2.0),
            ],
            &tuning,
            480,
        );
        let expected = PitchBendEvent::from_semitones(0, 0, 0.902_25, 2.0, 0).value();
        let peak = gesture
            .bends
            .iter()
            .map(PitchBendEvent::value)
            .max()
            .unwrap();
        assert_eq!(peak, expected);
    }

    #[test]
    fn ma_inserts_silence_by_shortening_the_host() {
        let gesture = ma(&host(), &[("sounding".to_owned(), 0.5)]);
        assert_eq!(gesture.notes.len(), 1);
        assert_eq!(gesture.notes[0].duration_ticks(), QUARTER / 2);
    }

    #[test]
    fn subnote_families_partition_the_host_span() {
        let tuning = TuningTable::edo(12);
        for ornament in [
            BuiltinOrnament::Murki,
            BuiltinOrnament::Kan,
            BuiltinOrnament::Trill,
            BuiltinOrnament::Turn,
            BuiltinOrnament::Mordent,
        ] {
            let gesture = ornament.realize(&host(), &[], &tuning, 480);
            assert!(gesture.notes.len() >= 2, "{ornament:?}");
            assert_eq!(
                gesture.notes.last().map(Event::end_tick),
                Some(Event::end_tick(&host()))
            );
        }
    }

    #[test]
    fn every_builtin_family_realizes_a_nonempty_gesture() {
        let tuning = TuningTable::sruti_22();
        for ornament in BuiltinOrnament::ALL {
            let gesture = ornament.realize(&host(), &[], &tuning, 480);
            assert!(!gesture.is_empty(), "{ornament:?}");
        }
    }
}
