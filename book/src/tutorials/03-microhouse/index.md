# Building Microhouse in D Dorian

Time budget: about three hours, broken into seven chapters of twenty to thirty minutes each.

You will reconstruct, line by line, the 128-bar piece that ships at [`examples/compositions/microhouse_d_dorian.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu). The finished file is the answer key. The point of the tutorial is not to type that file but to understand why every line is there: which musical convention it serves, which neume construct expresses it, and which line in the source carries it. When you finish you will have written a piece that hits every load-bearing surface of the language (bus topology, sends and groups, transforms including the long-form bridge, mini-notation atoms, the sequential / parallel / pipe combinators, fade and strip and phrase transforms, parameter automation with LFOs, saw-LFO sidechain ducking, sections, language-view switching, and the offline meter + history tools), and you will have read it for the musical reasons rather than the syntactic ones.

## Why microhouse

Microhouse is the German offshoot of minimal techno that crystallised at the turn of the millennium around Kompakt (Cologne), Perlon (Berlin), Playhouse (Frankfurt) and the Mille Plateaux family of imprints, with Wolfgang Voigt under his Gas alias, Isolée, and Akufen as the canonical first wave. The term itself was coined by Philip Sherburne in a July 2001 piece for *The Wire*. Mid-2000s Bucharest absorbed the same reductionist grammar through Rhadoo, Raresh and Petre Inspirescu (the [a:rpia:r] trio), filtering it through dub-influenced grooves and long-form DJ storytelling; that branch is now known as rominimal. The piece you build sits squarely in the rominimal lineage: 122 BPM, dry four-on-the-floor kick, shuffled hats, a Romanian-school root anchor in the bass that lets the chord layer cycle above without ever losing the harmonic floor.

The genre's reductionism is a feature: every line you write has to earn its place. There is no orchestration to hide behind; every drum atom, every harmonic move, every send and group is exposed. The piece's source comments call out the per-voice bar arithmetic exactly because microhouse arrangement is bookkeeping (see [`microhouse_d_dorian.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/compositions/microhouse_d_dorian.neu) lines 148-149, 168, 170, 173, and so on through every voice declaration).

## The bar grid

The piece divides 128 bars into eleven sections, each an 8-bar phrase except `main` (40 bars) and `rebuild` (16 bars). The shape is the canonical rominimal long-form: a long, gradual unfolding from sparse to dense, two breakdowns that remove the kick and upper percussion while the tonic bass, pad, and air keep the groove breathing, a rebuild that reintroduces every layer, and a tail.

| Bars | Section | What enters or leaves |
| --- | --- | --- |
| 0..7 | `intro` | Kick, closed hat, shaker |
| 8..15 | `bass_in` | Sub bass enters on D |
| 16..23 | `perc_in` | Rim + open hat |
| 24..31 | `stab_in` | FM stab with dotted-8th delay |
| 32..39 | `pad_in` | Pad swells in |
| 40..47 | `clap_in` | Clap on 2 and 4 |
| 48..55 | `break_1` | Kick / clap / upper percussion out; sub continues |
| 56..95 | `main` | Full texture, cowbell and ride enter |
| 96..103 | `break_2` | Kick / clap / upper percussion out; sub continues |
| 104..119 | `rebuild` | Everything returns |
| 120..127 | `outro` | Strip back to kick and hat tail |

This grid is reproduced verbatim from the source's header comment (lines 9-22 of the file). Each voice's `>>`-concatenated segments must sum to 128 bars or the arrangement will not align with the grid; the per-voice arithmetic is written into the comment immediately above every `voice` declaration so you can verify it as you go.

## Harmony

The chord layer cycles $\mathrm{i}\text{-}\flat\mathrm{VII}\text{-}\mathrm{IV}\text{-}\mathrm{i}$ in D Dorian, four bars per chord. In ordinary notation this is Dm7, Cmaj9, Gmaj, Dm7. D Dorian is the mode you get from C major starting on D; the I-IV vamp (Dm to Gmaj) is the Dorian fingerprint, immortalised in modal-jazz vocabulary by Miles Davis's *So What* and John Coltrane's *Impressions*. The progression of @lewin1987gmit names this as a path in the pitch-class group: each chord change is a Generalised Interval System morphism (Dm7 to Cmaj9 is `T-2`, Cmaj9 to Gmaj is `T+7`, Gmaj to Dm7 is `T-5`), and the cycle is a four-arrow loop that closes on the identity.

The bass sits *off* this cycle. While the pad voices Dm7, Cmaj9, Gmaj, Dm7, the sub bass holds on D throughout (lines 116-119 of the source explain the Romanian-school root anchor). This decouples the bass from the chord progression so the floor stays steady through both breakdowns, and lets the chord layer be a comment on the harmonic floor rather than its agent.

## What you will write

By the end of chapter 7 you will have authored a file structurally identical to the bundled example. The chapter sequence:

1. **[Foundations](./01-foundations.md)**. Project shell, theory declarations, six buses, four FX sends. About twenty minutes.
2. **[Drums](./02-drums.md)**. Eleven one-bar atoms, eight groove transforms, eight drum voices with their fade and segment arithmetic. About thirty minutes.
3. **[Sub bass](./03-sub-bass.md)**. Four sub atoms, two four-bar phrases, their eight-bar cycle, and a continuous root-anchor voice. About fifteen minutes.
4. **[Harmony](./04-harmony.md)**. Three chord voicings per part, three sixteen-bar cycles, the pad and air and stab voices. About twenty-five minutes.
5. **[Arrangement](./05-arrangement.md)**. Eleven section declarations, the bar grid made formal. About fifteen minutes.
6. **[Mixing](./06-mixing.md)**. Per-voice drum modifiers, six submix groups, every send route, parameter automation, saw-LFO sidechain ducking. About thirty minutes.
7. **[Performing](./07-performing.md)**. Loading the file in the TUI, transport and inspectors, language-view switching, exporting to MIDI, MusicXML, Lilypond, Reaper, and a 16-bit WAV. About twenty minutes.

Open the answer-key file in another window so you can compare as you go. Open a third window for [`crates/neume-grammar/grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js) if you want to check a syntactic form against the canonical source.

## See also

- [Reference: directives](../../reference/directives.md)
- [Reference: transforms](../../reference/transforms.md)
- [Reference: composition operators](../../reference/composition-operators.md)
- [Explanation: arrangement vs session](../../explanation/arrangement-vs-session.md)
