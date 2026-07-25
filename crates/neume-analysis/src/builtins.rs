//! Built-in feature analyzers.

#![allow(clippy::unnecessary_literal_bound)]

use neume_cat::instances::cyclic_tower2::CyclicTower2;
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::{CyclicTower, Gis};
use neume_core::{BAR, MidiEvent, Pattern, Ticks};
use neume_features::{Metric, MetricKind};

use crate::analyzer::{
    AnalysisCtx, AnalysisError, Analyzer, Axis, FeatureSpace, FeatureVec, Symmetry,
};

fn l1_metric() -> Metric {
    Metric {
        kind: MetricKind::L1,
        is_pseudometric: false,
    }
}

fn pitch_class_const<const N: u32>(pitch: u8) -> u32 {
    PitchClassN::<N>::new(u32::from(pitch)).value()
}

fn pitch_class(pitch: u8, edo: u32) -> u32 {
    match edo {
        12 => pitch_class_const::<12>(pitch),
        19 => pitch_class_const::<19>(pitch),
        22 => pitch_class_const::<22>(pitch),
        24 => pitch_class_const::<24>(pitch),
        31 => pitch_class_const::<31>(pitch),
        53 => pitch_class_const::<53>(pitch),
        _ => u32::from(pitch) % edo,
    }
}

fn directed_interval_const<const N: u32>(a: u8, b: u8) -> u32 {
    let a = PitchClassN::<N>::new(u32::from(a));
    let b = PitchClassN::<N>::new(u32::from(b));
    PitchClassN::<N>::interval(&a, &b).value()
}

fn directed_interval(a: u8, b: u8, edo: u32) -> u32 {
    match edo {
        12 => directed_interval_const::<12>(a, b),
        19 => directed_interval_const::<19>(a, b),
        22 => directed_interval_const::<22>(a, b),
        24 => directed_interval_const::<24>(a, b),
        31 => directed_interval_const::<31>(a, b),
        53 => directed_interval_const::<53>(a, b),
        _ => {
            let a = u32::from(a) % edo;
            let b = u32::from(b) % edo;
            (b + edo - a) % edo
        }
    }
}

/// EDO pitch-class occurrence histogram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcHistogram {
    edo: u32,
}

impl PcHistogram {
    /// Construct a pitch-class analyzer.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsupported carrier size.
    pub fn new(edo: u32) -> Result<Self, AnalysisError> {
        if edo == 0 {
            Err(AnalysisError::ZeroEdo)
        } else if edo > AnalysisCtx::MAX_EDO {
            Err(AnalysisError::EdoTooLarge {
                edo,
                max: AnalysisCtx::MAX_EDO,
            })
        } else {
            Ok(Self { edo })
        }
    }

    /// Configured pitch-class modulus.
    #[must_use]
    pub const fn edo(self) -> u32 {
        self.edo
    }
}

impl Analyzer for PcHistogram {
    fn name(&self) -> &str {
        "pc_histogram"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Pitch,
            dims: self.edo as usize,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeEquivariant { modulus: self.edo }],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let mut values = vec![0.0; self.edo as usize];
        for event in pattern.events() {
            values[pitch_class(event.pitch(), self.edo) as usize] += 1.0;
        }
        FeatureVec::new(self.name(), values)
    }
}

/// Construct an EDO pitch-class histogram analyzer.
pub fn pc_histogram(edo: u32) -> Result<PcHistogram, AnalysisError> {
    PcHistogram::new(edo)
}

/// Unordered interval-class vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IcVector {
    edo: u32,
}

impl IcVector {
    /// Construct an interval-class analyzer.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsupported carrier size.
    pub fn new(edo: u32) -> Result<Self, AnalysisError> {
        if edo == 0 {
            Err(AnalysisError::ZeroEdo)
        } else if edo > AnalysisCtx::MAX_EDO {
            Err(AnalysisError::EdoTooLarge {
                edo,
                max: AnalysisCtx::MAX_EDO,
            })
        } else {
            Ok(Self { edo })
        }
    }
}

impl Analyzer for IcVector {
    fn name(&self) -> &str {
        "ic_vector"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Pitch,
            dims: (self.edo / 2 + 1) as usize,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant, Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let mut values = vec![0.0; (self.edo / 2 + 1) as usize];
        for (index, left) in pattern.events().iter().enumerate() {
            for right in &pattern.events()[index + 1..] {
                let directed = directed_interval(left.pitch(), right.pitch(), self.edo);
                let interval_class = directed.min((self.edo - directed) % self.edo);
                values[interval_class as usize] += 1.0;
            }
        }
        FeatureVec::new(self.name(), values)
    }
}

/// Construct an EDO interval-class vector analyzer.
pub fn ic_vector(edo: u32) -> Result<IcVector, AnalysisError> {
    IcVector::new(edo)
}

