//! Serializable continuous-control signals.
//!
//! A [`SignalSpec`] is a closed data algebra whose denotation is a pure,
//! total function from score ticks to a floating-point value. Because the
//! expression is data rather than a closure, it can be persisted, compared,
//! migrated, and evaluated identically by live and offline runtimes.

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::ticks::gcd;
use crate::{Ease, Event, QueryPattern, TickRange, Ticks};

/// A voice attribute that a signal can sample through an evaluation context.
///
/// [`SignalSpec::sample`] evaluates a context-free `SampleOf` as zero.
/// Call [`SignalSpec::sample_with`] when voice data is available.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceField {
    /// MIDI pitch or the analogous tonal coordinate.
    Pitch,
    /// Note velocity or dynamic intensity.
    Velocity,
    /// Event duration in ticks.
    Duration,
    /// MIDI channel.
    Channel,
    /// An extension-defined field.
    Named(String),
}

/// One breakpoint in a piecewise signal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SegPoint {
    /// Absolute score tick of the breakpoint.
    pub at: Ticks,
    /// Signal value at the breakpoint.
    pub value: f64,
    /// Easing curve from this point to the following point.
    pub curve: Ease,
}

/// A closed, serializable algebra of continuous-control signals.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum SignalSpec {
    /// A constant value.
    Const(f64),
    /// A bipolar sine wave.
    Sine {
        /// Cycle length in ticks.
        period: Ticks,
        /// Phase offset in radians.
        phase: f64,
    },
    /// A bipolar rising sawtooth.
    Saw {
        /// Cycle length in ticks.
        period: Ticks,
    },
    /// A bipolar triangle wave.
    Tri {
        /// Cycle length in ticks.
        period: Ticks,
    },
    /// A bipolar pulse wave.
    Square {
        /// Cycle length in ticks.
        period: Ticks,
        /// Positive portion of the cycle, clamped to `0.0..=1.0`.
        duty: f64,
    },
    /// Deterministic random values held for fixed-width steps.
    RandHold {
        /// Stable random seed.
        seed: u64,
        /// Hold width in ticks.
        step: Ticks,
    },
    /// Deterministic, smoothly interpolated one-dimensional value noise.
    Perlin {
        /// Stable random seed.
        seed: u64,
        /// Noise-cell width in ticks.
        scale: Ticks,
    },
    /// A piecewise eased envelope.
    Segments(Vec<SegPoint>),
    /// Pointwise addition.
    Sum(Box<SignalSpec>, Box<SignalSpec>),
    /// Pointwise multiplication.
    Product(Box<SignalSpec>, Box<SignalSpec>),
    /// Scalar multiplication.
    Scale(f64, Box<SignalSpec>),
    /// Scalar offset.
    Offset(f64, Box<SignalSpec>),
    /// Clamp a signal to an inclusive value range.
    Clamp {
        /// Lower bound.
        lo: f64,
        /// Upper bound.
        hi: f64,
        /// Signal to clamp.
        signal: Box<SignalSpec>,
    },
    /// Read a voice field supplied by the evaluation context.
    SampleOf(VoiceField),
}

impl SignalSpec {
    /// Evaluate the signal at an absolute score tick.
    ///
    /// Context-free evaluation maps [`SignalSpec::SampleOf`] to zero. Use
    /// [`Self::sample_with`] to provide a voice-field resolver.
    #[must_use]
    pub fn sample(&self, tick: Ticks) -> f64 {
        self.sample_with(tick, |_, _| None)
    }

    /// Evaluate with access to voice-field data at the query tick.
    ///
    /// The resolver returns `None` when a field has no value at that tick;
    /// missing values are represented by zero, keeping the denotation total.
    #[must_use]
    pub fn sample_with<F>(&self, tick: Ticks, resolve: F) -> f64
    where
        F: Fn(&VoiceField, Ticks) -> Option<f64>,
    {
        self.sample_with_dyn(tick, &resolve)
    }

