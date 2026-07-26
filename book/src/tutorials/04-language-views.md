# Switching language views as you compose

Time budget: about thirty minutes.

Neume composes inside its own language, but it can show the same composition
through six foreign views: Lilypond (concert score), ABC notation (folk
score), SuperCollider (synthesis language), Csound (older synthesis language),
Tidal Cycles (live-coding pattern language), and TidalMini (the mini-notation
slice of Tidal). You can edit these views and project supported edits back into
the neume schema. Each runtime resolves exact Panproto optic evidence, but
Neume keeps grammar, byte-syntax, and semantic-view results separate. ABC and
full Tidal have checked schema-driven repairs for Panproto's beam-boundary and
Haskell-application defects. TidalMini preserves multi-voice, bus, bpm, and
package state in a typed complement.

This tutorial walks through every view with a tiny worked example you can run.

## The example program

Save this as `language_views.neu`:

```neume
@bpm 120
@key 'C major'

percussion drums = kit :default
instrument lead = synth :lead

voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8"
voice lead on lead  = "c4 e4 g4 c5 g4 e4 c4 ~"

section 'main' bars 0..8 voices [kick, hat, lead]
```

Three voices: kick on beats 1 and 3, hats on eighth notes, a lead playing a C major arpeggio up then down. Open the file in the TUI:

```text
cargo run --release -p neume-tui -- language_views.neu
```

Hit `F5` to confirm playback works. You should hear the eight-bar loop. Stop it with `F5` again.

## Open the language-view picker