/// Mean metric displacement of note onsets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Syncopation;

impl Analyzer for Syncopation {
    fn name(&self) -> &str {
        "syncopation"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Rhythm,
            dims: 1,
            metric: l1_metric(),
            symmetries: vec![Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, ctx: &AnalysisCtx) -> FeatureVec {
        if pattern.is_empty() {
            return FeatureVec::new(self.name(), vec![0.0]);
        }
        let Some(cycle) = ctx.meter.cycle_form(ctx.ppq) else {
            return FeatureVec::new(self.name(), vec![0.0]);
        };
        let total = pattern
            .events()
            .iter()
            .map(|event| {
                1.0 - metric_weight(event.start_tick(), &cycle, ctx.meter.subdivision_depth)
            })
            .sum::<f64>();
        FeatureVec::new(self.name(), vec![total / pattern.len() as f64])
    }
}

/// Construct the syncopation analyzer.
#[must_use]
pub const fn syncopation() -> Syncopation {
    Syncopation
}

/// Up, same, and down contour distribution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contour;

impl Analyzer for Contour {
    fn name(&self) -> &str {
        "contour"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Motif,
            dims: 3,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant, Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let mut values = vec![0.0; 3];
        for pair in pattern.events().windows(2) {
            let bin = match pair[1].pitch().cmp(&pair[0].pitch()) {
                std::cmp::Ordering::Greater => 0,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 2,
            };
            values[bin] += 1.0;
        }
        FeatureVec::new(self.name(), values)
    }
}

/// Construct the contour analyzer.
#[must_use]
pub const fn contour() -> Contour {
    Contour
}

/// Events per context-defined bar over the occupied pattern span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Density;

impl Analyzer for Density {
    fn name(&self) -> &str {
        "density"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Rhythm,
            dims: 1,
            metric: l1_metric(),
            symmetries: vec![Symmetry::ShiftInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, ctx: &AnalysisCtx) -> FeatureVec {
        let Some(bar_ticks) = ctx.meter.cycle_ticks(ctx.ppq) else {
            return FeatureVec::new(self.name(), vec![0.0]);
        };
        let Some(first_tick) = pattern.events().first().map(MidiEvent::start_tick) else {
            return FeatureVec::new(self.name(), vec![0.0]);
        };
        let normalized = pattern.shift(-first_tick);
        let value = if normalized.duration_ticks() <= 0 || bar_ticks <= 0 {
            0.0
        } else {
            normalized.density() * bar_ticks as f64 / BAR as f64
        };
        FeatureVec::new(self.name(), vec![value])
    }
}

/// Construct the density analyzer.
#[must_use]
pub const fn density() -> Density {
    Density
}

/// Mean absolute semitone motion between successive events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceLeadingSmoothness;

impl Analyzer for VoiceLeadingSmoothness {
    fn name(&self) -> &str {
        "voice_leading_smoothness"
    }

    fn space(&self) -> FeatureSpace {
        FeatureSpace {
            name: self.name().to_owned(),
            axis: Axis::Interaction,
            dims: 1,
            metric: l1_metric(),
            symmetries: vec![Symmetry::TransposeInvariant],
        }
    }

    fn analyze(&self, pattern: &Pattern<MidiEvent>, _ctx: &AnalysisCtx) -> FeatureVec {
        let intervals = pattern.events().windows(2).map(|pair| {
            f64::from((i16::from(pair[1].pitch()) - i16::from(pair[0].pitch())).unsigned_abs())
        });
        let count = pattern.len().saturating_sub(1);
        let value = if count == 0 {
            0.0
        } else {
            intervals.sum::<f64>() / count as f64
        };
        FeatureVec::new(self.name(), vec![value])
    }
}

/// Construct the voice-leading smoothness analyzer.
#[must_use]
pub const fn voice_leading_smoothness() -> VoiceLeadingSmoothness {
    VoiceLeadingSmoothness
}

fn metric_weight(tick: Ticks, cycle: &neume_core::CycleForm, depth: u8) -> f64 {
    let depth = depth.min(crate::analyzer::MeterSpec::MAX_SUBDIVISION_DEPTH);
    let cycle_ticks = cycle.cycle_ticks();
    let local = tick.rem_euclid(cycle_ticks);
    let pulse_ticks = cycle.pulse_ticks();
    let anchor_tick = Ticks::from(cycle.anchor()) * pulse_ticks;
    if local == anchor_tick {
        return 1.0;
    }
    if cycle.group_boundaries().contains(&local) {
        return 0.85;
    }

    let subdivisions = 1_u32 << depth;
    let quantum = (pulse_ticks / Ticks::from(subdivisions)).max(1);
    if local % quantum != 0 {
        return 0.0;
    }
    let cycle_slots = cycle.pulse_count().saturating_mul(subdivisions);
    let slot = u64::try_from(local / quantum).unwrap_or(0);
    match (cycle_slots, subdivisions) {
        (12, 4) => metric_weight_from_tower(&CyclicTower2::<12, 4>, slot, depth),
        (16, 4) => metric_weight_from_tower(&CyclicTower2::<16, 4>, slot, depth),
        (24, 4) => metric_weight_from_tower(&CyclicTower2::<24, 4>, slot, depth),
        (28, 4) => metric_weight_from_tower(&CyclicTower2::<28, 4>, slot, depth),
        (32, 4) => metric_weight_from_tower(&CyclicTower2::<32, 4>, slot, depth),
        _ => dynamic_metric_weight(slot, subdivisions, depth),
    }
}

fn metric_weight_from_tower<T: CyclicTower>(tower: &T, slot: u64, depth: u8) -> f64 {
    let within_pulse = tower.project(slot, 1);
    subdivision_weight(within_pulse, depth)
}

fn dynamic_metric_weight(slot: u64, subdivisions: u32, depth: u8) -> f64 {
    let within_pulse = (slot % u64::from(subdivisions)) as u32;
    subdivision_weight(within_pulse, depth)
}

fn subdivision_weight(within_pulse: u32, depth: u8) -> f64 {
    if within_pulse == 0 {
        return 0.65;
    }
    if depth == 0 {
        return 0.0;
    }
    let strength = within_pulse.trailing_zeros().min(u32::from(depth));
    0.15 + 0.35 * f64::from(strength) / f64::from(depth)
}

#[cfg(test)]
mod tests {
    use neume_core::{Meter, MeterSpec as CoreMeterSpec};