    /// Lift regularly spaced samples into the span-query calculus.
    ///
    /// Samples are aligned to global multiples of `step`, so adjacent or
    /// overlapping span queries agree at their boundaries. A periodic
    /// signal's sampled repeat interval includes both waveform and grid.
    #[must_use]
    pub fn to_query(&self, step: Ticks) -> QueryPattern<CcEvent> {
        let signal = self.clone();
        let step = positive_width(step);
        QueryPattern::from_query(
            move |range| {
                aligned_ticks(range, step)
                    .map(|tick| CcEvent::new(tick, signal.sample(tick)))
                    .collect()
            },
            common_period(self.period(), Some(step)),
        )
    }

    /// The exact cycle length when the expression is known to be periodic.
    #[must_use]
    pub fn period(&self) -> Option<Ticks> {
        match self {
            Self::Sine { period, .. }
            | Self::Saw { period }
            | Self::Tri { period }
            | Self::Square { period, .. } => Some(positive_width(*period)),
            Self::Sum(left, right) | Self::Product(left, right) => {
                common_period(left.period(), right.period())
            }
            Self::Scale(_, signal) | Self::Offset(_, signal) | Self::Clamp { signal, .. } => {
                signal.period()
            }
            Self::Const(_) => Some(1),
            Self::RandHold { .. } | Self::Perlin { .. } | Self::Segments(_) | Self::SampleOf(_) => {
                None
            }
        }
    }

    /// Return the authored value range for unipolar controls.
    ///
    /// Constants use the conventional normalized-control range `0.0..=1.0`.
    /// A `Segments` envelope uses the minimum and maximum of its authored
    /// points. Oscillators and composite signals use the conventional
    /// bipolar `-1.0..=1.0` range. Degenerate envelopes are bipolar.
    #[must_use]
    pub fn authored_range(&self) -> Option<(f64, f64)> {
        let points = match self {
            Self::Const(_) => return Some((0.0, 1.0)),
            Self::Segments(points) => points,
            _ => return None,
        };
        let mut values = points.iter().map(|point| point.value);
        let first = values.next()?;
        let (lo, hi) = values.fold((first, first), |(lo, hi), value| {
            (lo.min(value), hi.max(value))
        });
        (hi > lo).then_some((lo, hi))
    }

    fn sample_with_dyn(
        &self,
        tick: Ticks,
        resolve: &dyn Fn(&VoiceField, Ticks) -> Option<f64>,
    ) -> f64 {
        match self {
            Self::Const(value) => *value,
            Self::Sine { period, phase } => {
                let cycle = phase_at(tick, *period);
                (TAU * cycle + phase).sin()
            }
            Self::Saw { period } => 2.0 * phase_at(tick, *period) - 1.0,
            Self::Tri { period } => {
                let phase = phase_at(tick, *period);
                if phase < 0.5 {
                    4.0 * phase - 1.0
                } else {
                    3.0 - 4.0 * phase
                }
            }
            Self::Square { period, duty } => {
                if phase_at(tick, *period) < duty.clamp(0.0, 1.0) {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::RandHold { seed, step } => {
                let bucket = tick.div_euclid(positive_width(*step));
                stable_bipolar(*seed, bucket)
            }
            Self::Perlin { seed, scale } => {
                let scale = positive_width(*scale);
                let cell = tick.div_euclid(scale);
                let offset = tick.rem_euclid(scale) as f64 / scale as f64;
                let left = stable_bipolar(*seed, cell);
                let right = stable_bipolar(*seed, cell.saturating_add(1));
                let smooth = offset * offset * offset * (offset * (offset * 6.0 - 15.0) + 10.0);
                left + (right - left) * smooth
            }
            Self::Segments(points) => sample_segments(points, tick),
            Self::Sum(left, right) => {
                left.sample_with_dyn(tick, resolve) + right.sample_with_dyn(tick, resolve)
            }
            Self::Product(left, right) => {
                left.sample_with_dyn(tick, resolve) * right.sample_with_dyn(tick, resolve)
            }
            Self::Scale(amount, signal) => amount * signal.sample_with_dyn(tick, resolve),
            Self::Offset(amount, signal) => amount + signal.sample_with_dyn(tick, resolve),
            Self::Clamp { lo, hi, signal } => {
                let low = lo.min(*hi);
                let high = lo.max(*hi);
                signal.sample_with_dyn(tick, resolve).clamp(low, high)
            }
            Self::SampleOf(field) => resolve(field, tick).unwrap_or(0.0),
        }
    }
}

/// A sampled continuous-control value in a [`QueryPattern`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CcEvent {
    start_tick: Ticks,
    value: f64,
}

impl CcEvent {
    /// Construct a sample at an absolute score tick.
    #[must_use]
    pub const fn new(start_tick: Ticks, value: f64) -> Self {
        Self { start_tick, value }
    }

