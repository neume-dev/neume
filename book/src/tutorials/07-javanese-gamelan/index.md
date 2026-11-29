# Javanese Gamelan: Compose Toward the Gong

Start by listening for the gong. It tells us where the larger cycle
arrives, and the other parts take their shape from that arrival.
We'll spend about two hours building three electronic miniatures
around these Central Javanese ensemble relationships. Their melodies
were written for the book, and the synth uses MIDI-key stand-ins.
Listen to the cited performances to hear the tuning, damping, and
ensemble coordination the software study leaves to musicians.

That limitation does not require reducing the examples to scales. Each piece
has an audible goal, differentiated registers, recurring and varied motives,
silence, dynamic shape, and a return at the gong boundary. The code keeps the
formal relationships inspectable:

1. [`At the Gongan Boundary`](./01-point-the-cycle.md) places three melodic
   densities inside the registered 32-pulse punctuation.
2. [`Lanterns Across a Fixed Cycle`](./02-density-within-the-cycle.md) derives
   a brighter part with the existing `laya` transform while the gongan stays fixed.
3. [`Returning Light`](./03-tempo-density-and-irama.md) coordinates temporal
   flow, density, role entry, punctuation, and leadership through one scoped
   structural transition.

## Research basis

The primary guide is Sumarsam's open-access Wesleyan text,
[Introduction, Theory, and Analysis: Javanese Gamelan](https://sumarsam.faculty.wesleyan.edu/introduction-to-javanese-gamelan-notes-for-musc451/).
His chapters distinguish low-density formal punctuation, medium-density
balungan-bearing instruments, higher-density mediating and elaborating
instruments, and kendhang leadership. They also resist treating balungan as
an autonomous master melody: musical identity emerges through interaction
among idiomatic parts and registers.

The companion chapter
[Temporal and Density Flow in Javanese Gamelan](https://sumarsam.faculty.wesleyan.edu/files/2023/01/4_Temporal_and_Density_Flow.pdf)
is especially important. It describes irama as coordination of temporal flow,
density, melody, technique, and mood; transitions are led by kendhang and can
change the entire ensemble's interplay. Neume cannot yet encode most of that.

For a recorded point of reference, the Smithsonian National Museum of Asian
Art's [Javanese Gamelan Music](https://asia.si.edu/explore-art-culture/audio/javanese-gamelan-music/)
identifies *Ladrang Sri Widada* as a 32-beat gongan and explains how gong ageng,
kenong, and kempul articulate nested divisions. Listen to it before and after
the tutorial. The goal is not to judge whether the synth “sounds Javanese,”
but to hear how much instrumental color, collective timing, melodic
interaction, and formal nuance the model omits.

## Teaching coordinates, not a standard tuning

The first program declares `@tuning :neume_teaching_slendro_5` and names a
bounded sléndro sanga teaching corpus. The explicit registry name matters: its
five cents values are a repeatable software coordinate, not a measurement of
an ensemble or a standard sléndro tuning. Actual intervals vary among
ensembles, and the instruments of one gamelan are made and tuned as a set.
Consecutive MIDI key numbers therefore mean consecutive table degrees here;
they are not claims about standardized pitch or cipher notation.

Neume now has a pathet-aware modal context for this one corpus. It retains
relative register functions, a source-described recognition cadence, melodic
direction, citations, and modeling limits. It rejects claims made under a
different tuning, pathet, corpus, or unnamed route. It is not a universal
Javanese modal frame and does not generate cengkok or instrument-specific
garap.

The second and third programs still use the older representative `:slendro`
table without selecting that pathet corpus. Their melodic direction remains
authored material and should not be read as pathet evidence.

## Play the finished pieces

From the repository root:

```text
cargo run --release -p neume-cli -- play examples/book/javanese/01-colotomic-cycle.neu --audio-profile /path/to/studio.toml
cargo run --release -p neume-cli -- play examples/book/javanese/02-fixed-cycle-density.neu --audio-profile /path/to/studio.toml
cargo run --release -p neume-cli -- play examples/book/javanese/03-cycle-and-tempo-study.neu --audio-profile /path/to/studio.toml
```

Listen on speakers or headphones at a conservative level. The electronic gong
mapping and bright FM presets can produce sharp transients.

## Verify the activated public paths

The first study uses the public scoped-pathet API. The third composes the
public cyclic plan and structural-transition APIs with the ordinary DSL
scheduler. Run their focused contracts:

```text
cargo test -p neume-book-tests --test javanese_pathet_tutorial
cargo test -p neume-book-tests --test javanese_transition_tutorial
```

These tests compile the Rust shown in the chapters, parse and schedule the
complete `.neu` files, and compare their selected tuning, corpus, route,
transition, hierarchy, role, leadership, and provenance identities. They
write no persistent listening artifacts.

The general cyclic package also crosses all ten stages of the executable
application matrix. The Javanese tests remain separate because a bounded
pathet corpus and one researched transition profile are not new universal
pipeline architectures.

## What “composition” means here

The pieces use original motives and electronic timbres while preserving
documented relational principles:

- a long cycle is heard through a hierarchy of punctuation;
- low, middle, and high layers move at distinct densities and registers;
- melodic activity aims toward formal boundaries rather than endlessly
  climbing and descending;
- increased density is a transformation of shared material;
- high activity ebbs before the final return;
- the room effect supplies electronic depth without pretending to model a
  pendhapa or a gamelan's acoustics.

Those are pedagogical approximations. A convincing performance in the
tradition requires repertory, instruments, tuning, technique, oral learning,
and coordination with knowledgeable musicians.
