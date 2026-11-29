# Your first sound

A *voice* names one stream of musical events. We'll write a kick
voice, tell Neume what should play it, and render four bars with
the built-in synth so we can listen back through a WAV player.

First [install or build the CLI](../how-to/install.md). I’ll use the
installed command spelling below. If you're working from source, replace
`neume` with `cargo run --release --locked -p neume-cli --` from the checkout root.

## Write two hits

Save this as `hello.neu`.

```neume
@bpm 120
@key 'C'

percussion drums = kit :default

voice kick on drums = "bd ~ bd ~"

section 'A' bars 0..4 voices [kick]
```

Let's read the voice line first. We call the voice `kick` and send its
events to `drums`, the kit we declared just above it. In the quoted
pattern, every `bd` gives us a kick and every `~` gives us a rest.
The four slots divide the bar evenly, so the two hits land on beats
1 and 3 in the default 4/4 meter.

The section uses bar positions 0 through 3 and ends at 4. At 120 beats
per minute, four bars take eight seconds. `@key 'C'` records metadata
for the composition. The kit and pattern determine which drum sounds.

## Render the pattern

```console
neume parse hello.neu
neume play hello.neu --output hello.wav --seconds 8
```

The first command checks that the source parses and schedules. The
second writes the scheduled sound to a WAV. Listen for the first kick,
one beat of space, and then the second kick, with the same pattern
returning in each of the four bars.

**Question.** What changes if you replace the pattern with `"~ bd ~ bd"`?

**Answer.** The hits move to beats 2 and 4. The target, meter, and
duration of the section stay the same.

## Play through your audio device

To hear Neume drive the device directly, [prepare an audio profile](../how-to/play-with-builtin-synth.md).
Then select that profile when you run the command.

```console
neume play hello.neu --audio-profile /path/to/studio.toml
```

If playback fails, run `neume play --list-devices --json` and compare
the catalog with the persistent device identity in the profile. An
offline render is useful here. If the file sounds right, you can focus on
the stream configuration.

## Follow the source to the sound

The parser reads the file into a `Program`, a typed representation of
the source. Scheduling fills in the events' tick positions, durations,
pitches, velocities, and channels, then the synth turns those events
into audio. We’ll keep the same steps in the next tutorial and give
the scheduler four voices to play together.
[Your first track](02-first-track.md) · [Mini-notation reference](../reference/mini-notation.md)
