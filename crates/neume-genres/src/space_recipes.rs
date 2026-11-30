//! Named [`SpaceFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{Parameters, SpaceFeatures, SpatialDimensionality, SpatialEncoding};

fn base(name: &str) -> SpaceFeatures {
    SpaceFeatures {
        name: name.to_owned(),
        is_listener_centric: true,
        ..Default::default()
    }
}

/// All named space recipes, keyed by `name`.
pub static SPACE_RECIPES: LazyLock<HashMap<&'static str, SpaceFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert(
        "free",
        SpaceFeatures {
            name: "free".into(),
            ..Default::default()
        },
    );

    {
        let mut s = base("mono");
        s.dimensionality = SpatialDimensionality::Zero;
        s.encoding = SpatialEncoding::SingleChannel;
        s.channel_count = Some(1);
        m.insert("mono", s);
    }
    {
        let mut s = base("stereo");
        s.dimensionality = SpatialDimensionality::One;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(2);
        m.insert("stereo", s);
    }
    {
        let mut s = base("quadraphonic");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(4);
        m.insert("quadraphonic", s);
    }
    {
        let mut s = base("surround_5_1");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(6);
        m.insert("surround_5_1", s);
    }
    {
        let mut s = base("surround_7_1");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(8);
        m.insert("surround_7_1", s);
    }
    {
        let mut s = base("ambisonic_first_order");
        s.dimensionality = SpatialDimensionality::Three;
        s.encoding = SpatialEncoding::SphericalHarmonics;
        s.channel_count = Some(4);
        s.has_height = true;
        let mut params = Parameters::new();
        params.insert("order".into(), serde_json::json!(1));
        s.parameters = params;
        m.insert("ambisonic_first_order", s);
    }
    {
        let mut s = base("ambisonic_third_order");
        s.dimensionality = SpatialDimensionality::Three;
        s.encoding = SpatialEncoding::SphericalHarmonics;
        s.channel_count = Some(16);
        s.has_height = true;
        let mut params = Parameters::new();
        params.insert("order".into(), serde_json::json!(3));
        s.parameters = params;
        m.insert("ambisonic_third_order", s);
    }
    {
        let mut s = base("wavefield");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::Wavefield;
        s.has_distance_modeling = true;
        s.notes = "Wavefield synthesis (high-channel-count array).".into();
        m.insert("wavefield", s);
    }
    {
        let mut s = base("binaural");
        s.dimensionality = SpatialDimensionality::Three;
        s.encoding = SpatialEncoding::HrtfBinaural;
        s.channel_count = Some(2);
        s.has_height = true;
        m.insert("binaural", s);
    }
    {
        let mut s = base("trajectory_2d");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::ContinuousXy;
        s.has_motion = true;
        m.insert("trajectory_2d", s);
    }
    {
        let mut s = base("trajectory_3d");
        s.dimensionality = SpatialDimensionality::Three;
        s.encoding = SpatialEncoding::ContinuousXyz;
        s.has_motion = true;
        s.has_height = true;
        m.insert("trajectory_3d", s);
    }
    {
        let mut s = base("doppler_motion");
        s.dimensionality = SpatialDimensionality::Three;
        s.encoding = SpatialEncoding::ContinuousXyz;
        s.has_motion = true;
        s.has_doppler = true;
        s.has_distance_modeling = true;
        m.insert("doppler_motion", s);
    }
    {
        let mut s = base("fixed_zones");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.has_spatial_zones = true;
        m.insert("fixed_zones", s);
    }
    {
        // Long plate / spring reverb tail: dub.
        let mut s = base("dub_plate_reverb");
        s.dimensionality = SpatialDimensionality::One;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(2);
        let mut params = Parameters::new();
        params.insert("rt60_s".into(), serde_json::json!(2.5));
        params.insert(
            "style".into(),
            serde_json::Value::String("plate_spring".into()),
        );
        s.parameters = params;
        s.notes = "King Tubby / Lee Perry plate-spring tail; ~2.5s decay.".into();
        m.insert("dub_plate_reverb", s);
    }
    {
        // Cavernous stadium tail: shoegaze, dreampop, post-rock.
        let mut s = base("stadium_reverb");
        s.dimensionality = SpatialDimensionality::One;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(2);
        let mut params = Parameters::new();
        params.insert("rt60_s".into(), serde_json::json!(6.0));
        s.parameters = params;
        m.insert("stadium_reverb", s);
    }
    {
        // Gated reverb: 80s drum sound (Phil Collins / Hugh Padgham).
        let mut s = base("gated_reverb");
        s.dimensionality = SpatialDimensionality::One;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(2);
        let mut params = Parameters::new();
        params.insert("gate_ms".into(), serde_json::json!(200.0));
        s.parameters = params;
        m.insert("gated_reverb", s);
    }
    {
        // Bedroom-close, narrow stereo.
        let mut s = base("bedroom_close");
        s.dimensionality = SpatialDimensionality::One;
        s.encoding = SpatialEncoding::DiscreteChannels;
        s.channel_count = Some(2);
        let mut params = Parameters::new();
        params.insert("rt60_s".into(), serde_json::json!(0.3));
        s.parameters = params;
        m.insert("bedroom_close", s);
    }
    {
        // Vast ambient wash: long, diffuse.
        let mut s = base("vast_wash");
        s.dimensionality = SpatialDimensionality::Two;
        s.encoding = SpatialEncoding::ContinuousXy;
        s.has_motion = true;
        let mut params = Parameters::new();
        params.insert("rt60_s".into(), serde_json::json!(12.0));
        s.parameters = params;
        m.insert("vast_wash", s);
    }
    {
        // Dry narrow mono: lo-fi, early electronic.
        let mut s = base("narrow_dry_mono");
        s.dimensionality = SpatialDimensionality::Zero;
        s.encoding = SpatialEncoding::SingleChannel;
        s.channel_count = Some(1);
        m.insert("narrow_dry_mono", s);
    }

    m
});

/// Look up a space recipe by name.
pub fn space_recipe(name: &str) -> Option<&'static SpaceFeatures> {
    SPACE_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_recipes_registered_count() {
        // 14 original + 6 added genre-canonical reverbs / mono / wash.
        assert_eq!(SPACE_RECIPES.len(), 20);
    }

    #[test]
    fn dub_plate_reverb_carries_rt60_param() {
        let s = space_recipe("dub_plate_reverb").unwrap();
        assert!(s.parameters.contains_key("rt60_s"));
    }

    #[test]
    fn ambisonic_third_order_has_sixteen_channels_and_order_param() {
        let s = space_recipe("ambisonic_third_order").unwrap();
        assert_eq!(s.channel_count, Some(16));
        assert!(s.has_height);
        assert_eq!(
            s.parameters
                .get("order")
                .and_then(serde_json::Value::as_i64),
            Some(3)
        );
    }

    #[test]
    fn doppler_motion_carries_distance_modeling() {
        let s = space_recipe("doppler_motion").unwrap();
        assert!(s.has_doppler);
        assert!(s.has_motion);
        assert!(s.has_distance_modeling);
    }
}
