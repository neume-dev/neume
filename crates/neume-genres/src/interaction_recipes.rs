//! Named [`InteractionFeatures`] inhabitations.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_features::{
    Coincidence, InteractionFeatures, Parameters, PeriodRelation, PitchAlignment, RoleAsymmetry,
};

fn build(
    name: &str,
    coincidence: Coincidence,
    pitch_alignment: PitchAlignment,
    period_relation: PeriodRelation,
    role_asymmetry: RoleAsymmetry,
    mut tweak: impl FnMut(&mut InteractionFeatures),
) -> InteractionFeatures {
    let mut i = InteractionFeatures {
        name: name.to_owned(),
        coincidence,
        pitch_alignment,
        period_relation,
        role_asymmetry,
        ..Default::default()
    };
    tweak(&mut i);
    i
}

/// All named interaction recipes.
pub static INTERACTION_RECIPES: LazyLock<HashMap<&'static str, InteractionFeatures>> =
    LazyLock::new(|| {
        use Coincidence as C;
        use PeriodRelation as P;
        use PitchAlignment as A;
        use RoleAsymmetry as R;

        let mut m = HashMap::new();
        m.insert(
            "free",
            InteractionFeatures {
                name: "free".into(),
                ..Default::default()
            },
        );
        m.insert(
            "unison_doubling",
            build(
                "unison_doubling",
                C::Full,
                A::Unison,
                P::InPhase,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "parallel_motion",
            build(
                "parallel_motion",
                C::Full,
                A::Parallel,
                P::InPhase,
                R::Symmetric,
                |i| {
                    i.interval_semitones = Some(7);
                },
            ),
        );
        m.insert(
            "contrary_motion",
            build(
                "contrary_motion",
                C::Full,
                A::Contrary,
                P::InPhase,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "oblique_motion",
            build(
                "oblique_motion",
                C::Partial,
                A::Oblique,
                P::InPhase,
                R::LeadFollow,
                |_| {},
            ),
        );
        m.insert(
            "similar_motion",
            build(
                "similar_motion",
                C::Full,
                A::Similar,
                P::InPhase,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "imitation",
            build(
                "imitation",
                C::Partial,
                A::ExactImitation,
                P::Delayed,
                R::LeadFollow,
                |i| {
                    i.is_imitative = true;
                    i.delay_beats = Some(4.0);
                },
            ),
        );
        m.insert(
            "heterophony",
            build(
                "heterophony",
                C::Loose,
                A::OrnamentedVariant,
                P::InPhase,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "hocket",
            build(
                "hocket",
                C::None,
                A::Complementary,
                P::Interlocking,
                R::Symmetric,
                |i| {
                    i.is_interlocked = true;
                },
            ),
        );
        m.insert(
            "voice_leading",
            build(
                "voice_leading",
                C::Full,
                A::MinimalDisplacement,
                P::InPhase,
                R::Symmetric,
                |i| {
                    i.has_voice_leading_constraints = true;
                    let mut p = Parameters::new();
                    p.insert("metric".into(), serde_json::json!("l2"));
                    i.parameters = p;
                },
            ),
        );
        m.insert(
            "sustained_under_pulse",
            build(
                "sustained_under_pulse",
                C::Partial,
                A::DroneUnderMelody,
                P::DifferentPeriods,
                R::LeadFollow,
                |i| {
                    i.has_register_separation = true;
                },
            ),
        );
        m.insert(
            "dodge_pulse",
            build(
                "dodge_pulse",
                C::Minimal,
                A::LowRegisterSeparation,
                P::Syncopated,
                R::Symmetric,
                |i| {
                    i.has_register_separation = true;
                },
            ),
        );
        m.insert(
            "pocket_layer",
            build(
                "pocket_layer",
                C::Loose,
                A::RegisterOverlap,
                P::DifferentPeriods,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "syncopated_layer",
            build(
                "syncopated_layer",
                C::Partial,
                A::ComplementaryAccents,
                P::InPhase,
                R::Symmetric,
                |_| {},
            ),
        );
        m.insert(
            "kotekan_polos_sangsih",
            build(
                "kotekan_polos_sangsih",
                C::None,
                A::Interlocking,
                P::PhaseShifted,
                R::LeadFollow,
                |i| {
                    i.is_interlocked = true;
                },
            ),
        );
        m.insert(
            "talking_drum",
            build(
                "talking_drum",
                C::Loose,
                A::SpeechProsody,
                P::Varied,
                R::LeadFollow,
                |_| {},
            ),
        );
        // Call-and-response / antiphony (gospel, West-African, jeli).
        m.insert(
            "call_response",
            build(
                "call_response",
                C::None,
                A::Complementary,
                P::Delayed,
                R::LeadFollow,
                |i| {
                    i.is_imitative = false;
                    i.delay_beats = Some(2.0);
                },
            ),
        );
        // Dub mix: send-and-mute conversation between the riddim and FX channels.
        m.insert(
            "dub_send_mute",
            build(
                "dub_send_mute",
                C::Minimal,
                A::LowRegisterSeparation,
                P::Syncopated,
                R::LeadFollow,
                |i| {
                    i.has_register_separation = true;
                },
            ),
        );
        // Sidechain pump (house / techno bass under kick).
        m.insert(
            "sidechain_under_kick",
            build(
                "sidechain_under_kick",
                C::Partial,
                A::LowRegisterSeparation,
                P::InPhase,
                R::LeadFollow,
                |i| {
                    i.has_register_separation = true;
                },
            ),
        );
        // Bass / sub-conversation in dnb (Reese vs. sub).
        m.insert(
            "bass_dialog",
            build(
                "bass_dialog",
                C::Partial,
                A::ComplementaryAccents,
                P::Syncopated,
                R::Symmetric,
                |_| {},
            ),
        );
        // Drone-against-figure (Hindustani / minimalism / drone).
        m.insert(
            "drone_figure",
            build(
                "drone_figure",
                C::Partial,
                A::DroneUnderMelody,
                P::DifferentPeriods,
                R::LeadFollow,
                |i| {
                    i.has_register_separation = true;
                },
            ),
        );
        // Polos / sangsih kotekan empat variant for kebyar.
        m.insert(
            "kotekan_empat",
            build(
                "kotekan_empat",
                C::None,
                A::Interlocking,
                P::PhaseShifted,
                R::LeadFollow,
                |i| {
                    i.is_interlocked = true;
                },
            ),
        );
        m
    });

/// Look up an interaction recipe by name.
pub fn interaction_recipe(name: &str) -> Option<&'static InteractionFeatures> {
    INTERACTION_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interaction_recipes_registered_count() {
        // 16 original + 6 new (call-response, dub send-mute, sidechain
        // under kick, bass dialog, drone-figure, kotekan empat).
        assert_eq!(INTERACTION_RECIPES.len(), 22);
    }

    #[test]
    fn call_response_is_lead_follow_complementary() {
        let i = interaction_recipe("call_response").unwrap();
        assert_eq!(i.role_asymmetry, RoleAsymmetry::LeadFollow);
        assert_eq!(i.pitch_alignment, PitchAlignment::Complementary);
    }

    #[test]
    fn imitation_is_lead_follow_with_four_beat_delay() {
        let i = interaction_recipe("imitation").unwrap();
        assert_eq!(i.role_asymmetry, RoleAsymmetry::LeadFollow);
        assert!(i.is_imitative);
        assert_eq!(i.delay_beats, Some(4.0));
    }

    #[test]
    fn hocket_is_interlocked_complementary() {
        let i = interaction_recipe("hocket").unwrap();
        assert!(i.is_interlocked);
        assert_eq!(i.coincidence, Coincidence::None);
        assert_eq!(i.pitch_alignment, PitchAlignment::Complementary);
    }
}
