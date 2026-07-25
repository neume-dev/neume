# 3. Put the Interlock Around a Core

Time budget: about thirty-five minutes.

You will add a separate, slower core voice beside the two complementary role streams. This corrects one common analytical mistake while exposing the next modeling challenge: the current role scheme does not derive its pitches from that core.

## The core is not the interlock

Vitale's [article on gong kebyar kotekan in the American Gamelan Institute's *Balungan*](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf) warns that beginning listeners can mistake the prominent fast figuration for a piece's basis. In the repertoire he analyzes, kotekan is generally a detailed elaboration around a slower core melody, meeting it at important points and moving around it elsewhere.

The [ISBI study](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787) similarly says polos and sangsih are guided by the path of the pokok or bantang gending and that tonal material is obtained from the main melody. These sources differ in analytical vocabulary and scope, but both reject an isolated speed pattern as a sufficient model.

This chapter therefore gives the core its own voice.

## Write the canonical program

Canonical file: [`examples/book/balinese/03-core-and-interlock.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/03-core-and-interlock.neu)

```neume
{{#include ../../../../examples/book/balinese/03-core-and-interlock.neu}}
```

Validate and schedule it:

```text
cargo run -p neume-cli -- parse examples/book/balinese/03-core-and-interlock.neu
```

The four-event core moves at half the event density of the eight-event elaboration. The two role voices divide the elaboration into complementary phases exactly as in chapter 1.

## What improved

The program no longer implies that the fast figure is the only musical layer. The lower-register `core_melody` is independently visible, audible, routable, and inspectable. The source also distinguishes `core` from `elaboration` before role extraction.

This makes a useful three-layer diagram:

| Layer | Source | Transformation |
| --- | --- | --- |
| Core | four MIDI events | none |
| Polos study | eight-event elaboration | even phase selection |
| Sangsih study | same elaboration | odd phase selection |

The two role outputs reconstruct their own source. They do not reconstruct the core.

## What remains false if overstated

The elaboration was typed independently. Neume did not derive it from `core`. No constraint makes its important points meet the core, no pitch operation implements ngempat or neluin, and no phrase rule responds to the path of a bantang gending. Calling the result “core-derived kotekan” would therefore be inaccurate.

The pitches are twelve-tone equal-tempered MIDI values. They do not model a specific Balinese ensemble's tuning. The separate channels do not model pengumbang and pengisep pairs or their acoustic beating. The synth envelope does not model one-hand striking and other-hand damping on gangsa. The fixed 132 BPM does not model kebyar's dynamic tempo changes. The program has no reong, kendang, gong structure, shared attacks, dynamics, or authenticated compositional context.

These omissions are why the title says “study.”

## A path to a stronger abstraction

The next implementation should not delete `role` and write two finished patterns. It should wire additional abstractions around the existing role extraction. A plausible design would:

1. accept a named and sourced core melody;
2. derive a legal pitch field or candidate elaboration from that core;
3. choose a documented pattern vocabulary with explicit regional and repertorial scope;
4. assign complementary onsets through a `RoleScheme`;
5. support shared attacks where the vocabulary calls for them;
6. attach instrument range, tuning-pair, and damping information;
7. check convergence at structurally important points;
8. retain provenance so a user can inspect every decision.

The current scheduler already solves part of step 4. Preserving it keeps the future design modular and testable.

The [ISBI paper's method and results](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787) also suggest that a robust model cannot be inferred from labels alone. The authors use observation, repeated listening, participation, interviews with performers and scholars, and analysis of recorded compositions. Software design for the stronger abstraction should likewise involve practitioners and authenticated examples.

## Keep the Indonesian traditions distinct

You may notice that Vitale describes a low-to-high layered structure and uses the analytical word “colotomic” in discussing Balinese music. That broad analytical resemblance does not authorize importing Neume's `colotomy_gendhing` registry, which is explicitly a Javanese gendhing scaffold. Nor does the existence of tempo-density relationships authorize applying Neume's Javanese-named `irama` lens to label this Balinese exercise.

In this tutorial:

- the core and elaboration are separate sources;
- polos and sangsih are named complementary roles;
- no Javanese gendhing, gongan, laya, or irama claim is made.

The distinction protects both tutorials from becoming a generic Southeast Asian percussion model.

## Completion exercise

Listen in four passes:

1. core only;
2. polos study only;
3. sangsih study only;
4. all three voices.

Write down which relationships the source guarantees and which you merely hear because of the chosen pitches. The guaranteed relationships are phase membership, complementarity, and the separate core layer. Any claim about authentic pitch organization, instrument technique, or repertory needs evidence and a stronger model.

Then listen to Balinese performers and attend to attacks, damping, paired tuning, dynamics, and how the elaboration relates to the slower musical path. The difference between that experience and this deterministic MIDI study is not a failure to hide. It is the most important result of the tutorial.
