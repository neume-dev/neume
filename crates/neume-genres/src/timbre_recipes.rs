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
    {
        // Roland TR-808: subtractive analogue drum voices; sub kick.
        let mut t = base("tr_808");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_percussive = true;
        t.has_envelope_release = true;
        m.insert("tr_808", t);
    }
    {
        // Roland TR-909: analog/digital hybrid, the techno backbone.
        let mut t = base("tr_909");
        t.synthesis_method = SynthesisMethod::Hybrid;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_percussive = true;
        t.has_envelope_release = true;
        m.insert("tr_909", t);
    }
    {
        // Roland TR-606 / TR-707 era PCM kits used in early house / electro.
        let mut t = base("tr_606");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_percussive = true;
        m.insert("tr_606", t);
    }
    {
        // Roland TB-303 acid line: resonant low-pass squelch.
        let mut t = base("tb_303_acid");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("tb_303_acid", t);
    }
    {
        // Yamaha DX7 / FM-era brass-and-bell timbre.
        let mut t = base("dx7_fm");
        t.synthesis_method = SynthesisMethod::Fm;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("dx7_fm", t);
    }
    {
        // Mellotron tape-replay choir / strings; foundational hauntology timbre.
        let mut t = base("mellotron_tape");
        t.synthesis_method = SynthesisMethod::Sampled;
        t.spectral_structure = SpectralStructure::HarmonicWithNoise;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("mellotron_tape", t);
    }
    {
        // Roland Juno / Jupiter tape-saturated analogue pad (dub techno).
        let mut t = base("tape_saturated_pad");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("tape_saturated_pad", t);
    }
    {
        // Reese / Reese-bass: detuned saw pair; jungle / neurofunk staple.
        let mut t = base("reese_bass");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("reese_bass", t);
    }
    {
        // Supersaw (Roland JP-8000): seven detuned saws; trance / hardstyle.
        let mut t = base("supersaw");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        m.insert("supersaw", t);
    }
    {
        // Gqom-style hollow tunnel kick.
        let mut t = base("gqom_kick");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_percussive = true;
        m.insert("gqom_kick", t);
    }
    {
        // Amen-break chop: sampled breakbeat.
        let mut t = base("amen_break_chop");
        t.synthesis_method = SynthesisMethod::Sampled;
        t.spectral_structure = SpectralStructure::Free;
        t.is_percussive = true;
        m.insert("amen_break_chop", t);
    }
    {
        // Vinyl crackle / surface noise (vaporwave, lo-fi house).
        let mut t = base("vinyl_crackle");
        t.synthesis_method = SynthesisMethod::Sampled;
        t.spectral_structure = SpectralStructure::Free;
        t.is_evolving = true;
        m.insert("vinyl_crackle", t);
    }
    {
        // Kankyō ongaku / Hosono-Yoshimura field-and-synth pastoral.
        let mut t = base("kankyo_field");
        t.synthesis_method = SynthesisMethod::Hybrid;
        t.spectral_structure = SpectralStructure::Spectromorphological;
        t.is_evolving = true;
        t.has_spatial_motion = true;
        m.insert("kankyo_field", t);
    }
    {
        // Harmonizer choir: pitch-shifted vocal stacks (vaporwave, hauntology).
        let mut t = base("harmonizer_choir");
        t.synthesis_method = SynthesisMethod::VocalFormant;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.has_explicit_fundamental = true;
        t.is_pitched = true;
        m.insert("harmonizer_choir", t);
    }
    {
        // Distorted gabber / hardstyle kick: clipped + pitched.
        let mut t = base("gabber_kick");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Inharmonic;
        t.is_percussive = true;
        t.is_pitched = true;
        m.insert("gabber_kick", t);
    }
    {
        // Detroit-techno string-pad (Convertion / Inner City).
        let mut t = base("detroit_strings");
        t.synthesis_method = SynthesisMethod::Subtractive;
        t.spectral_structure = SpectralStructure::Harmonic;
        t.is_pitched = true;
        t.is_evolving = true;
        m.insert("detroit_strings", t);
    }
    {
        // SP-1200 12-bit grit (boom bap).
        let mut t = base("sp1200_lofi");
        t.synthesis_method = SynthesisMethod::Sampled;
        t.spectral_structure = SpectralStructure::Free;
        m.insert("sp1200_lofi", t);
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
    fn timbre_recipes_registered_count() {
        // 13 original + 17 new (drum machines, synth archetypes, dub /
        // hauntology / vaporwave / footwork-aligned palettes).
        assert_eq!(TIMBRE_RECIPES.len(), 30);
    }

    #[test]
    fn tb_303_acid_is_subtractive_pitched() {
        let t = timbre_recipe("tb_303_acid").unwrap();
        assert_eq!(t.synthesis_method, SynthesisMethod::Subtractive);
        assert!(t.is_pitched);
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
