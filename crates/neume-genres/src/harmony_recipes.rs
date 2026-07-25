//! Named harmonic progression grammars.

use std::collections::HashMap;
use std::sync::LazyLock;

use neume_harmony::{
    ChordClass, FunctionalMove, MorLabel, PlrGenerator, Production, ProgressionGrammar, QualityId,
    StateId,
};

fn grammar(
    name: &str,
    states: Vec<ChordClass>,
    productions: Vec<(usize, usize, MorLabel, f64)>,
) -> ProgressionGrammar {
    ProgressionGrammar::new(
        name,
        states,
        productions
            .into_iter()
            .map(|(from, to, label, weight)| Production {
                from: StateId(from),
                to: StateId(to),
                label,
                weight,
            })
            .collect(),
        StateId(0),
    )
    .expect("bundled harmonic recipes are valid")
}

fn functional_tsd() -> ProgressionGrammar {
    grammar(
        "functional_tsd",
        vec![
            ChordClass::any("tonic"),
            ChordClass::any("subdominant"),
            ChordClass::any("dominant"),
        ],
        vec![
            (0, 1, MorLabel::Functional(FunctionalMove::Subdominant), 1.0),
            (0, 2, MorLabel::Functional(FunctionalMove::Dominant), 1.0),
            (1, 2, MorLabel::Functional(FunctionalMove::Dominant), 2.0),
            (2, 0, MorLabel::Functional(FunctionalMove::Tonic), 3.0),
            (2, 2, MorLabel::TritoneSubstitution, 0.5),
        ],
    )
}

fn ii_v_i() -> ProgressionGrammar {
    grammar(
        "ii_v_i",
        vec![
            ChordClass::quality("ii", QualityId::Minor7),
            ChordClass::quality("V", QualityId::Dominant7),
            ChordClass::quality("I", QualityId::Major7),
            ChordClass::quality("subV", QualityId::Dominant7),
        ],
        vec![
            (0, 1, MorLabel::Functional(FunctionalMove::Dominant), 1.0),
            (1, 2, MorLabel::Functional(FunctionalMove::Tonic), 3.0),
            (1, 3, MorLabel::TritoneSubstitution, 1.0),
            (
                3,
                2,
                MorLabel::Substitute {
                    semitones: -1,
                    quality: QualityId::Major7,
                },
                1.0,
            ),
            (
                2,
                0,
                MorLabel::Substitute {
                    semitones: 2,
                    quality: QualityId::Minor7,
                },
                1.0,
            ),
        ],
    )
}

fn twelve_bar_blues() -> ProgressionGrammar {
    let roots = [0_i8, 0, 0, 0, 5, 5, 0, 0, 7, 5, 0, 7];
    let states = (0..12)
        .map(|index| ChordClass::quality(format!("bar_{}", index + 1), QualityId::Dominant7))
        .collect::<Vec<_>>();
    let productions = roots
        .windows(2)
        .enumerate()
        .map(|(index, pair)| {
            (
                index,
                index + 1,
                MorLabel::Substitute {
                    semitones: pair[1] - pair[0],
                    quality: QualityId::Dominant7,
                },
                1.0,
            )
        })
        .chain(std::iter::once((
            11,
            0,
            MorLabel::Substitute {
                semitones: -7,
                quality: QualityId::Dominant7,
            },
            1.0,
        )))
        .collect();
    grammar("twelve_bar_blues", states, productions)
}

fn montuno() -> ProgressionGrammar {
    grammar(
        "montuno",
        vec![
            ChordClass::quality("I", QualityId::Minor7),
            ChordClass::quality("IV", QualityId::Minor7),
        ],
        vec![
            (0, 1, MorLabel::Transpose(5), 1.0),
            (1, 0, MorLabel::Transpose(-5), 1.0),
        ],
    )
}

fn plr_cycle() -> ProgressionGrammar {
    grammar(
        "plr_cycle",
        vec![
            ChordClass::quality("major", QualityId::Major),
            ChordClass::quality("minor", QualityId::Minor),
        ],
        vec![
            (0, 1, MorLabel::Plr(vec![PlrGenerator::P]), 1.0),
            (1, 0, MorLabel::Plr(vec![PlrGenerator::R]), 1.0),
        ],
    )
}

/// All named harmony-axis progression grammars.
pub static HARMONY_RECIPES: LazyLock<HashMap<&'static str, ProgressionGrammar>> =
    LazyLock::new(|| {
        HashMap::from([
            ("functional_tsd", functional_tsd()),
            ("ii_v_i", ii_v_i()),
            ("twelve_bar_blues", twelve_bar_blues()),
            ("montuno", montuno()),
            ("plr_cycle", plr_cycle()),
        ])
    });

/// Look up a bundled progression grammar by name.
#[must_use]
pub fn harmony_recipe(name: &str) -> Option<&'static ProgressionGrammar> {
    HARMONY_RECIPES.get(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_harmony::parse_chord_symbol;

    #[test]
    fn registry_contains_required_progressions() {
        for name in [
            "functional_tsd",
            "ii_v_i",
            "twelve_bar_blues",
            "montuno",
            "plr_cycle",
        ] {
            assert!(harmony_recipe(name).is_some(), "missing {name}");
        }
        assert_eq!(HARMONY_RECIPES.len(), 5);
    }

    #[test]
    fn recipe_walk_is_seeded_and_total() {
        let grammar = harmony_recipe("functional_tsd").unwrap();
        let timeline = grammar.walk(parse_chord_symbol("Cmaj7").unwrap(), 16, 42);
        assert_eq!(timeline.spans().len(), 16);
    }

    #[test]
    fn jazz_recipe_exposes_tritone_substitution_edge() {
        let grammar = harmony_recipe("ii_v_i").unwrap();
        assert!(
            grammar
                .productions()
                .iter()
                .any(|production| production.label == MorLabel::TritoneSubstitution)
        );
    }
}
