//! Executable behavioral baselines for the generalized-music rewrite.
//!
//! These tests pin musical and scheduling invariants, not the current AST
//! layout or an obsolete spelling. When the prerelease language is replaced,
//! migrate the fixture source to the new canonical syntax and preserve the
//! assertions unless an architecture decision explicitly changes the musical
//! behavior.

use std::collections::BTreeSet;

use neume_core::HarmonicContext;
use neume_dsl::{CueBody, Schedule, parse, schedule, unparse};

fn compile_canonical(source: &str) -> Schedule {
    let program = parse(source).expect("baseline source must parse");
    let first = schedule(&program).expect("baseline source must schedule");

    let canonical = unparse(&program);
    let reparsed = parse(&canonical).expect("canonical source must reparse");
    let second = schedule(&reparsed).expect("canonical source must reschedule");
    assert_eq!(
        first, second,
        "canonical formatting must not alter scheduled behavior"
    );
    first
}

#[test]
fn tonal_field_keeps_every_realized_pitch_in_the_active_chord() {
    let rendered = compile_canonical(concat!(
        "@bars 4\n",
        "harmony 'changes' = Cmaj7 Dbmaj7 Dm7 G7\n",
        "instrument keys = synth :epiano\n",
        "voice guide on keys = pattern [\n",
        "    \"61\"\n",
        "    \"61\"\n",
        "    \"61\"\n",
        "    \"61\"\n",
        "] |> chord(:changes)\n",
    ));

    let field = &rendered.harmonies["changes"];
    let events = rendered.voices["guide"].events();
    assert_eq!(events.len(), 4, "one realized tone per harmonic region");
    assert!(
        events
            .iter()
            .all(|event| field.is_chord_tone(event.pitch(), event.start_tick())),
        "realization must respect the active harmonic field at every onset"
    );
    assert!(
        events
            .iter()
            .map(|event| event.pitch())
            .collect::<BTreeSet<_>>()
            .len()
            >= 3,
        "changing harmonic context must affect a repeated source pitch"
    );
}

#[test]
fn non_12_tet_modal_degrees_keep_the_tuning_and_directed_contour() {
    let rendered = compile_canonical(concat!(
        "@bars 2\n",
        "@root C4\n",
        "@scale :rast\n",
        "@tuning :maqam_24edo\n",
        "instrument lead = synth :pluck\n",
        "voice path on lead = pattern [\n",
        "    \"^1 ^3 ^5 ^8\"\n",
        "    \"^8 ^7 ^4 ^1\"\n",
        "]\n",
    ));

    assert_eq!(rendered.scale, "rast");
    assert_eq!(rendered.tuning.as_deref(), Some("maqam_24edo"));
    let pitches = rendered.voices["path"]
        .events()
        .iter()
        .map(|event| event.pitch())
        .collect::<Vec<_>>();
    assert_eq!(pitches.len(), 8);
    assert!(
        pitches[..4].windows(2).all(|pair| pair[0] < pair[1]),
        "the first phrase must ascend through the directed frame"
    );
    assert!(
        pitches[4..].windows(2).all(|pair| pair[0] > pair[1]),
        "the answer must descend through the directed frame"
    );
    assert_eq!(
        pitches[3],
        pitches[0] + 12,
        "degree eight remains the next-period form of degree one"
    );
    assert_eq!(
        pitches[7], pitches[0],
        "the directed phrase must return to its modal center"
    );
}

#[test]
fn cyclic_punctuation_and_interlocking_roles_preserve_their_relations() {
    let rendered = compile_canonical(concat!(
        "percussion colotomic = kit :default\n",
        "instrument pair = synth :fm_marimba\n",
        "let flower = bar(\"60 61 63 62 61 62 64 63\")\n",
        "voice boundary on colotomic = punctuation(:colotomy_gendhing)\n",
        "voices from flower using roles :kotekan_polos_sangsih\n",
        "    role :polos as left on pair\n",
        "    role :sangsih as right on pair\n",
    ));

    let bar_ticks = rendered.cycle.cycle_ticks();
    let boundary = rendered.voices["boundary"].events();
    assert!(
        boundary
            .iter()
            .filter(|event| event.start_tick() == 0)
            .count()
            >= 4,
        "the pointed cycle boundary must retain coincident hierarchy levels"
    );
    assert!(
        boundary.iter().all(|event| event.start_tick() < bar_ticks),
        "registered punctuation must fit the active cycle"
    );

    let left = rendered.voices["left"]
        .events()
        .iter()
        .map(|event| event.start_tick())
        .collect::<BTreeSet<_>>();
    let right = rendered.voices["right"]
        .events()
        .iter()
        .map(|event| event.start_tick())
        .collect::<BTreeSet<_>>();
    assert_eq!(left.len(), 4);
    assert_eq!(right.len(), 4);
    assert!(
        left.is_disjoint(&right),
        "complementary roles must not duplicate onset ownership"
    );
    assert_eq!(
        left.union(&right).copied().collect::<BTreeSet<_>>().len(),
        8,
        "the role union must reconstruct the complete eight-pulse figure"
    );
}

#[test]
fn live_solver_keeps_a_bounded_safe_commit_horizon_and_typed_cue() {
    let rendered = compile_canonical(concat!(
        "voice alto on synth = solve { slots 4 of '?'; where [all_different]; plan lex; seed 7 } live horizon 1 bar\n",
        "on cue 'darker': steer alto post(max_pitch(64))\n",
    ));

    let descriptor = rendered.live_solvers.get("alto").expect("live solver");
    assert_eq!(
        descriptor.commit_horizon(),
        rendered.cycle.cycle_ticks(),
        "one-bar source horizon must become one concrete cycle"
    );
    let CueBody::Solver(command) = &rendered.cues["darker"] else {
        panic!("live edit cue must remain a typed solver command");
    };
    assert_eq!(command.voice(), "alto");
    assert!(
        !command.edits().is_empty(),
        "the cue must carry its bounded solver edits"
    );

    let (_handle, horizon) = descriptor.spawn().expect("live solver starts");
    assert_eq!(
        horizon,
        rendered.cycle.cycle_ticks(),
        "the worker must expose the scheduled safe horizon unchanged"
    );
}
