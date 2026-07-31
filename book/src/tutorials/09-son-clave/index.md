# Compose around son clave

Time budget: about ninety minutes, divided into four playable chapters.

This tutorial no longer asks you to judge Cuban son from a naked five-stroke
loop. Each chapter adds or changes an ensemble relationship: clave orientation,
continuous subdivision, anticipated bass motion, a syncopated plucked guide,
bongó-like dialogue, melodic call and response, and a sectional lift into a
montuno-labelled passage.

The result is still a software miniature, not an authentic son performance.
Neume's built-in synth and General MIDI drum kit cannot reproduce Cuban
instrument technique, vocal language, dance feel, or the timing negotiated by
an experienced ensemble. Adrian Poole's ethnographic and timing study describes
groove in performed son and salsa as a product of rhythmic-harmonic structure,
shared timing concepts, individual preference, and real-time group interaction
([*Journal of the Royal Musical Association*](https://www.cambridge.org/core/journals/journal-of-the-royal-musical-association/article/abs/groove-in-cuban-son-and-salsa-performance/9DEE7591774981551731D67D3A48652A)).
These fixed MIDI events model relationships you can inspect; they do not model
that negotiation.

## Listen before coding

Smithsonian Folkways' recording of Sexteto Nacional's
[*Cubaneo*](https://folkways.si.edu/sexteto-nacional/cubaneo/world/music/track/smithsonian)
credits voices, claves, maracas, guitar, tres, upright bass, and bongos
separately. Listen for a woven texture rather than a single rhythm with
decoration added. The Smithsonian teaching materials likewise describe the
expanded conjunto through interacting strings, drums, and idiophones
([Smithsonian Folkways lesson](https://slides.com/smithsonianfolkways/music-of-puerto-rico-09-notes/fullscreen)).

Peter Manuel identifies several historically important son features together:
clave as a structural principle, syncopation, duet melody, short refrains, and
a song-like first section followed by an ostinato-based montuno-like section
([Manuel 2009](https://academicworks.cuny.edu/jj_pubs/315/)). That conjunction
guides the final example. The code does not treat a scale or onset mask as the
music's entire identity.

## What you will build

The four checked files form a progression:

1. `01-son-clave-3-2.neu` is a four-cycle 3-2 ensemble seed. A named clave
   punctuation regulates a continuous maraca layer, an anticipated bass path,
   and a syncopated plucked guide.
2. `02-son-clave-2-3.neu` rephrases the ensemble for 2-3 and adds a melodic
   answer. Orientation changes with the phrase; it is not merely a filename.
3. `03-orientation-landmarks.neu` puts quiet analytical side markers under a
   busier ensemble so you can hear the two sides without mistaking the markers
   for an idiomatic son part.
4. `04-onset-map.neu` is an eight-cycle canto-to-montuno software miniature.
   The generic `call_response` role scheme separates guide voices, and a bell
   enters only in the montuno section.

Every chapter gives an exact playback command. To audition the final piece
immediately:

```text
cargo run --release -p neume-cli -- play examples/book/son-clave/04-onset-map.neu --audio-profile /path/to/studio.toml
```

Press Ctrl-C to stop the loop.

## The abstractions stay visible

This tutorial deliberately composes through existing Neume objects:

| Musical responsibility | Neume surface |
| --- | --- |
| Phrase orientation and registered strokes | `@cycle :son_clave_3_2` and `punctuation(:son_clave_3_2)` |
| Explicit analytical positions | `hits([...], steps=16)` |
| Fixed-cycle subdivision | `laya(numerator=2, denominator=1)` |
| Call and response routing | `voices from ... using roles :call_response` |
| Phrase contour and bounded timing variation | `phrase`, `velocity_arc`, and `humanize` transforms |
| Electronic role separation | typed instruments, percussion buses, presets, and `param` mappings |

`laya` here is the name of Neume's general density transform. It is not offered as
Cuban terminology. Likewise, the `call_response` registry entry is a generic
software partition, not a model of a sonero and coro's social or linguistic
practice.

## Cultural and pedagogical limits

UNESCO describes Cuban son as music and dance transmitted through families,
community, schools, ensembles, festivals, and oral practice
([UNESCO, “The practice of Cuban Son”](https://ich.unesco.org/en/RL/the-practice-of-cuban-son-02299)).
Carry these limits through the tutorial:

- Son clave and rumba clave are not interchangeable names.
- 3-2 and 2-3 describe orientation within a phrase, not unrelated bags of
  five attacks.
- A pluck preset is an electronic guide for a syncopated role; it is not a
  sampled tres or a claim about tres technique.
- A General MIDI pattern labelled `martillo_reduction` omits touch, timbre,
  hand alternation, variation, and ensemble microtiming.
- The guide melodies have no lyrics and cannot model pregón, coro, poetic
  improvisation, pronunciation, or community meaning.
- The harmony and pitches are compositional scaffolding, not a transcription
  of a named traditional work.

Juan Diego Díaz argues that clave theories are plural and grounded in localized
practice rather than one universal correctness test
([Díaz 2024](https://doi.org/10.5406/21567417.68.2.05)). Use the examples to
hear coordination, then use recordings, teachers, dancers, and scholarship to
learn what the code cannot supply.

Continue to [Hear orientation inside a groove](./01-hear-the-two-sides.md).
