//! Named [`TimbreFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{SpectralStructure, SynthesisMethod, TimbreFeatures};

fn base(name: &str) -> TimbreFeatures {
    TimbreFeatures {
        name: name.to_owned(),
        ..TimbreFeatures::new()
    }
}

/// All named timbre recipes, keyed by `name`.
pub static TIMBRE_RECIPES: LazyLock<HashMap<&'static str, TimbreFeatures>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert(
        "free",
        TimbreFeatures {
            name: "free".into(),
            ..Default::default()
        },
    );

    {
        let mut t = base("spectral_template");
        t.synthesis_method = SynthesisMethod::Additive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.has_explicit_fundamental = true;
        t.has_explicit_partials = true;
        t.is_evolving = true;
        m.insert("spectral_template", t);
    }
    {
        let mut t = base("subtractive_synth");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        m.insert("subtractive_synth", t);
    }
    {
        let mut t = base("fm_synth");
        t.synthesis_method = SynthesisMethod::Fm;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_pitched = true;
        m.insert("fm_synth", t);
    }
    {
        let mut t = base("granular_cloud");
        t.synthesis_method = SynthesisMethod::Granular;
        t.spectral_structure = SpectralStructure::Spectromorphological;
        t.is_evolving = true;
        t.has_spatial_motion = true;
        m.insert("granular_cloud", t);
    }
    {
        let mut t = base("physical_string");
        t.synthesis_method = SynthesisMethod::PhysicalModelling;
        t.spectral_structure = SpectralStructure::HarmonicWithNoise;
        t.is_pitched = true;
        m.insert("physical_string", t);
    }
    {
        let mut t = base("wavetable");
        t.synthesis_method = SynthesisMethod::Wavetable;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_evolving = true;
        m.insert("wavetable", t);
    }
    {
        let mut t = base("sampled");
        t.synthesis_method = SynthesisMethod::Sampled;
        t.spectral_structure = SpectralStructure::Free;
        m.insert("sampled", t);
    }
    {
        let mut t = base("found_object");
        t.synthesis_method = SynthesisMethod::Concrete;
        t.spectral_structure = SpectralStructure::Free;
        t.is_pitched = false;
        t.is_evolving = true;
        m.insert("found_object", t);
    }
    {
        let mut t = base("vocal_formants");
        t.synthesis_method = SynthesisMethod::VocalFormant;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.has_explicit_fundamental = true;
        t.is_pitched = true;
        m.insert("vocal_formants", t);
    }
    {
        let mut t = base("percussion_class");
        t.synthesis_method = SynthesisMethod::PercussiveClass;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_pitched = false;
        t.is_percussive = true;
        t.has_envelope_release = false;
        m.insert("percussion_class", t);
    }
    {
        let mut t = base("spectromorphological");
        t.synthesis_method = SynthesisMethod::Spectromorphological;
        t.spectral_structure = SpectralStructure::Spectromorphological;
        t.is_evolving = true;
        t.has_spatial_motion = true;
        m.insert("spectromorphological", t);
    }
    {
        let mut t = base("hybrid");
        t.synthesis_method = SynthesisMethod::Hybrid;
        t.spectral_structure = SpectralStructure::Free;
        t.is_evolving = true;
        m.insert("hybrid", t);
    }

    m
});

/// Look up a timbre recipe by name.
pub fn timbre_recipe(name: &str) -> Option<&'static TimbreFeatures> {
    TIMBRE_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirteen_recipes_registered() {
        assert_eq!(TIMBRE_RECIPES.len(), 13);
    }

    #[test]
    fn percussion_class_drops_release_envelope() {
        let t = timbre_recipe("percussion_class").unwrap();
        assert!(!t.has_envelope_release);
        assert!(t.is_percussive);
        assert!(!t.is_pitched);
    }

    #[test]
    fn fm_synth_is_inharmonic_and_pitched() {
        let t = timbre_recipe("fm_synth").unwrap();
        assert_eq!(t.synthesis_method, SynthesisMethod::Fm);
        assert_eq!(t.spectral_structure, SpectralStructure::Inharmonic);
        assert!(t.is_pitched);
    }
}
