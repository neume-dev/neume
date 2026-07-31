# 4. Compose a canto-to-montuno software miniature

Time budget: about thirty minutes.

The final program turns the earlier relationships into an eight-cycle form.
It is the first example in this sequence designed to be heard straight through
as a short composition rather than looped as a single technical idea.

## Play the complete miniature

```neume
{{#include ../../../../examples/book/son-clave/04-onset-map.neu}}
```

Run:

```text
cargo run --release -p neume-cli -- play examples/book/son-clave/04-onset-map.neu --audio-profile /path/to/studio.toml
```

Listen for the transition at cycle 5:

- the clave, bass, maracas, and plucked guide preserve the orientation;
- a quieter bell onset map enters;
- the upper guajeo becomes denser;
- call and response become more exposed;
- the phrase still returns at cycle 8 rather than ending on an arbitrary scale
  degree.

The labels `canto` and `montuno` state the formal analogy being taught. They do
not claim that an instrumental MIDI guide without text is a full son song.
Manuel's research describes a song-like first part followed by an
ostinato-based montuno-like part, often with a refrain
([Manuel 2009](https://academicworks.cuny.edu/jj_pubs/315/)). The program
models that broad transition in texture.

## Keep the pointed cycle intact

The global directive:

```text
@cycle :son_clave_3_2
```

and the voice:

```text
punctuation(:son_clave_3_2) |> repeat(8)
```

keep structural cycle and performed punctuation visible. The bass and guajeo
patterns change locally, but the piece does not silently flip orientation at
the section boundary.

The bell entrance uses:

```text
rest(4) >> (hits([1, 4, 7, 11, 13], pitch=:cb, velocity=66, steps=16) |> repeat(4))
```

The explicit phase list happens to expose the same analytical five-onset cell
used earlier. Here it serves an arrangement function: the brighter kit color
arrives only after four cycles. It is labelled `montuno_bell`, not presented as
a universal transcription of bongó bell practice.

## Route call and response through the role registry

The source keeps one eight-bar melodic exchange:

```text
let vocal_exchange = pattern [
    ...
]
```

and routes it with:

```text
voices from vocal_exchange using roles :call_response
    role :call as pregon on pregon_guide
    role :response as coro on coro_guide
```

This wires the existing role abstraction instead of manually erasing alternate
parts of two duplicated melodies. Editors and schedulers can still see that
`pregon` and `coro` derive from one coordinated source.

The abstraction is intentionally generic. It partitions phases and delays an
answer; it does not generate Spanish lyrics, choose a coro text, improvise a
soneo, or model leadership and participation among singers. Son's actual
call-and-response practice exceeds the role transform. UNESCO's description places
improvisation, social transmission, performance, and dance at the center
([UNESCO](https://ich.unesco.org/en/RL/the-practice-of-cuban-son-02299)).

## Hear the timbral arrangement

Five electronic responsibilities are separated:

- `deep_bass` anchors the low anticipated path.
- `micro_pluck` gives the guajeo guide a dry, short attack.
- `soft_lead` carries the call at low gain.
- `fm_marimba` gives the response a contrasting transient.
- typed kit buses distinguish clave, maracas, and reduced bongó/bell colors.

The `param` declarations pan these guides modestly and keep the melodic
stand-ins behind the rhythm section. Small `reverb_send` values add depth
without washing out the attacks. These fields are built-in synth parameters,
not prose-only mix suggestions.

Do not call the presets acoustic emulations. They are deliberately synthetic
stand-ins selected so the roles remain audible on a default installation.

## Follow the long phrase, not a scale

The upper voices use repetition with variation, register changes, rests,
answers, and a final cadence. The bass anticipates successive targets. The
guajeo outlines recurring harmonic areas through displaced attacks. The
composition therefore has memory and direction: an event in cycle 7 can answer
one in cycle 5, and cycle 8 prepares the loop back to cycle 1.

The `ensemble_pocket` transform adds a small eight-cycle contour and bounded,
seeded perturbation. It is a reproducible electronic performance decision.
It cannot substitute for the live timing relationships documented by Poole
([Poole 2021](https://www.cambridge.org/core/journals/journal-of-the-royal-musical-association/article/abs/groove-in-cuban-son-and-salsa-performance/9DEE7591774981551731D67D3A48652A)).

## Inspect and experiment

Parse, lint, and export one role:

```text
cargo run -p neume-cli -- parse examples/book/son-clave/04-onset-map.neu
cargo run -p neume-cli -- lint examples/book/son-clave/04-onset-map.neu
cargo run -p neume-cli -- export -i examples/book/son-clave/04-onset-map.neu -o /tmp/son-miniature.mid -f midi --track-name guajeo
```

Make only one change at a time in a scratch copy:

1. Remove `montuno_bell`. Does the section still lift through melodic density?
2. Mute `son_clave`. Can the orientation remain perceptible through the other
   parts?
3. Swap `pregon_guide` and `coro_guide` buses. Does timbral contrast clarify or
   obscure the exchange?
4. Change one bass anticipation while keeping the named punctuation fixed.
   Does the phrase still return convincingly?

Do not rotate all event masks and automatically rename the result 2-3. Rework
the surrounding phrase as chapter 1 did.

## What this composition cannot certify

- It is original documentation music, not a transcription or repertory work.
- It has no sung text, dance, tres fingering, bongó touch, maraca technique, or
  culturally situated improvisation.
- Its equal-tempered pitches and synth presets are software choices.
- Its seeded timing noise is not measured Cuban microtiming.
- The role transform is a useful derivation record, not a theory of human ensemble
  roles.

Use the software to ask better listening questions. For musical learning,
return to recordings such as Sexteto Nacional's
[*Cubaneo*](https://folkways.si.edu/sexteto-nacional/cubaneo/world/music/track/smithsonian),
then work with practitioners and dancers.

Return to [Compose around son clave](./index.md).
