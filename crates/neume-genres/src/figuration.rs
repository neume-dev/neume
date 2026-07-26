//! Named style data for the chord-relative figuration engine.
//!
//! The realization mechanism lives in `neume-transform`. This module supplies
//! walking, keyboard, comping, acid, deep-tech, and Afro-Cuban cells through
//! one data schema. The adapters consume the existing bass-cell and
//! bass-voicing registries instead of maintaining parallel copies.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_pattern_transform::figuration::{
    FigurationCell, FigurationStep, Flags, Selector, VelocityTier as FigurationVelocityTier,
};

use crate::bass_cells::{DEEPTECH_CELLS, DEEPTECH_SPARSE_CELLS, VelTier};
use crate::positions::{BASS_VOICING_PATTERNS, bass_voicing_cycle};

/// Canonical registry of named figuration cells.
pub static FIGURATION_CELLS: LazyLock<HashMap<&'static str, FigurationCell>> =
    LazyLock::new(|| {
        let mut cells = HashMap::new();
        cells.insert("walking_4", walking_four());
        cells.insert("alberti", alberti());
        cells.insert("charleston_comp", charleston_comp());
        cells.insert("acid_16", acid_sixteen());

        for (name, cell) in DEEPTECH_CELLS.iter() {
            let registry_name = deeptech_name(name);
            cells.insert(registry_name, adapt_deeptech(cell));
        }
        for (name, cell) in DEEPTECH_SPARSE_CELLS.iter() {
            let registry_name = deeptech_sparse_name(name);
            cells.insert(registry_name, adapt_deeptech(cell));
        }
        for name in BASS_VOICING_PATTERNS.keys().copied() {
            let registry_name = match name {
                "tumbao" => "tumbao",
                "tresillo" => "tresillo_bass",
                _ => name,
            };
            let cycle = bass_voicing_cycle(name, 16)
                .expect("built-in bass-voicing positions fit their declared grid");
            let steps = cycle
                .voices
                .into_iter()
                .map(|(position, semitones, velocity_delta)| {
                    FigurationStep::new(
                        position,
                        if semitones == 0 {
                            Selector::Root
                        } else {
                            Selector::Fixed(
                                i8::try_from(semitones)
                                    .expect("built-in voicing offsets fit the selector"),
                            )
                        },
                        FigurationVelocityTier::Main,
                    )
                    .with_velocity_delta(
                        i8::try_from(velocity_delta)
                            .expect("built-in voicing velocity deltas fit i8"),
                    )
                })
                .collect::<Vec<_>>();
            cells.insert(registry_name, FigurationCell::new(16, steps));
        }
        cells
    });

/// Look up a named figuration cell.
#[must_use]
pub fn figuration_cell(name: &str) -> Option<&'static FigurationCell> {
    FIGURATION_CELLS.get(name)
}

fn walking_four() -> FigurationCell {
    FigurationCell::new(
        16,
        vec![
            FigurationStep::new(0, Selector::Root, FigurationVelocityTier::Accent),
            FigurationStep::new(4, Selector::ChordTone(3), FigurationVelocityTier::Main),
            FigurationStep::new(8, Selector::ChordTone(5), FigurationVelocityTier::Main),
            FigurationStep::new(12, Selector::Approach(-1), FigurationVelocityTier::Ghost),
        ],
    )
}

fn alberti() -> FigurationCell {
    FigurationCell::new(
        16,
        [0, 2, 4, 6, 8, 10, 12, 14]
            .into_iter()
            .enumerate()
            .map(|(index, position)| {
                let selector = match index % 4 {
                    0 => Selector::Root,
                    1 | 3 => Selector::ChordTone(5),
                    _ => Selector::ChordTone(3),
                };
                FigurationStep::new(position, selector, FigurationVelocityTier::Main)
            })
            .collect::<Vec<_>>(),
    )
}

fn charleston_comp() -> FigurationCell {
    let mut steps = Vec::new();
    for position in [0, 6, 12] {
        for chord_tone in [3, 5, 7] {
            let tier = if position == 0 {
                FigurationVelocityTier::Accent
            } else {
                FigurationVelocityTier::Main
            };
            steps.push(FigurationStep::new(
                position,
                Selector::ChordTone(chord_tone),
                tier,
            ));
        }
    }
    FigurationCell::new(16, steps)
}

fn acid_sixteen() -> FigurationCell {
    FigurationCell::new(
        16,
        vec![
            FigurationStep::new(0, Selector::Root, FigurationVelocityTier::Accent)
                .with_flags(Flags::ACCENT),
            FigurationStep::new(2, Selector::Fixed(0), FigurationVelocityTier::Ghost),
            FigurationStep::new(3, Selector::Fixed(3), FigurationVelocityTier::Main)
                .with_flags(Flags::SLIDE),
            FigurationStep::new(6, Selector::Fixed(7), FigurationVelocityTier::Main),
            FigurationStep::new(8, Selector::Fixed(0), FigurationVelocityTier::Accent)
                .with_flags(Flags::ACCENT | Flags::OCT_UP),
            FigurationStep::new(10, Selector::Fixed(10), FigurationVelocityTier::Ghost),
            FigurationStep::new(11, Selector::Fixed(7), FigurationVelocityTier::Main)
                .with_flags(Flags::SLIDE),
            FigurationStep::new(14, Selector::Fixed(3), FigurationVelocityTier::Main),
        ],
    )
}

