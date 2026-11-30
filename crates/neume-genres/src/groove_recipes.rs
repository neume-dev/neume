//! Named [`GrooveFeatures`] inhabitations.
//!
//! Fifteen named groove
//! recipes covering free, strict-grid, swing/shuffle, push/laid-back,
//! vinyl drift, voice-specific pockets, rubato, and recorded
//! playback. Resolve by name via [`groove_recipe`] or iterate the
//! [`GROOVE_RECIPES`] table directly.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_core::ticks::Ticks;
use neume_features::{DeviationKind, GrooveDeterminism, GrooveFeatures};
use neume_pattern_transform::PatternTransformArg;

const MILLIS_PER_MINUTE: f64 = 60_000.0;
const SECONDS_PER_MINUTE: f64 = 60.0;

fn rounded_i32(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

fn rounded_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    value.round().min(f64::from(u32::MAX)) as u32
}

fn ticks_per_millisecond(bpm: f64, ppq: u32) -> f64 {
    if !bpm.is_finite() || bpm <= 0.0 || ppq == 0 {
        return 0.0;
    }
    bpm * f64::from(ppq) / MILLIS_PER_MINUTE
}

fn stable_seed(name: &str, transform_name: &str) -> u32 {
    // FNV-1a makes the stochastic recipes reproducible without relying on
    // `DefaultHasher`, whose output is deliberately unspecified.
    name.bytes()
        .chain(std::iter::once(b':'))
        .chain(transform_name.bytes())
        .fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
}

fn push_pull_args(offset_ticks: i32, ppq: u32, grid: Ticks) -> Vec<PatternTransformArg> {
    let grid = grid.max(1);
    let bar_ticks = i64::from(ppq.max(1)) * 4;
    let positions = bar_ticks.div_euclid(grid).max(1);
    let offsets = (0..positions)
        .map(|position| {
            PatternTransformArg::Tuple(vec![
                PatternTransformArg::UInt(position.min(i64::from(u32::MAX)) as u32),
                PatternTransformArg::Int(offset_ticks),
            ])
        })
        .collect();
    vec![
        PatternTransformArg::List(offsets),
        PatternTransformArg::Int(grid.min(i64::from(i32::MAX)) as i32),
    ]
}

/// Compile a descriptive groove recipe into existing registered transform calls.
///
/// Invocations always appear in the order `swing`, `push_pull`, `humanize`,
/// then `vinyl_drift`, omitting stages for which the recipe has no physical
/// parameter. Millisecond quantities use the active tempo and PPQ. Swing
/// ratios describe the first subdivision's share of a two-grid pair, so the
/// delayed subdivision moves by `(2 * ratio - 1) * grid` ticks.
///
/// Vinyl-drift depth is expressed as a fraction of the active grid, while its
/// period is converted from seconds to ticks. The zero in the middle argument
/// is the existing optional seed slot.
#[must_use]
pub fn groove_transform_chain(
    recipe: &GrooveFeatures,
    bpm: f64,
    ppq: u32,
    grid: Ticks,
) -> Vec<(String, Vec<PatternTransformArg>)> {
    let mut chain = Vec::with_capacity(4);
    let active_grid = grid.max(1);

    if recipe.has_swing
        && let Some(ratio) = recipe.swing_ratio
    {
        let offset = rounded_i32((ratio.clamp(0.0, 1.0) * 2.0 - 1.0) * active_grid as f64);
        chain.push((
            "swing".to_owned(),
            vec![
                PatternTransformArg::Int(offset),
                PatternTransformArg::Int(active_grid.min(i64::from(i32::MAX)) as i32),
            ],
        ));
    }

    if let Some(offset_ms) = recipe.offset_ms {
        let offset = rounded_i32(offset_ms * ticks_per_millisecond(bpm, ppq));
        chain.push((
            "push_pull".to_owned(),
            push_pull_args(offset, ppq, active_grid),
        ));
    }

    if let Some(jitter_ms) = recipe.jitter_stddev_ms {
        let timing = rounded_u32(jitter_ms.abs() * ticks_per_millisecond(bpm, ppq));
        chain.push((
            "humanize".to_owned(),
            vec![
                PatternTransformArg::UInt(timing),
                PatternTransformArg::UInt(0),
                PatternTransformArg::UInt(stable_seed(&recipe.name, "humanize")),
            ],
        ));
    }

    if let (Some(period_seconds), Some(depth)) =
        (recipe.drift_period_seconds, recipe.drift_depth_pct)
    {
        let period_ticks = rounded_u32(
            period_seconds.max(0.0) * bpm.max(0.0) * f64::from(ppq) / SECONDS_PER_MINUTE,
        );
        let amount = rounded_u32(active_grid as f64 * depth.abs());
        chain.push((
            "vinyl_drift".to_owned(),
            vec![
                PatternTransformArg::UInt(amount),
                PatternTransformArg::UInt(0),
                PatternTransformArg::UInt(period_ticks),
            ],
        ));
    }

    chain
}

