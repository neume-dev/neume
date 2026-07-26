# 2. Keep the named structure in the composition

Time budget: about twenty minutes.

The four-bar groove contains many explicit notes, but its clave is not copied
into an anonymous MIDI string. It remains a named object that editors, the CLI,
the scheduler, and future registry improvements can all inspect.

## Inspect the registered entries

Run:

```text
cargo run -p neume-cli -- genres punctuations show son_clave_3_2
cargo run -p neume-cli -- genres punctuations show son_clave_2_3
```

The normalized sixteen-phase cells are:

- `son_clave_3_2`: 0, 3, 6, 10, 12
- `son_clave_2_3`: 2, 4, 8, 11, 14

The second is a half-cycle rotation of the first in the registry. That fact is
necessary but not sufficient for an arrangement: the chapter 1 programs also
change the phrases that make the orientation perceptible.

## Follow the execution path

The line

```text
punctuation(:son_clave_3_2)
```

travels through existing layers:

1. `neume-genres` resolves the public punctuation name.
2. Its entry retains a pointed cycle and source stroke vocabulary.
3. The scheduler binds the `claves` stroke to the typed kit target.
4. The generic `Punctuate` transform realizes the assignments as a pattern.
5. `repeat(4)` composes that one-cycle result into the complete phrase.

The registry owns the documented name and source data. The transform owns
realization. The composition owns what other parts do around it. Keeping those
responsibilities separate makes the piece readable and avoids scattering five
unlabelled events through every example.

## Why the surrounding voices are not registry data

The bass and plucked patterns are authored for these miniatures. They are not
quietly installed in the `son_clave_3_2` registry as though every son used one
mandatory accompaniment. Smithsonian's *Cubaneo* credits its actual musicians
and instruments individually
([Smithsonian Folkways](https://folkways.si.edu/sexteto-nacional/cubaneo/world/music/track/smithsonian)).
That recording is evidence for ensemble interaction, not permission to reduce
each instrumental practice to one universal pattern.

The code therefore keeps:

- stable, shared clave information in `punctuation`;
- compositional bass and plucked phrases in visible `pattern` blocks;
- electronic timbre and balance in preset and `param` declarations;
- phrase shaping in general transforms.

This is also why the programs do not define a private `son()` macro that hides
all musical decisions behind one culturally overbroad name.

## Make a controlled change

Copy the first program and change:

```text
punctuation(:son_clave_3_2)
```

to:

```text
punctuation(:son_clave_3_2, strength=0.62)
```

Parse and play the scratch copy. The onset phases remain fixed while the
registered stroke velocities scale. Then restore the original and change only
`param clave.gain`. Both operations make the clave quieter, but at different
layers:

- `strength` transforms scheduled event velocities.
- `param clave.gain` shapes the playback target.

That distinction matters to downstream export. MIDI export preserves event
velocity, while a host-side playback parameter may belong to the rendered
sound path.

## Keep notation and musical orientation separate

Neume uses one sixteen-phase 4/4-equivalent analytical cell here. Other sources
may lay the relationship across two cut-time measures. A new barline does not
by itself change clave orientation. Díaz discusses phrase beginnings, harmonic
changes, and accents as interacting orientation cues
([“Experimentations with Timelines”](https://journal.iftawm.org/previous/vol6no1/diaz/)).

Likewise, a program can mechanically rotate a phase set without producing a
convincing 2-3 phrase. That is why chapter 1 supplies two separately composed
ensembles rather than presenting a rotation operator as a complete musical
arrangement.

## Source criticism

The registry is executable project data, not an ethnographic authority.
Formal timeline models are valuable because they are explicit and testable.
They become misleading when software treats them as the whole tradition or
uses them to label every localized difference as error. UNESCO's account
foregrounds people, dance, transmission, improvisation, and community
([UNESCO](https://ich.unesco.org/en/RL/the-practice-of-cuban-son-02299)); the
registry necessarily does not.

Next, [hear analytical landmarks inside the ensemble](./03-mark-orientation.md).
