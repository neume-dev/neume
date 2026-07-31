# 3. Develop Core and Interlock Together

Time budget: about fifty minutes.

`River Flash` is the final Balinese-informed composition. It expands the
core-and-interlock idea across eight bars: low cycle points orient the form,
the core rises and returns, complementary flowers recur in a changed order,
the high texture crests in bar 6, and long bells mark opening, midpoint, and
close.

## Research the ensemble relationship

Vitale's
[kotekan article](https://gamelan.org/wp-content/uploads/2025/08/v_4_2_Kotekan_the_technique_of_interlocking_parts_in_Balinese_music_Vitale.pdf)
warns listeners not to mistake prominent rapid figuration for the underlying
core. In the gong kebyar practice he analyzes, kotekan generally elaborates a
slower melody, meeting important tones while moving around them elsewhere.

Bakan's
[“Lessons from a World”](https://music.arts.uci.edu/abauer/148_2018/readings/Bakan-Lessons-From-A-World.pdf)
similarly describes the composite as flowers around pokok. The
[Eastman School's Jaya Semara rehearsal archive](https://www.esm.rochester.edu/gamelan/members/jaya-semara/)
is useful because it separates teaching recordings for pokok, polos, and
sangsih before presenting larger runs. That practical separation inspired
the listening sequence below.

## Read and play the finished composition

Canonical file:
[`examples/book/balinese/03-core-and-interlock.neu`](https://github.com/aaronstevenwhite/neume/blob/main/examples/book/balinese/03-core-and-interlock.neu)

```neume
{{#include ../../../../examples/book/balinese/03-core-and-interlock.neu}}
```

Play:

```text
cargo run --release -p neume-cli -- play examples/book/balinese/03-core-and-interlock.neu --audio-profile /path/to/studio.toml
```

Or render:

```text
cargo run --release -p neume-cli -- play examples/book/balinese/03-core-and-interlock.neu --output /tmp/river-flash.wav
```

Listen in four passes:

1. follow the lowest attacks and long boundary bells;
2. follow the two-note-per-bar core;
3. hear only the left/right gaps of the complementary pair;
4. hear the full texture grow toward bar 6 and clear toward the final tone.

## Build a form from recurring flowers

Four one-bar sources supply contrasting contours. Each is passed separately
through the `kotekan_polos_sangsih` role scheme. The eight-bar voices order
the resulting fragments as A-B-C-D, then A-C-B-D.

That order creates memory without exact repetition. The first half introduces
the materials; the second revisits them with the middle pair exchanged. Both
halves end with D, whose repeated final pitch points toward the lower return.

The registered complementarity remains local to each bar because every source
is built with `bar(...)` before role derivation. Concatenation happens only
after the two roles exist.

## Coordinate density, dynamics, and register

The layers are intentionally stratified:

| Layer | Density | Register and function in this miniature |
| --- | --- | --- |
| `low_cycle` | one attack every half or whole bar | broad eight-bar orientation |
| `core_path` | two potential attacks per bar | audible slower melodic path |
| `polos_part` / `sangsih_part` | four attacks each per bar | complementary upper surface |
| `cycle_boundary` | three long tones in eight bars | opening, midpoint, and close |

`velocity_arc(0, 8, 6, ...)` gives both complementary parts a late peak. Their
minimum scales differ slightly so one lane does not mask the other. This
dynamic arc, changed fragment order, and final thinning make the piece a form
rather than an endlessly looped interlock.

## Use runtime-supported sound shaping

The presets and parameters are role-sensitive electronic choices:

- `harmonic_bell` gives the lowest layer a decaying center;
- `fm_marimba` makes the core clear beneath denser parts;
- `micro_pluck` gives polos a short transient;
- `fm_bell` gives sangsih a contrasting bright tail;
- `evolving_bell` reserves a longer gesture for boundaries.

Polos has a slow normalized cutoff LFO. Its `depth` and `center` lie in the
runtime's normalized 0-1 modulation domain and are rescaled to the patch's
cutoff range. Static gain and pan keep the complementary streams distinct.
A short damped courtyard reverb receives each bus at a role-specific level.

None of this models a Balinese courtyard, gangsa spectra, or paired tuning.
The [Grinnell gangsa entry](https://omeka-s.grinnell.edu/s/MusicalInstruments/item/3437)
describes an acoustic reality of bright sustained bars and exact hand
damping. A filter LFO and note duration are not that gesture.

## State the remaining derivation gap

The high flowers and `core_path` were composed to have compatible broad
contours, but Neume did not derive one from the other. There is no executable
guarantee that important kotekan pitches converge with a pokok, no ngempat or
neluin pitch logic, no pattern vocabulary, no shared attacks, and no
instrument-range checking.

Christiana and Adi's
[ISBI study](https://jurnal.isbi.ac.id/index.php/Prosiding/article/download/3167/1787)
shows the richer design space: pitch system, patterned motifs, relation to the
main melody, heterophonic texture, dynamics, ornament, technique, and
available time all participate in *garap*.

## Completion and responsible next step

The composition succeeds if you can follow the core through the bright
surface and feel the final boundary as a consequence of the preceding
dynamic and registral arc.

A stronger implementation should accept sourced core material, derive a legal
pitch field, select a documented pattern vocabulary with regional and
repertorial scope, use the existing role scheme for complementary onset
ownership, permit shared attacks, and validate convergence and instrumental
range. It should add those abstractions through collaboration with
practitioners, not hide the gaps behind a more convincing sample library.
