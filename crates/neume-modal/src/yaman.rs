//! Bounded pedagogical Yaman model derived from the workspace tutorial.

use crate::{
    Cadence, CharacteristicGesture, DirectionalFramework, FrameworkError, MelodicDirection,
    MelodicPole, MelodicPosition, MelodicRoute, MovementKind, PoleFunction, RegisterBand,
    RouteMovement,
};

/// Sources already used by the workspace's researched Hindustani tutorial.
///
/// They support the limited pedagogical claims encoded here; they do not
/// confer cultural authority or certify a performance as idiomatic.
pub const YAMAN_SOURCES: &[(&str, &str)] = &[
    ("Darbar Yaman guide", "https://darbar.org/raga/yaman/"),
    (
        "The Raga Guide: Yaman",
        "https://music.arts.uci.edu/abauer/6.2/readings/Raga_Guide_Yaman.pdf",
    ),
    (
        "UCI Hindustani music outline",
        "https://music.arts.uci.edu/abauer/148_2018/readings/Outline_Hindustani_music.pdf",
    ),
    (
        "Bakan, Hindustani music chapter",
        "https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-world-music-traditions-transformations-Hindustani.pdf",
    ),
];

/// Construct the tutorial's explicitly approximate 22-step Yaman framework.
///
/// The carrier matches the existing `sruti_22` tutorial approximation:
/// `Sa=0, Re=4, Ga=7, Ma(tivra)=11, Pa=13, Dha=17, Ni=20`. Equal steps are a
/// software coordinate system, not a claim about one authoritative
/// intonation, gharana, performer, or complete raga grammar.
///
/// # Errors
///
/// Returns a framework error if the built-in declaration violates the same
/// public invariants applied to user-defined frameworks.
pub fn pedagogical_yaman() -> Result<DirectionalFramework<22>, FrameworkError> {
    DirectionalFramework::new(
        "tradition.hindustani.yaman.pedagogical",
        "sruti_22 equal-step coordinate approximation; not prescriptive intonation",
        [0, 4, 7, 11, 13, 17, 20],
        [0, 4, 7, 11, 13, 17, 20],
        vec![
            pole("Sa", 0, PoleFunction::Foundation),
            pole("Ga", 7, PoleFunction::Primary),
            pole("Ni", 20, PoleFunction::Secondary),
            pole("Pa", 13, PoleFunction::Pivot),
            pole("MaTivra", 11, PoleFunction::Boundary),
        ],
        vec![
            gesture("n.R.G", vec![6, 3], Some(MelodicDirection::Ascending)),
            gesture("n.R.S", vec![6, -4], None),
            gesture("P.G.R", vec![-6, -3], Some(MelodicDirection::Descending)),
        ],
        vec![
            RegisterBand {
                name: "mandra".into(),
                lowest: -1,
                highest: -1,
            },
            RegisterBand {
                name: "madhya".into(),
                lowest: 0,
                highest: 0,
            },
            RegisterBand {
                name: "madhya.to.tara".into(),
                lowest: 0,
                highest: 1,
            },
        ],
        vec![Cadence {
            name: "return.to.Sa".into(),
            final_pole: "Sa".into(),
            suffix_gesture: Some("n.R.S".into()),
        }],
    )
}

/// Construct the ADR/tutorial opening as high-level phrase movements.
///
/// Its representation preserves establishment, approach, dwell, directed
/// ascent, characteristic descent, register expansion, and cadence as
/// separate structure. It is a finite pedagogical route, not an alap, bandish,
/// pakad claim, or automatic style generator.
///
/// # Errors
///
/// Returns a route-construction error if a built-in movement is malformed.
pub fn pedagogical_yaman_opening() -> Result<MelodicRoute, FrameworkError> {
    MelodicRoute::new(
        "yaman.pedagogical.opening",
        vec![
            RouteMovement::new(
                "establish.Sa",
                MovementKind::Establish { pole: "Sa".into() },
                vec![p(0, 0)],
            )?
            .in_register("madhya"),
            RouteMovement::new(
                "approach.Ga.through.Re",
                MovementKind::Gesture {
                    gesture: "n.R.G".into(),
                },
                vec![p(20, -1), p(4, 0), p(7, 0)],
            )?,
            RouteMovement::new(
                "dwell.Ga",
                MovementKind::Dwell { pole: "Ga".into() },
                vec![p(7, 0), p(11, 0), p(7, 0)],
            )?
            .in_register("madhya"),
            RouteMovement::new(
                "ascend.through.MaTivra.Pa.Ni",
                MovementKind::Traverse {
                    direction: MelodicDirection::Ascending,
                },
                vec![p(11, 0), p(13, 0), p(20, 0)],
            )?
            .in_register("madhya.to.tara"),
            RouteMovement::new(
                "return.through.Pa.Ga.Re",
                MovementKind::Traverse {
                    direction: MelodicDirection::Descending,
                },
                vec![p(13, 0), p(7, 0), p(4, 0)],
            )?
            .in_register("madhya"),
            RouteMovement::new(
                "cadence.n.R.S",
                MovementKind::Cadence {
                    cadence: "return.to.Sa".into(),
                },
                vec![p(20, -1), p(4, 0), p(0, 0)],
            )?,
        ],
    )
}

fn pole(name: &str, degree: u32, function: PoleFunction) -> MelodicPole {
    MelodicPole {
        name: name.into(),
        degree,
        function,
    }
}

fn gesture(
    name: &str,
    intervals: Vec<i32>,
    direction: Option<MelodicDirection>,
) -> CharacteristicGesture {
    CharacteristicGesture {
        name: name.into(),
        intervals,
        direction,
    }
}

const fn p(degree: u32, register: i16) -> MelodicPosition {
    MelodicPosition::new(degree, register)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn researched_opening_is_structural_and_valid() {
        let framework = pedagogical_yaman().unwrap();
        let route = pedagogical_yaman_opening().unwrap();
        assert!(framework.diagnose(&route).is_empty());
        assert_eq!(route.movements.len(), 6);
        assert!(matches!(
            route.movements[1].kind,
            MovementKind::Gesture { .. }
        ));
        assert!(matches!(
            route.movements[5].kind,
            MovementKind::Cadence { .. }
        ));
    }

    #[test]
    fn legal_degrees_do_not_make_a_wrong_cadence_valid() {
        let framework = pedagogical_yaman().unwrap();
        let route = MelodicRoute::new(
            "scale.membership.is.not.enough",
            vec![
                RouteMovement::new(
                    "cadence",
                    MovementKind::Cadence {
                        cadence: "return.to.Sa".into(),
                    },
                    vec![p(13, 0), p(7, 0), p(4, 0)],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        assert_eq!(
            framework.diagnose(&route),
            vec![
                crate::RouteDiagnostic::CadenceDoesNotResolve {
                    movement: 0,
                    cadence: "return.to.Sa".into(),
                    final_pole: "Sa".into(),
                },
                crate::RouteDiagnostic::CadenceSuffixMismatch {
                    movement: 0,
                    cadence: "return.to.Sa".into(),
                    gesture: "n.R.S".into(),
                },
            ]
        );
    }
}