fn adapt_deeptech(cell: &[(i32, VelTier)]) -> FigurationCell {
    FigurationCell::new(
        16,
        cell.iter()
            .map(|(position, tier)| {
                FigurationStep::new(
                    *position,
                    Selector::Root,
                    match tier {
                        VelTier::Accent => FigurationVelocityTier::Accent,
                        VelTier::Main => FigurationVelocityTier::Main,
                        VelTier::Ghost => FigurationVelocityTier::Ghost,
                        VelTier::SubGhost => FigurationVelocityTier::SubGhost,
                    },
                )
            })
            .collect::<Vec<_>>(),
    )
}

fn deeptech_name(name: &str) -> &'static str {
    match name {
        "rolling" => "deeptech_rolling",
        "three_cell" => "deeptech_three_cell",
        "five_cell" => "deeptech_five_cell",
        "dotted" => "deeptech_dotted",
        "offbeat" => "deeptech_offbeat",
        _ => unreachable!("all standard deep-tech cells are exhaustively adapted"),
    }
}

fn deeptech_sparse_name(name: &str) -> &'static str {
    match name {
        "beats_1_3" => "deeptech_beats_1_3",
        "one_ghost" => "deeptech_one_ghost",
        "pickup" => "deeptech_pickup",
        "dotted_sparse" => "deeptech_dotted_sparse",
        "minimal" => "deeptech_minimal",
        _ => unreachable!("all sparse deep-tech cells are exhaustively adapted"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neume_core::ticks::{BAR, Meter};
    use neume_harmony::{HarmonicTimeline, parse_chord_symbol};
    use neume_pattern_transform::{
        PatternTransformArg, PatternTransformContext, VelMap, realize_cell,
    };
    use neume_stoch::SeedPath;

    use super::*;

    #[test]
    fn registry_contains_style_neutral_core_cells() {
        for name in ["walking_4", "alberti", "charleston_comp", "acid_16"] {
            assert!(figuration_cell(name).is_some(), "missing {name}");
        }
    }

    #[test]
    fn every_existing_deeptech_cell_has_an_adapter() {
        for name in DEEPTECH_CELLS.keys() {
            assert!(figuration_cell(deeptech_name(name)).is_some());
        }
        for name in DEEPTECH_SPARSE_CELLS.keys() {
            assert!(figuration_cell(deeptech_sparse_name(name)).is_some());
        }
    }

    #[test]
    fn tumbao_adapter_preserves_bar_two_fifth_and_velocity_delta() {
        let tumbao = figuration_cell("tumbao").unwrap();
        assert_eq!(tumbao.cycle_bars(), 2);
        assert!(tumbao.steps.iter().any(|step| {
            step.position == 30 && step.selector == Selector::Fixed(7) && step.velocity_delta == -6
        }));
    }

    #[test]
    fn tumbao_realization_sounds_the_bar_two_fifth_with_velocity_delta() {
        let harmony =
            HarmonicTimeline::from_chords("c", vec![parse_chord_symbol("C7").unwrap()], 2 * BAR)
                .unwrap();
        let context = PatternTransformContext {
            span: 2 * BAR,
            cycle: Meter::standard().to_cycle(),
            ppq: 480,
            channel: 1,
            voice_name: "bass".to_owned(),
            seed_path: SeedPath::root(0),
            seed_occurrence: 0,
            seed_override: None,
            harmonic_context: Some(Arc::new(harmony)),
        };
        let realized = realize_cell(
            figuration_cell("tumbao").unwrap(),
            context
                .harmonic_context
                .as_ref()
                .map(|harmony| harmony.as_ref() as &dyn neume_core::HarmonicContext),
            (36, 60),
            &VelMap::default(),
            2,
            &context,
        )
        .unwrap();
        let target_tick = BAR + 14 * BAR / 16;
        let fifth = realized
            .events()
            .iter()
            .find(|event| event.start_tick() == target_tick)
            .unwrap();
        assert_eq!(fifth.pitch() % 12, 7);
        assert_eq!(fifth.velocity(), 94);
    }

    #[test]
    fn cell_packing_keeps_adapter_data_lossless() {
        let tumbao = figuration_cell("tumbao").unwrap();
        let packed = tumbao.transform_arguments();
        assert_eq!(packed.len(), 2);
        let PatternTransformArg::List(steps) = &packed[1] else {
            panic!("packed cell steps must be a list");
        };
        assert_eq!(steps.len(), tumbao.steps.len());
    }
}
