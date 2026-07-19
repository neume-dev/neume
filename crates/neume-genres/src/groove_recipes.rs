//! Named [`GrooveFeatures`] inhabitations.
//!
//! Fifteen named groove
//! recipes covering free, strict-grid, swing/shuffle, push/laid-back,
//! vinyl drift, voice-specific pockets, rubato, and recorded
//! playback. Resolve by name via [`groove_recipe`] or iterate the
//! [`GROOVE_RECIPES`] table directly.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{DeviationKind, GrooveDeterminism, GrooveFeatures};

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
            g.has_low_freq_drift = true;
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
        build("deep_house_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.is_voice_specific = true;
        }),
    );
    m.insert(
        "hip_hop_pocket",
        build("hip_hop_pocket", VoiceSpecificLag, Stochastic, |g| {
            g.is_voice_specific = true;
            g.has_lag = true;
        }),
    );
    m.insert(
        "free_rubato",
        build("free_rubato", ContinuousTempoDrift, Deterministic, |g| {
            g.is_rubato = true;
        }),
    );
    m.insert(
        "recorded_groove",
        build("recorded_groove", CapturedMicroTiming, Playback, |g| {
            g.is_captured_replay = true;
        }),
    );
    // J Dilla / Slum Village wonky drunk-clock swing.
    m.insert(
        "dilla_swing",
        build("dilla_swing", VoiceSpecificLag, Stochastic, |g| {
            g.is_voice_specific = true;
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
                g.has_low_freq_drift = true;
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
            g.is_voice_specific = true;
            g.has_swing = true;
            g.swing_ratio = Some(0.58);
            g.jitter_stddev_ms = Some(5.0);
        }),
    );
    // Mbalax / sabar polyrhythmic micro-anticipation.
    m.insert(
        "mbalax_pocket",
        build("mbalax_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.is_voice_specific = true;
            g.has_anticipation = true;
            g.offset_ms = Some(-6.0);
        }),
    );
    // Half-time dnb feel: snare-on-3 with humanised hat layer.
    m.insert(
        "halftime_pocket",
        build("halftime_pocket", VoiceSpecificJitter, Stochastic, |g| {
            g.is_voice_specific = true;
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
    fn groove_recipes_registered_count() {
        // 15 original + 8 new genre-specific pockets.
        assert_eq!(GROOVE_RECIPES.len(), 23);
    }

    #[test]
    fn dilla_swing_is_voice_specific_lagging() {
        let g = groove_recipe("dilla_swing").unwrap();
        assert!(g.is_voice_specific);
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
        assert_eq!(g.drift_period_seconds, Some(8.0));
        assert_eq!(g.drift_depth_pct, Some(0.3));
    }
}