    /// Absolute score tick of the sample.
    #[must_use]
    pub const fn start_tick(self) -> Ticks {
        self.start_tick
    }

    /// Unquantized signal value.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.value
    }
}

impl Event for CcEvent {
    fn start_tick(&self) -> Ticks {
        self.start_tick
    }

    fn duration_ticks(&self) -> Ticks {
        0
    }

    fn shift(&self, ticks: Ticks) -> Self {
        Self::new(self.start_tick.saturating_add(ticks).max(0), self.value)
    }

    fn with_timing(&self, start_tick: Ticks, _duration_ticks: Ticks) -> Self {
        Self::new(start_tick.max(0), self.value)
    }

    fn event_sort_name() -> &'static str {
        "CcEvent"
    }
}

fn phase_at(tick: Ticks, period: Ticks) -> f64 {
    let period = positive_width(period);
    tick.rem_euclid(period) as f64 / period as f64
}

fn positive_width(width: Ticks) -> Ticks {
    width.checked_abs().unwrap_or(Ticks::MAX).max(1)
}

fn stable_bipolar(seed: u64, bucket: i64) -> f64 {
    let mut value = seed ^ (bucket as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value as f64 / u64::MAX as f64) * 2.0 - 1.0
}

fn sample_segments(points: &[SegPoint], tick: Ticks) -> f64 {
    let Some(first) = points.iter().min_by_key(|point| point.at) else {
        return 0.0;
    };
    let Some(last) = points.iter().max_by_key(|point| point.at) else {
        return first.value;
    };
    if tick <= first.at {
        return first.value;
    }
    if tick >= last.at {
        return last.value;
    }

    let left = points
        .iter()
        .filter(|point| point.at <= tick)
        .max_by_key(|point| point.at)
        .unwrap_or(first);
    let right = points
        .iter()
        .filter(|point| point.at > tick)
        .min_by_key(|point| point.at)
        .unwrap_or(last);
    let width = right.at.saturating_sub(left.at);
    if width <= 0 {
        return right.value;
    }
    let position = (tick - left.at) as f64 / width as f64;
    left.value + (right.value - left.value) * left.curve.apply(position)
}

fn aligned_ticks(range: TickRange, step: Ticks) -> impl Iterator<Item = Ticks> {
    let remainder = range.start.rem_euclid(step);
    let first = if remainder == 0 {
        range.start
    } else {
        range.start.saturating_add(step - remainder)
    };
    std::iter::successors((first < range.end).then_some(first), move |tick| {
        tick.checked_add(step).filter(|next| *next < range.end)
    })
}