Press **Alt-Shift-V** (or **Ctrl-Shift-L** if your terminal supports Kitty's keyboard protocol). A small panel opens listing the seven views:

```text
> Native (.neu)
  Lilypond
  ABC notation
  SuperCollider
  Csound
  Tidal mini-notation
  Tidal Cycles
```

Use the arrow keys to move, Enter to select, Escape to cancel. Selecting a non-native view re-renders the source pane in the chosen language. Selecting Native again returns to the canonical `.neu`.

## Lilypond view

Pick **Lilypond**. The source pane now shows something like:

```text
\version "2.24.0"
\new Voice = "kick__drums" {
  c, 4 r 4 c, 4 r 4
}
\new Voice = "hat__drums" {
  c, 8 c, 8 c, 8 c, 8 c, 8 c, 8 c, 8 c, 8
}
\new Voice = "lead__lead" {
  c'' 4 e'' 4 g'' 4 c'''  4 g'' 4 e'' 4 c'' 4 r 4
}
```

The bus name is encoded as a suffix to the Voice name (`kick__drums`). The drum mini-notation has been transcribed into Lilypond pitch + duration tokens; `bd` becomes `c,` (a low C, which Lilypond uses by convention for kick drums in single-line drum notation), `hh` similarly. The lead voice's `c4 e4 g4 c5` notes are transcribed to Lilypond's octave-relative notation: `c''` is C4, `c'''` is C5.

Play the file (F5). The audio is the same; the language view changed, but the underlying schema (and therefore the schedule) did not. As the playhead crosses each note in the Lilypond source, the highlight paints exactly that token. Switch back to Native (Alt-Shift-V, then pick Native, then Enter).

## ABC notation view

ABC is the lightweight ASCII notation used in folk music typesetting. The same piece in ABC:

```text
X:1
T:language_views
M:4/4
L:1/4
K:C
% kick on drums
C, _ C, _ |
% hat on drums
c c c c c c c c |
% lead on lead
c'' e'' g'' c''' g'' e'' c'' _ |
```

ABC has no concept of bus topology, so the bus assignments (`drums`, `lead`) ride through as ABC comments (`%` lines) which the reverse lens parses back into `on BUS` syntax. This is the *complement*: ABC cannot natively express a bus, so the lens stores the information in a side-channel that ABC tooling will simply ignore.

## SuperCollider view

SuperCollider is a synthesis language. The same piece becomes:

```text
TempoClock.default.tempo = 120/60;
Pdef(\kick, Pbind(\bus, \drums, \dur, 0.5, \midinote, Pseq([36, \rest, 36, \rest], inf)));
Pdef(\hat,  Pbind(\bus, \drums, \dur, 0.25, \midinote, Pseq([42, 42, 42, 42, 42, 42, 42, 42], inf)));
Pdef(\lead, Pbind(\bus, \lead, \dur, 0.5, \midinote, Pseq([60, 64, 67, 72, 67, 64, 60, \rest], inf)));
```

`Pdef` and `Pbind` are SuperCollider's pattern primitives. The same three voices, expressed in the idiom of a SuperCollider live coder. Switching back to Native preserves everything; any custom SuperCollider code outside of the recognised `Pdef`/`Pbind` patterns rides through as a complement.

## Csound view

Csound is the elder of the synthesis languages, dating to the 1980s. Its view looks like:

```text
<CsoundSynthesizer>
<CsInstruments>
sr = 48000
ksmps = 32
nchnls = 2
instr Kick
  ; voice kick on bus drums
  out vco2(0.7, mtof:k(36))
endin
...
</CsInstruments>
<CsScore>
i "Kick" 0 0.5
i "Kick" 1 0.5
...
</CsScore>
</CsoundSynthesizer>
```

Each voice becomes a Csound instrument plus a score block listing its hit times. The drum kit's pitches are translated to oscillator frequencies via the `mtof` MIDI-to-frequency converter. Bus assignments ride through as instrument comments.

## Tidal Cycles view

Tidal Cycles is the live-coding pattern language @mclean2010tidal that inspired the `>>` / `||` / `|>` combinators in neume. Its view looks closest to the native form:

```text
setcps $ 120 / 60 / 4

p "kick" $ s "bd ~ bd ~" # bus "drums"
p "hat"  $ s "hh*8"       # bus "drums"
p "lead" $ n "c4 e4 g4 c5 g4 e4 c4 ~" # bus "lead"
```

The `p` binding is Tidal's user-named pattern. `s` is "sample" (drum-style), `n` is "note" (pitched). The `# bus "..."` is the same bus-as-complement trick; Tidal does not have a bus concept, so the lens carries it in a control merge that Tidal's runtime would ignore but that the reverse lens reads back.

This view has full per-token playback highlighting: the bd, hh, c4, etc. tokens light up exactly when the corresponding event fires. The implementation [@roos2023strudel] builds on the same source-location-tracking approach Strudel uses for browser Tidal.

## TidalMini view

The mini-notation slice of Tidal, shown raw:

```text
"bd ~ bd ~"
```

The grammar has no comment carrier, so the source pane shows one voice's
mini-string. Neume retains everything outside that string in a typed state
complement: bpm, the visible voice's identity and bus, extra voices, exact
package declarations, and other program-level state.

Edit the displayed pattern, then switch back to Native. The `RecipeBridge`
state lens applies your edit while preserving the complement. Its captured
finite domain is checked for GetPut, PutGet, and PutPut before the update is
accepted.

Copying the bare line to a live Tidal session is still useful, but the text
alone does not contain the complement. Standalone emission returns an explicit
warning error if external state would be lost instead of silently discarding
it.

## Editing in a foreign view

Switching views is not just for reading. You can edit the foreign source and the inverse lens will fold your edit back into the neume schema.

Try this. Switch to Tidal Cycles. Find the `lead` line:

```text
p "lead" $ n "c4 e4 g4 c5 g4 e4 c4 ~" # bus "lead"
```

Change the mini-notation to a different pattern:

```text
p "lead" $ n "c4 d4 e4 f4 g4 a4 b4 c5" # bus "lead"
```

Save (`:save` or Alt-s) and switch back to Native. The neume source has been updated:

```neume
voice lead on lead = "c4 d4 e4 f4 g4 a4 b4 c5"
```

The schedule rebuilds; if playback was running, it resumes with the new lead line. The edit you made in Tidal lives in the underlying schema, not in the Tidal text; switching to Lilypond next would show the same C-major scale in Lilypond syntax.

## Why this matters

The composition is the schema, not any particular notation. A musician who reads classical scores can edit the piece in Lilypond view; a live coder who knows Tidal can edit in Tidal view; a SuperCollider user can stay in SC syntax. All of them are editing the same underlying object, and round-trips between them preserve information.

The distinction between one-way transforms and lawful lenses is explained in [Transforms, lenses, and round-trip evidence](../explanation/semantics/06-transforms-and-optics.md). The bridge implementations live in [`crates/neume-foreign/src/views/`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views).

## See also

- [Reference: foreign-language bridges](../reference/foreign-languages.md)
- [Explanation: foreign bridges](../explanation/foreign-bridges.md)
- [Explanation: playback highlighting](../explanation/playback-highlighting.md)
- [How-to: switch language views in the TUI](../how-to/switch-language-views.md)
