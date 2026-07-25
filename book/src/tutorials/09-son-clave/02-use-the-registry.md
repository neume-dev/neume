# 2. Use the punctuation registry

Time budget: about ten minutes.

The first chapter used `punctuate` as one line of syntax. This chapter opens
that line conceptually and shows why selecting the existing abstraction is
better than copying a list of MIDI events.

## The data path

The program:

```neume
{{#include ../../../../examples/book/son-clave/01-son-clave-3-2.neu}}
```

travels through four existing layers:

1. `son_clave_3_2` selects a named `Punctuation` in `neume-genres`.
2. That entry supplies a cycle name and tradition-specific stroke assignments.
3. The scheduler resolves the stroke name `claves` to a MIDI pitch and passes
   typed lens arguments to `neume-lens`.
4. The generic `Punctuate` lens realizes the assignments against a `CycleForm`.

The registry owns names and source data. The lens owns realization. The
scheduler owns the bridge. That separation is useful: a lens that knows how to
place typed strokes does not need a hard-coded branch for Cuban son, and a
genre entry does not need to know how the audio engine dispatches MIDI.

## Inspect the registered entry

First parse and play the 3-2 file from chapter 1:

```text
cargo run -p neume-cli -- parse examples/book/son-clave/01-son-clave-3-2.neu
cargo run -p neume-cli -- play examples/book/son-clave/01-son-clave-3-2.neu
```

Then use the CLI's registry view:

```text
cargo run -p neume-cli -- genres punctuations show son_clave_3_2
```

Then inspect the opposite orientation:

```text
cargo run -p neume-cli -- genres punctuations show son_clave_2_3
```

Check the phases in the two reports. The normalized 16-phase registry cells
are:

- `son_clave_3_2`: 0, 3, 6, 10, 12
- `son_clave_2_3`: 2, 4, 8, 11, 14

The second list is the first rotated by half a cycle. The output is inspection
data, not a new authority on Cuban performance. Its value is reproducibility:
every Neume consumer selects the same name and gets the same stored cycle and
stroke vocabulary.

## Why not write five note events?

You could place five MIDI events by hand. That would discard several useful
facts:

- The value is a named punctuation, not an anonymous event list.
- The phase assignments are tied to a pointed cycle.
- The source stroke is called `claves` before the scheduler binds it to MIDI.
- Strength can be changed without changing the registry data.
- CLI and other consumers can inspect the same entry.

Make a scratch copy of the chapter 1 file, change only the voice line to
`punctuate(:son_clave_3_2, 0.65)`, then parse and play both versions. The
second argument scales velocities while preserving the five phases and the
`claves` stroke name. Confirm that the onset locations do not move.

Finally, change only the registry symbol to `son_clave_2_3`. Inspect it again
with the CLI and listen for the same five onsets beginning from the other
orientation. This sequence separates three operations you can verify:
selecting a registry entry, scaling its output, and selecting its named
orientation.

## Keep notation and orientation separate

Scholars notate the clave cycle in more than one metric layout. Díaz describes
a four-beat cycle commonly subdivided into two halves, while historical and
pedagogical sources may show two measures in cut time. Neume stores each named
orientation as one normalized 16-phase cell, and these tutorial files render
that cell as a compact 4/4 analytical bar. The registry symbol identifies
orientation; the `@meter` and `@bars` directives determine the rendered span.

Do not infer that changing the barline changes the cultural orientation.
Orientation concerns how the musical phrase establishes a beginning against
the sides. Juan Diego Díaz's 2017 discussion gives harmonic changes, phrase
beginnings, and accents as ways an arrangement can establish it
([“Experimentations with Timelines”](https://journal.iftawm.org/previous/vol6no1/diaz/)).

## Source and model are different things

The registry is executable project data. It is not a transcription of every
timing nuance in a recorded performance. Díaz's later critique is especially
important here: theory should remain open to localized practice and should not
label every departure from a formal model as an error
([Díaz 2024](https://doi.org/10.5406/21567417.68.2.05)).

The next chapter adds an audible guide to the model without calling that guide
a son part: [Mark orientation](./03-mark-orientation.md).