fn build(
    name: &str,
    deviation_kind: DeviationKind,
    determinism: GrooveDeterminism,
    mut tweak: impl FnMut(&mut GrooveFeatures),
) -> GrooveFeatures {
    let mut g = GrooveFeatures {
        name: name.to_owned(),
        deviation_kind,
        determinism,
        ..Default::default()
    };
    tweak(&mut g);
    g
}

/// All named groove recipes, keyed by their `name` field.
pub static GROOVE_RECIPES: LazyLock<HashMap<&'static str, GrooveFeatures>> = LazyLock::new(|| {
    use DeviationKind::{
        CapturedMicroTiming, ContinuousTempoDrift, GaussianJitter, IrregularSubdivision,
        LowFreqTempoModulation, None as NoDeviation, UnevenSubdivision, UniformLag, UniformPush,
        VoiceSpecificJitter, VoiceSpecificLag,
    };
    use GrooveDeterminism::{Deterministic, Playback, Stochastic};

    let mut m = HashMap::new();
    m.insert(
        "free",
        GrooveFeatures {
            name: "free".into(),
            ..Default::default()
        },
    );
    m.insert(
        "strict_grid",
        build("strict_grid", NoDeviation, Deterministic, |_| {}),
    );
    m.insert(
        "swing",
        build("swing", UnevenSubdivision, Deterministic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.67);
        }),
    );
    m.insert(
        "shuffle",
        build("shuffle", UnevenSubdivision, Deterministic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.75);
        }),
    );
    m.insert(
        "humanised",
        build("humanised", GaussianJitter, Stochastic, |g| {
            g.jitter_stddev_ms = Some(8.0);
        }),
    );
    m.insert(
        "push",
        build("push", UniformPush, Deterministic, |g| {
            g.has_anticipation = true;
            g.offset_ms = Some(-10.0);
        }),
    );
    m.insert(
        "laid_back",
        build("laid_back", UniformLag, Deterministic, |g| {
            g.has_lag = true;
            g.offset_ms = Some(12.0);
        }),
    );
    m.insert(
        "behind_the_beat",
        build("behind_the_beat", UniformLag, Deterministic, |g| {
            g.has_lag = true;
            g.offset_ms = Some(30.0);
        }),
    );
    m.insert(
        "ahead_of_beat",
        build("ahead_of_beat", UniformPush, Deterministic, |g| {
            g.has_anticipation = true;
            g.offset_ms = Some(-25.0);
        }),
    );
    m.insert(
        "vinyl_drift",
        build("vinyl_drift", LowFreqTempoModulation, Stochastic, |g| {
            g.drift_period_seconds = Some(8.0);
            g.drift_depth_pct = Some(0.3);
        }),
    );
    m.insert(
        "romanian_schiopata",
        build(
            "romanian_schiopata",
            IrregularSubdivision,
            Deterministic,
            |_| {},
        ),
    );
    m.insert(
        "deep_house_pocket",
        build("deep_house_pocket", VoiceSpecificJitter, Stochastic, |_| {}),
    );
    m.insert(
        "hip_hop_pocket",
        build("hip_hop_pocket", VoiceSpecificLag, Stochastic, |g| {
            g.has_lag = true;
        }),
    );
    m.insert(
        "free_rubato",
        build("free_rubato", ContinuousTempoDrift, Deterministic, |_| {}),
    );
    m.insert(
        "recorded_groove",
        build("recorded_groove", CapturedMicroTiming, Playback, |_| {}),
    );
    // J Dilla / Slum Village wonky drunk-clock swing.
    m.insert(
        "dilla_swing",
        build("dilla_swing", VoiceSpecificLag, Stochastic, |g| {
            g.has_lag = true;
            g.has_swing = true;
            g.swing_ratio = Some(0.58);
        }),
    );
    // UK garage / 2-step swung sixteenth pocket.
    m.insert(
        "garage_swing",
        build("garage_swing", UnevenSubdivision, Deterministic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.62);
        }),
    );
    // Footwork: triplet-anchored shuffle.
    m.insert(
        "footwork_swing",
        build("footwork_swing", IrregularSubdivision, Deterministic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.66);
        }),
    );
    // Dub-techno tape-machine micro-drift behind the grid.
    m.insert(
        "dub_techno_drift",
        build(
            "dub_techno_drift",
            LowFreqTempoModulation,
            Stochastic,
            |g| {
                g.drift_period_seconds = Some(16.0);
                g.drift_depth_pct = Some(0.15);
                g.has_lag = true;
                g.offset_ms = Some(4.0);
            },
        ),
    );
    // Samba bateria swing: backbeat-anticipated micro-push.
    m.insert(
        "samba_swing",
        build("samba_swing", UnevenSubdivision, Stochastic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.6);
            g.jitter_stddev_ms = Some(6.0);
        }),
    );
    // Hip-hop boom-bap MPC swing.
    m.insert(
        "boom_bap_pocket",
        build("boom_bap_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.has_swing = true;
            g.swing_ratio = Some(0.58);
            g.jitter_stddev_ms = Some(5.0);
        }),
    );
    // Mbalax / sabar polyrhythmic micro-anticipation.
    m.insert(
        "mbalax_pocket",
        build("mbalax_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.has_anticipation = true;
            g.offset_ms = Some(-6.0);
        }),
    );
    // Half-time dnb feel: snare-on-3 with humanised hat layer.
    m.insert(
        "halftime_pocket",
        build("halftime_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.jitter_stddev_ms = Some(3.0);
        }),
    );
    m
});

