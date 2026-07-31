# Translate and edit a pattern across language views

Time budget: about thirty minutes.

In this tutorial you will translate one executable pattern to ABC,
SuperCollider, Csound, Lilypond, and Tidal. You will edit native
SuperCollider and Csound pitches and translate those edits back to Neume. You
will also observe an intentional translation failure.

The tutorial uses only the current executable common subset: tempo, ordered
voices, bus identities, and quoted linear mini-notation.

## Create the source program

Create `language_views.neu` in the workspace root:

```neume
@bpm 120
voice kick on drums = "bd ~ bd ~"
voice bass on synth = "c2 ~ e2 g2"
```

Do not add instrument declarations or transform expressions yet. They are
useful Neume features, but the stateless foreign views do not currently have a
shared representation for them.

## Run the translation tests

First confirm that the bridge suite passes:

```sh
cargo test -p neume-foreign --test e2e_translation --locked
```

The suite checks every full-language pair on the same kind of program used in
this tutorial. It also checks that native pitch edits propagate back.

## Translate to ABC

Run:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to abc language_views.neu \
  -o language_views.abc
```

Open `language_views.abc`. You will see two tunes. Each has headers like these:

```abc
X:1
T: kick
M: 4/4
L: 1/4
Q: 1/4=120
N: @neume voice kick on drums = ""
K: C
C, zC, z |
```

The carrier is a complete, grammar-valid Neume identity sentinel. `T:` keeps
the human-facing voice name. The `N:` field retains bus identity
and any program complement that ABC cannot express natively. Its empty body is
intentional. The notes and rests below the headers are the sole musical
authority, so ABC renderers play the real translated music and native edits
cannot be overwritten by stale metadata.

Edit the first sounding note in the bass tune, then translate back:

```sh
cargo run -p neume-cli -- convert \
  --from abc --to neume language_views.abc
```

The changed ABC pitch appears in the bass mini-notation.

## Translate to SuperCollider

Run:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to supercollider language_views.neu \
  -o language_views.scd
```

The generated source contains executable structures of this form:

```supercollider
TempoClock.default.tempo = 2;
// @neume voice bass on synth = ""
Pdef(\bass, Pbind(
    \dur, Pseq([1, Rest(1), 1, 1], inf),
    \midinote, Pseq([36, 60, 40, 43], inf),
    \amp, 0.2,
    \neumeBus, \synth
)).play;
```

The duration sequence marks rests with `Rest`. The pitch at the matching rest
position is ignored. SuperCollider's default synth plays the sounding MIDI
notes.

Change the first bass `\midinote` value from `36` to `38`. Translate the file
back:

```sh
cargo run -p neume-cli -- convert \
  --from supercollider --to neume language_views.scd
```

The bass body now begins with `d2`:

```neume
voice bass on synth = "d2 ~ e2 g2"
```

This edit came from the parsed `Pbind` tree. The adjacent comment retains only
voice and bus identity. Its empty body cannot restore or override music.

## Translate to Csound

Run:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to csound language_views.neu \
  -o language_views.csd
```

The result is a complete Csound document. The bass portion has this shape:

```csound
<CsoundSynthesizer>
<CsInstruments>
instr bass
out oscili(p5, cpsmidinn(p4))
endin
</CsInstruments>
<CsScore>
; @neume voice bass on synth = ""
t 0 120
i "bass" 0 1 36 0.15748
i "bass" 2 1 40 0.15748
i "bass" 3 1 43 0.15748
</CsScore>
</CsoundSynthesizer>
```

The score omits an event at beat 1, which represents the rest. `p4` is MIDI
pitch and `p5` is amplitude.

Change the first bass score pitch from `36` to `38`, then run:

```sh
cargo run -p neume-cli -- convert \
  --from csound --to neume language_views.csd
```

The translated bass again begins with `d2`.

## Translate to Lilypond and Tidal

Generate both views:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to lilypond language_views.neu \
  -o language_views.ly

cargo run -p neume-cli -- convert \
  --from neume --to tidal language_views.neu \
  -o language_views.tidal.hs
```

Lilypond uses real voice blocks, pitches, rests, and durations:

```lilypond
% @neume voice bass on synth = ""
\new Voice = "bass" { c,4 r4 e,4 g,4 }
```

Tidal uses real, human-named `p` connections:

```haskell
setcps $ 120 / 60 / 4
-- @neume voice kick on drums = ""
p "kick" $ s "bd ~ bd ~"
-- @neume voice bass on synth = ""
p "bass" $ s "c2 ~ e2 g2"
```

Both views read supported native note edits back into the common program view.
Their structural comments carry bus identity and program complement only.

You can also translate an ordinary anonymous Lilypond snippet from stdin:

```sh
printf "{ c'4 d'4 e'4 }\n" | cargo run -p neume-cli -- convert \
  --from lilypond --to abc
```

A bare top-level Lilypond block has no native voice label. The bridge assigns
the documented shared-view default `voice_1` on the `synth` bus, then emits a
normal ABC tune with those notes.

## Switch views in the TUI

Open the subset program:

```sh
cargo run -p neume-tui -- language_views.neu --audio-profile /path/to/studio.toml
```

Press Alt-Shift-V. On terminals using the Kitty keyboard protocol you can also
press Ctrl-Shift-L. Choose a view with the arrow keys and Enter. Choose Native
to return to Neume.

While a translated view is active, playback highlighting follows native nodes:
ABC notes, SuperCollider `\midinote` values, Csound pitch p-fields, Lilypond
pitch tokens, or Tidal mini-notation tokens.

## Observe an honest failure

Create `not_shared.neu`:

```neume
@bpm 120
voice bass on synth = (bass_line |> repeat(32) |> fade_in(0, 4, 0))
```

Try to translate it:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to supercollider not_shared.neu
```

The command exits with an `UnencodableComplement` error. The bridge does not
put the expression in a comment and claim success. The current shared view has
no typed meaning for `bass_line`, `repeat`, or `fade_in` that SuperCollider can
execute equivalently.

The TUI applies the same rule. If a view switch would lose structure, it keeps
the current source and displays the error.

## What you accomplished

You translated a real musical subset into native syntax for five targets,
propagated edits from two audio programming languages back to Neume, and saw
the bridge reject a program outside its semantic domain.

This boundary is described in [Foreign bridges as partial semantic
lenses](../explanation/foreign-bridges.md). Exact capabilities are listed in
[Foreign-language translation reference](../reference/foreign-languages.md).
