# Balinese Kotekan: Compose Complementary Motion

Play a quick figure as one line, then ask what happens if two parts
take turns playing its attacks. We'll use Neume's role schemes to
develop that complementary motion around a slower core. Across three
electronic miniatures we'll change the register, dynamics, and density
of the interlock and give each piece a place to return. Allow about
two hours.

The pieces are pedagogical approximations, not Balinese compositions or
transcriptions. Their MIDI-key material is original, their tuning tables are
representative, and their presets do not reproduce gangsa construction,
paired tuning, damping, technique, oral pedagogy, or ensemble coordination.

## Research basis

Wayne Vitale's practitioner-oriented article,
[“Kotekan: The Technique of Interlocking Parts in Balinese Music”](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf),
published by the American Gamelan Institute, is the central guide. It
describes polos and sangsih as complementary parts around a slower core,
discusses varied note groupings rather than universal even/odd alternation,
and attends to exact damping, melodic direction, convergence, and paired
tuning.

Michael Bakan's
[“Lessons from a World”](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-Lessons-From-A-World.pdf),
hosted by UC Irvine, describes kotekan as embellishing “flowers” around a
slow-moving pokok and places musical learning within embodied, imitative,
teacher-led practice. The
[Grinnell College Musical Instrument Collection's gangsa entry](https://omeka-s.grinnell.edu/s/MusicalInstruments/item/3437)
documents bright attacks, sustained bronze keys, one-hand striking, and
left-hand damping.

Whayan Christiana and I Komang Kusuma Adi's ISBI Bandung study,
[“Garap Kotekan Gamelan Bali: Ngempat dan Neluin”](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787),
adds an Indonesian scholarly account of ngempat and neluin pitch materials,
motivic work, relation to a core melody, dynamics, instrumentation, and
*garap*. These sources make clear why alternating scheduler phases are only
one small part of the practice.

## The computational schemes

`kotekan_polos_sangsih` owns an eight-pulse cycle. Its current roles retain
even and odd phase sets. `kotekan_empat` distributes those eight phases across
four named outputs.

Those rules preserve a useful invariant: the disjoint role outputs reconstruct
the eligible phase positions of their source. They do not implement a
vocabulary of kotekan patterns, ngempat or neluin pitch derivation, shared
attacks, damping plans, paired tuning, or player interaction.

The tutorial keeps the schemes because their abstraction is valuable. It
places musical composition around them instead of pretending that the
partition itself is the music.

## Route through the pieces

1. [Two Hands Around a Core](./01-split-the-figure.md) derives evolving polos
   and sangsih bars and puts them around a slower path.
2. [Four Threads, One Flower](./02-four-roles-and-ngempat.md) makes the
   four-way computational partition audible without renaming it ngempat.
3. [River Flash](./03-core-melody-and-limits.md) develops an eight-bar arc
   with low cycle points, core melody, complementary elaboration, dynamic
   growth, and boundary tones.

## Play the compositions

From the repository root:

```text
cargo run --release -p neume-cli -- play examples/book/balinese/01-polos-sangsih.neu --audio-profile /path/to/studio.toml
cargo run --release -p neume-cli -- play examples/book/balinese/02-four-role-partition.neu --audio-profile /path/to/studio.toml
cargo run --release -p neume-cli -- play examples/book/balinese/03-core-and-interlock.neu --audio-profile /path/to/studio.toml
```

The bright presets can be fatiguing at high volume. Start quietly. Listen for
the composite line between the stereo-separated parts, then refocus on each
part's gaps. Finally, follow the slower core and ask where the high composite
supports or obscures it.

## Pitch and timbre boundaries

`@tuning :pelog` selects Neume's representative seven-degree table. Actual
Balinese ensembles have set-specific tunings, and paired *pengumbang* and
*pengisep* instruments can create acoustic beating. One software table on
separate channels does not model that practice.

The FM, pluck, bell, pan, and room choices make complementary timing easier to
hear. They are electronic orchestration. They should never be described as
virtual gangsa.