fn common_period(left: Option<Ticks>, right: Option<Ticks>) -> Option<Ticks> {
    match (left, right) {
        (Some(left), Some(right)) => {
            let divisor = gcd(left, right);
            left.checked_div(divisor)?.checked_mul(right)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD: Ticks = 480;

    fn approx(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-10,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn periodic_waveforms_have_pinned_samples() {
        let sine = SignalSpec::Sine {
            period: PERIOD,
            phase: 0.0,
        };
        approx(sine.sample(0), 0.0);
        approx(sine.sample(PERIOD / 4), 1.0);
        approx(sine.sample(PERIOD / 2), 0.0);

        let saw = SignalSpec::Saw { period: PERIOD };
        approx(saw.sample(0), -1.0);
        approx(saw.sample(PERIOD / 2), 0.0);

        let tri = SignalSpec::Tri { period: PERIOD };
        approx(tri.sample(0), -1.0);
        approx(tri.sample(PERIOD / 4), 0.0);
        approx(tri.sample(PERIOD / 2), 1.0);

        let square = SignalSpec::Square {
            period: PERIOD,
            duty: 0.25,
        };
        approx(square.sample(0), 1.0);
        approx(square.sample(PERIOD / 4), -1.0);
    }

    #[test]
    fn random_signals_are_deterministic_and_random_access() {
        let held = SignalSpec::RandHold { seed: 19, step: 30 };
        assert_eq!(held.sample(0).to_bits(), held.sample(29).to_bits());
        assert_eq!(held.sample(30).to_bits(), held.sample(30).to_bits());
        assert_ne!(held.sample(0).to_bits(), held.sample(30).to_bits());
        assert_eq!(held.sample(-1).to_bits(), held.sample(-30).to_bits());

        let noise = SignalSpec::Perlin {
            seed: 23,
            scale: 100,
        };
        let first_render = (-250..=250)
            .step_by(5)
            .map(|tick| noise.sample(tick))
            .collect::<Vec<_>>();
        let second_render = (-250..=250)
            .step_by(5)
            .map(|tick| noise.sample(tick))
            .collect::<Vec<_>>();
        assert_eq!(first_render, second_render);
        assert!(noise.sample(50).is_finite());
    }

    #[test]
    fn segments_use_the_left_points_ease() {
        let signal = SignalSpec::Segments(vec![
            SegPoint {
                at: 0,
                value: 0.0,
                curve: Ease::EaseIn,
            },
            SegPoint {
                at: 100,
                value: 1.0,
                curve: Ease::Linear,
            },
            SegPoint {
                at: 200,
                value: 0.0,
                curve: Ease::Hold,
            },
        ]);
        approx(signal.sample(-1), 0.0);
        approx(signal.sample(50), Ease::EaseIn.apply(0.5));
        approx(signal.sample(150), 0.5);
        approx(signal.sample(250), 0.0);
        assert_eq!(signal.authored_range(), Some((0.0, 1.0)));
    }

    #[test]
    fn segments_match_tempo_ramp_interpolation() {
        // Signal envelopes and tempo ramps share this canonical carrier.
        // Pin the value-level behavior so the two uses cannot silently
        // diverge.
        for curve in [
            Ease::Hold,
            Ease::Linear,
            Ease::EaseIn,
            Ease::EaseOut,
            Ease::EaseInOut,
        ] {
            let start = 72.0;
            let end = 144.0;
            let signal = SignalSpec::Segments(vec![
                SegPoint {
                    at: 100,
                    value: start,
                    curve,
                },
                SegPoint {
                    at: 500,
                    value: end,
                    curve: Ease::Linear,
                },
            ]);
            for tick in (100..500).step_by(25) {
                let u = (tick - 100) as f64 / 400.0;
                let tempo_curve_value = start + (end - start) * curve.apply(u);
                approx(signal.sample(tick), tempo_curve_value);
            }
            // The authored endpoint wins exactly, including for a hold
            // segment whose open interval retains the left value.
            approx(signal.sample(500), end);
        }
    }

    #[test]
    fn pointwise_combinators_compose() {
        let sum = SignalSpec::Sum(
            Box::new(SignalSpec::Const(0.25)),
            Box::new(SignalSpec::Const(0.5)),
        );
        approx(sum.sample(99), 0.75);

        let product = SignalSpec::Product(
            Box::new(SignalSpec::Const(0.25)),
            Box::new(SignalSpec::Const(0.5)),
        );
        approx(product.sample(99), 0.125);

        let scale = SignalSpec::Scale(4.0, Box::new(product));
        approx(scale.sample(99), 0.5);

        let offset = SignalSpec::Offset(-1.0, Box::new(scale));
        approx(offset.sample(99), -0.5);

        let clamp = SignalSpec::Clamp {
            lo: -0.25,
            hi: 0.25,
            signal: Box::new(offset),
        };
        approx(clamp.sample(99), -0.25);
    }

    #[test]
    fn voice_fields_use_the_supplied_context() {
        let signal = SignalSpec::SampleOf(VoiceField::Velocity);
        approx(signal.sample(120), 0.0);
        approx(
            signal.sample_with(120, |field, tick| {
                (*field == VoiceField::Velocity && tick == 120).then_some(0.75)
            }),
            0.75,
        );
    }

    #[test]
    fn every_variant_round_trips_through_serde() {
        let signals = vec![
            SignalSpec::Const(0.25),
            SignalSpec::Sine {
                period: 480,
                phase: 0.1,
            },
            SignalSpec::Saw { period: 240 },
            SignalSpec::Tri { period: 360 },
            SignalSpec::Square {
                period: 120,
                duty: 0.3,
            },
            SignalSpec::RandHold { seed: 1, step: 30 },
            SignalSpec::Perlin { seed: 2, scale: 60 },
            SignalSpec::Segments(vec![SegPoint {
                at: 0,
                value: 1.0,
                curve: Ease::EaseOut,
            }]),
            SignalSpec::Sum(
                Box::new(SignalSpec::Const(1.0)),
                Box::new(SignalSpec::Const(2.0)),
            ),
            SignalSpec::Product(
                Box::new(SignalSpec::Const(2.0)),
                Box::new(SignalSpec::Const(3.0)),
            ),
            SignalSpec::Scale(2.0, Box::new(SignalSpec::Const(0.5))),
            SignalSpec::Offset(0.5, Box::new(SignalSpec::Const(0.25))),
            SignalSpec::Clamp {
                lo: -1.0,
                hi: 1.0,
                signal: Box::new(SignalSpec::Const(2.0)),
            },
            SignalSpec::SampleOf(VoiceField::Named("brightness".into())),
        ];
        for signal in signals {
            let encoded = serde_json::to_string(&signal).unwrap();
            let decoded: SignalSpec = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, signal);
        }
    }

    #[test]
    fn query_samples_are_globally_aligned_and_local() {
        let query = SignalSpec::Saw { period: 40 }.to_query(10);
        let whole = query.query(TickRange::new(-20, 31));
        let mut adjacent = query.query(TickRange::new(-20, 0));
        adjacent.extend(query.query(TickRange::new(0, 31)));
        assert_eq!(whole, adjacent);
        assert_eq!(
            whole.iter().map(Event::start_tick).collect::<Vec<_>>(),
            vec![-20, -10, 0, 10, 20, 30]
        );
    }

    #[test]
    fn sampled_repeat_interval_aligns_waveform_and_grid() {
        let query = SignalSpec::Saw { period: 5 }.to_query(3);
        assert_eq!(query.period(), Some(15));
        let first = query.query(TickRange::new(0, 15));
        let shifted = first.into_iter().map(|sample| sample.shift(15));
        assert!(query.query(TickRange::new(15, 30)).into_iter().eq(shifted));
    }

    #[test]
    fn scaled_signal_does_not_clamp_negative_samples_into_positive_arcs() {
        let query = SignalSpec::Const(0.5).to_query(2).slow(1, 2);
        let whole = query.query(TickRange::new(-6, 6));
        assert!(query.query(TickRange::new(-6, 0)).is_empty());
        assert_eq!(whole, query.query(TickRange::new(0, 6)));
        assert_eq!(whole.len(), 6);
    }
}