/// Look up a groove recipe by name.
pub fn groove_recipe(name: &str) -> Option<&'static GrooveFeatures> {
    GROOVE_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dilla_swing_compiles_to_exact_sixteenth_offset() {
        let recipe = groove_recipe("dilla_swing").unwrap();

        assert_eq!(
            groove_transform_chain(recipe, 120.0, 480, 120),
            vec![(
                "swing".to_owned(),
                vec![PatternTransformArg::Int(19), PatternTransformArg::Int(120)],
            )]
        );
    }

    #[test]
    fn vinyl_drift_compiles_period_and_depth_into_tick_amplitude() {
        let recipe = groove_recipe("vinyl_drift").unwrap();
        let chain = groove_transform_chain(recipe, 120.0, 480, 120);

        assert_eq!(chain.len(), 1);
        assert_eq!(chain[0].0, "vinyl_drift");
        // Thirty percent of a 120-tick grid is a 36-tick amplitude. Eight
        // seconds at 120 BPM and 480 PPQ is a 7,680-tick period.
        assert_eq!(
            chain[0].1,
            [
                PatternTransformArg::UInt(36),
                PatternTransformArg::UInt(0),
                PatternTransformArg::UInt(7_680),
            ]
        );
    }

    #[test]
    fn combined_swing_and_lag_chain_has_deterministic_contents() {
        let recipe = GrooveFeatures {
            name: "swung_lag".to_owned(),
            deviation_kind: DeviationKind::VoiceSpecificLag,
            determinism: GrooveDeterminism::Deterministic,
            has_swing: true,
            swing_ratio: Some(0.625),
            has_lag: true,
            offset_ms: Some(12.5),
            ..Default::default()
        };

        assert_eq!(
            groove_transform_chain(&recipe, 120.0, 480, 120),
            vec![
                (
                    "swing".to_owned(),
                    vec![PatternTransformArg::Int(30), PatternTransformArg::Int(120)],
                ),
                (
                    "push_pull".to_owned(),
                    vec![
                        PatternTransformArg::List(
                            (0..16)
                                .map(|position| PatternTransformArg::Tuple(vec![
                                    PatternTransformArg::UInt(position),
                                    PatternTransformArg::Int(12),
                                ]))
                                .collect(),
                        ),
                        PatternTransformArg::Int(120),
                    ],
                ),
            ]
        );
    }

    #[test]
    fn all_physical_stages_follow_the_canonical_order() {
        let recipe = GrooveFeatures {
            name: "full_chain".to_owned(),
            deviation_kind: DeviationKind::VoiceSpecificJitter,
            determinism: GrooveDeterminism::Stochastic,
            has_swing: true,
            swing_ratio: Some(0.6),
            has_lag: true,
            offset_ms: Some(10.0),
            jitter_stddev_ms: Some(5.0),
            drift_period_seconds: Some(4.0),
            drift_depth_pct: Some(0.1),
            ..Default::default()
        };

        let names = groove_transform_chain(&recipe, 100.0, 480, 120)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        assert_eq!(names, ["swing", "push_pull", "humanize", "vinyl_drift"]);
    }

    #[test]
    fn invalid_clock_values_do_not_produce_unbounded_arguments() {
        let recipe = GrooveFeatures {
            name: "invalid_clock".to_owned(),
            jitter_stddev_ms: Some(8.0),
            offset_ms: Some(12.0),
            drift_period_seconds: Some(8.0),
            drift_depth_pct: Some(0.3),
            ..Default::default()
        };

        let chain = groove_transform_chain(&recipe, f64::NAN, 0, 0);
        assert_eq!(
            chain[0].1[0],
            PatternTransformArg::List(vec![
                PatternTransformArg::Tuple(vec![
                    PatternTransformArg::UInt(0),
                    PatternTransformArg::Int(0)
                ]),
                PatternTransformArg::Tuple(vec![
                    PatternTransformArg::UInt(1),
                    PatternTransformArg::Int(0)
                ]),
                PatternTransformArg::Tuple(vec![
                    PatternTransformArg::UInt(2),
                    PatternTransformArg::Int(0)
                ]),
                PatternTransformArg::Tuple(vec![
                    PatternTransformArg::UInt(3),
                    PatternTransformArg::Int(0)
                ]),
            ])
        );
        assert_eq!(chain[1].1[0], PatternTransformArg::UInt(0));
        assert_eq!(chain[2].1[0], PatternTransformArg::UInt(0));
    }

    #[test]
    fn groove_recipes_registered_count() {
        // 15 original + 8 new genre-specific pockets.
        assert_eq!(GROOVE_RECIPES.len(), 23);
    }

    #[test]
    fn dilla_swing_is_voice_specific_lagging() {
        let g = groove_recipe("dilla_swing").unwrap();
        assert!(g.is_voice_specific());
        assert!(g.has_lag);
    }

    #[test]
    fn swing_recipe_has_classic_jazz_ratio() {
        let g = groove_recipe("swing").unwrap();
        assert_eq!(g.swing_ratio, Some(0.67));
        assert!(g.has_swing);
    }

    #[test]
    fn vinyl_drift_carries_period_and_depth() {
        let g = groove_recipe("vinyl_drift").unwrap();
        assert!(g.has_low_freq_drift());
        assert_eq!(g.drift_period_seconds, Some(8.0));
        assert_eq!(g.drift_depth_pct, Some(0.3));
    }
}
