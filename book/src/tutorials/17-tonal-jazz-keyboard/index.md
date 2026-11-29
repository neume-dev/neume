# Compose *Afterglow*, a globally voiced jazz-keyboard study

Play the same chord on two different parts of the keyboard and it
can lead into the next chord very differently. We'll use that fact
to voice *Afterglow*, a twenty-four-bar piece for electric piano,
walking bass, melody, and drums. We'll give the search the whole
form so that choices can carry across phrase boundaries.

```text
A1, bars 1-8     statement and secondary-dominant return
A2, bars 9-16    varied statement through C#dim7, then tonic space
B,  bars 17-24   minor ii-V, circle motion, altered dominant, final tonic
```

The structural layer uses Neume's Western-tonal package. Chord symbols become
spelling-aware `TonalChord` values; an authored `TonalProgressionRecipe`
retains relation labels; one `KeyboardVoicingPlan` sends the complete form to
bounded global search; the package registry supplies a `TonalFigurationPlan`
for the bass. Only after those choices are made does the listening target add
swung attacks, a composed melody, built-in synthesizers, and MIDI channels.

You will hear about fifty-three seconds of form followed by a three-second
effects tail. The renderer also writes the same note schedule to Standard
MIDI.

## Begin with historical and musical accountability

Jazz is not a chord-symbol syntax. The Smithsonian National Museum of American
History's [introduction to jazz](https://americanhistory.si.edu/explore/projects/smithsonian-jazz/education/what-is-jazz)
describes a highly varied, rhythmic music in which improvisation is commonly
important, swing creates forward momentum, and call-and-response helps make
shared material personal. It also locates jazz's early development in the
United States and the interaction of African American traditions with other
musics in New Orleans.

The National Museum of African American History and Culture is more direct:
[jazz is inseparable from African American history and culture](https://nmaahc.si.edu/explore/stories/jazz-appreciation-month-duke-ellington).
That history cannot be encoded by naming a Rust crate `neume-tonal`, nor can a
passing artifact test grant stylistic authority.

For the keyboard layer, Berklee Online's
[piano-voicing guide](https://online.berklee.edu/takenote/basic-piano-voicing-techniques/)
is the tutorial's principal technical source. It identifies thirds and
sevenths as the basic sound of seventh chords, treats tensions as common in
jazz-style voicings, and recommends smooth connections and balanced spacing.
Those claims motivate Neume's global voice-leading and common-tone costs.
They do not imply that one algorithm captures how jazz pianists comp.

For walking-bass context, the Library of Congress essay on Count Basie's
[*One O'Clock Jump*](https://www.loc.gov/static/programs/national-recording-preservation-board/documents/OneOClockJump.pdf)
credits Walter Page's walking line as foundational for modern jazz bass
practice. The package's four-note cell is only one pedagogical reduction of a
much richer improvising practice.

## Separate five decisions

```text
spelled sonority
    ↓
authored progression graph
    ↓
global keyboard candidate path
    ↓
chord-relative figuration and target rhythm
    ↓
MIDI schedule → built-in synth → WAV
```

This separation matters:

- `C#dim7` remains spelled differently from an enharmonic equivalent even
  when both map to the same twelve pitch classes.
- `TonalProgressionRecipe` records broad contextual relations without
  pretending that the labels are the sounds.
- `KeyboardVoicingPlan` enumerates finite candidates at every bar and lets
  the generic realization engine minimize the complete path.
- `TonalFigurationPlan` retains a named cell, register, and velocity map
  instead of baking bass notes into the chord type.
- FM electric piano, subtractive bass, exact swing placement, pan, reverb,
  and gain belong only to this audio target.

## What the software proves

The executable tutorial proves that:

- all twenty-four chord symbols parse into typed sonorities;
- the form is a valid finite progression graph with typed edges;
- every chord has bounded drop-2 keyboard candidates in the requested range;
- generic hard and soft policies select one complete voicing path;
- the selected entities materialize with inspectable provenance;
- the tonal package registry constructs and decodes the walking-bass plan;
- every target event validates;
- the WAV is stereo floating-point audio at 48 kHz;
- the MIDI file is nonempty and carries the complete multichannel schedule.

It does **not** prove that the melody is idiomatic, that the rhythm section
swings, that a pianist would choose these voicings, or that the result is
culturally representative.

## Follow the tutorial

1. [Author the twenty-four-bar harmonic route](./01-chords-and-form.md)
2. [Select one globally coherent keyboard path](./02-global-voicing.md)
3. [Turn harmony into bass, comping, melody, and groove](./03-figuration-and-groove.md)
4. [Render, inspect, and listen critically](./04-render-and-listen.md)

All displayed Rust is included from
`crates/neume-book-tests/tests/tonal_jazz_tutorial.rs`. Compile it:

```text
cargo test -p neume-book-tests --test tonal_jazz_tutorial --no-run
```

## Model boundary

`neume-tonal` intentionally owns Western letter spelling, lead-sheet chord
symbols, twelve-tone equal-temperament pitch-class realization, tertian chord
construction, broad functional labels, and package-local voicing policies.
Those are useful abstractions, not universal music primitives.

This tutorial additionally fixes one tempo, one 4/4 meter, one exact swing
grid, one written melody, one comping cell, and one walking-bass cell. It has
no live improvisation, interaction, blues-pitch inflection, performer-specific
articulation, tempo elasticity, transcription corpus, or claim about a
particular jazz community. Call the result an original electronic study
informed by selected jazz practices, not a jazz-authentication test.