    use super::*;
    use crate::analyzer::MeterSpec;

    fn event(tick: Ticks, duration: Ticks, pitch: u8) -> MidiEvent {
        MidiEvent::new(tick, duration, pitch, 100, 0).unwrap()
    }

    fn triad() -> Pattern<MidiEvent> {
        Pattern::from_events(
            [event(0, 480, 60), event(480, 480, 64), event(960, 480, 67)],
            "triad",
        )
    }

    #[test]
    fn pc_histogram_pins_c_major_support() {
        let values = PcHistogram::new(12)
            .unwrap()
            .analyze(&triad(), &AnalysisCtx::standard())
            .values;
        assert!((values.iter().sum::<f64>() - 3.0).abs() < f64::EPSILON);
        for (pc, value) in values.iter().enumerate() {
            assert_eq!(*value > 0.0, [0, 4, 7].contains(&pc));
        }
    }

    #[test]
    fn interval_vector_is_transposition_invariant() {
        let analyzer = IcVector::new(12).unwrap();
        let context = AnalysisCtx::standard();
        assert_eq!(
            analyzer.analyze(&triad(), &context),
            analyzer.analyze(&triad().transpose(5), &context)
        );
    }

    #[test]
    fn syncopation_reads_the_context_meter() {
        let pattern = Pattern::from_events([event(1_440, 120, 60)], "meter-sensitive");
        let four = AnalysisCtx::new(
            480,
            12,
            MeterSpec::new(CoreMeterSpec::Simple(Meter::new(4, 4)), 2).unwrap(),
        )
        .unwrap();
        let three = AnalysisCtx::new(
            480,
            12,
            MeterSpec::new(CoreMeterSpec::Simple(Meter::new(3, 4)), 2).unwrap(),
        )
        .unwrap();
        assert_ne!(
            Syncopation.analyze(&pattern, &four),
            Syncopation.analyze(&pattern, &three)
        );
    }

    #[test]
    fn contour_counts_up_same_down() {
        let pattern = Pattern::from_events(
            [
                event(0, 120, 60),
                event(120, 120, 64),
                event(240, 120, 64),
                event(360, 120, 61),
            ],
            "contour",
        );
        assert_eq!(
            Contour.analyze(&pattern, &AnalysisCtx::standard()).values,
            vec![1.0, 1.0, 1.0]
        );
    }

    #[test]
    fn density_uses_context_bar_length_and_occupied_span() {
        let pattern = Pattern::from_events([event(960, 480, 60), event(1_440, 480, 62)], "density");
        let four = AnalysisCtx::standard();
        let three = AnalysisCtx::new(480, 12, MeterSpec::simple(3, 4, 2).unwrap()).unwrap();
        assert_eq!(Density.analyze(&pattern, &four).values, vec![4.0]);
        assert_eq!(Density.analyze(&pattern, &three).values, vec![3.0]);
        assert_eq!(
            Density.analyze(&pattern.shift(1_920), &four),
            Density.analyze(&pattern, &four)
        );
    }

    #[test]
    fn voice_leading_mean_absolute_interval_is_pinned() {
        assert_eq!(
            VoiceLeadingSmoothness
                .analyze(&triad(), &AnalysisCtx::standard())
                .values,
            vec![3.5]
        );
    }
}
