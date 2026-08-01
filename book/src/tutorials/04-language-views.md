# Translate by semantic capability

Time budget: about thirty minutes.

In this tutorial you will translate five different kinds of musical document.
You will see why the same source can have more than one valid meaning, select
the intended route explicitly, move a score through binary Standard MIDI File
data, and inspect honest failures.

Neume does not translate every language through one universal program type.
Each successful conversion selects one implemented semantic capability:

- `score` for a finite annotated composition;
- `pattern` for named one-cycle patterns;
- `transform` for typed structural pattern transforms;
- `tuning` for tuning intervals and reference state;
- `harmony` for ordered spelling-aware tonal chords;
- `routing` for typed bus identities and attachments; or
- `automation` for stable parameter automation.

The source and target must both implement the selected capability for the
specific document.

## Create a source with two valid meanings

Create `route_score.neu`:

```neume
@bpm 120
voice lead on synth = "c4 e4 g4 b4"
```

This source is both a finite score and a one-cycle pattern. Ask Neume to choose
without further information:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to supercollider route_score.neu
```

The command rejects the ambiguous request. Choosing the first route would make
meaning depend on registry order, so the converter requires an explicit
capability instead.

Select the finite score route:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to supercollider \
  --capability score route_score.neu \
  --output route_score.scd
```

The result is a finite SuperCollider score document. Its score complement
retains Neume state that is not native to the target, including the exact
source layout and voice bus identity. The target source remains the authority
for native pitch edits.

## Translate a cyclic pattern

Create `route_pattern.neu`:

```neume
@bpm 120
voice kick on drums = "bd ~ bd ~"
voice hats on drums = "hh hh:1 hh hh:1"
```

Translate through the cyclic pattern route:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to tidal \
  --capability pattern route_pattern.neu \
  --output route_pattern.hs
```

The generated Tidal source contains named connections such as:

```haskell
p "kick" $ s "bd ~ bd ~"
p "hats" $ s "hh hh:1 hh hh:1"
```

The route focus is a source-ordered map of `Pattern<AnnotatedMidiEvent>`
values. `PatternComplement` retains tempo, cycle extent, channel form, source
function, bus identity, and exact layouts. A Tidal control pattern such as
`# gain "0.8"` is not silently treated as part of this base pattern route.

Translate the result back through the same capability:

```sh
cargo run -p neume-cli -- convert \
  --from tidal --to neume \
  --capability pattern route_pattern.hs
```

The supported named patterns return as Neume voices.

## Translate a structural transform

Create `route_transform.neu`:

```neume
@bpm 120
voice lead on synth = "c4 e4 g4 b4" |> fast(2) |> rev
```

Now select the transform route:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to tidal \
  --capability transform route_transform.neu \
  --output route_transform.hs
```

This route carries typed `TransformTerm` values. The base patterns and pattern
state remain in `TransformComplement`. Neume and Tidal currently share the
implemented `fast`, `slow`, `rev`, and supported `every` forms used by the
route tests. The converter does not turn an unknown function into target text.

Try an unsupported transform target:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to lilypond \
  --capability transform route_transform.neu
```

This fails because LilyPond has no registered structural transform route.
SuperCollider can construct only the identity transform in its finite pattern
target, so a nonidentity transform is not advertised as a document route.

## Keep tuning separate from score data

Create `five_limit.scl`:

```text
five limit
5
9/8
5/4
3/2
5/3
2/1
```

Exercise its tuning route:

```sh
cargo run -p neume-cli -- convert \
  --from scl --to scl \
  --capability tuning five_limit.scl \
  --output five_limit_copy.scl
```

Scala SCL is currently the only tuning target. `TuningComplement` retains the
reference key, reference frequency, exact visited layouts, and Scala interval
tokens. It does not pretend that SCL contains notes, voices, or a performance
schedule.

This request therefore fails:

```sh
cargo run -p neume-cli -- convert \
  --from scl --to neume \
  --capability score five_limit.scl
```

The failure is a capability mismatch, not a parse failure.

## Preserve authored chord spelling

The harmony route is separate from score because a performed pitch collection
does not determine whether its author meant `C#maj7` or `Dbmaj7`. Create
`harmony.musicxml` with explicitly authored MusicXML harmony elements:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <part-list>
    <score-part id="P1"><part-name>Keys</part-name></score-part>
  </part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>480</divisions></attributes>
      <harmony>
        <offset>0</offset>
        <root><root-step>D</root-step><root-alter>-1</root-alter></root>
        <kind>major-seventh</kind>
      </harmony>
      <harmony>
        <offset>480</offset>
        <root><root-step>G</root-step></root>
        <kind>dominant</kind>
      </harmony>
      <harmony>
        <offset>960</offset>
        <root><root-step>C</root-step></root>
        <kind>minor-ninth</kind>
      </harmony>
    </measure>
  </part>
</score-partwise>
```

Translate the structural harmony to Neume:

```sh
cargo run -p neume-cli -- convert \
  --from music-xml --to neume \
  --capability harmony harmony.musicxml \
  --output harmony.neu
```

The result is:

```neume
use org.neume.tonal.western as tonal exposing [chord_symbol]
harmony = [chord_symbol('Dbmaj7'), chord_symbol('G7'), chord_symbol('Cm9')]
```

The route focus is an ordered list of `neume_tonal::TonalChord` values, not
notes inferred from coincident pitches. Its complement retains MusicXML
divisions, voice identity, harmony identity, and onset slots.

The reverse command on a fresh `harmony.neu` file is deliberately unsupported:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to music-xml \
  --capability harmony harmony.neu
```

A raw Neume chord list does not say which MusicXML voice owns each chord, when
it begins, or which stable entity it edits. The library can return an edited
Neume view to the original MusicXML document while its typed complement is
still present and the chord count is unchanged. A separate CLI invocation has
no such in-memory complement, so it refuses to invent those facts.

## Cross the binary SMF boundary

First create MusicXML through the score route:

```sh
cargo run -p neume-cli -- convert \
  --from neume --to music-xml \
  --capability score route_score.neu \
  --allow-lossy --output route_score.musicxml
```

Then create a Standard MIDI File:

```sh
cargo run -p neume-cli -- convert \
  --from music-xml --to smf \
  --capability score route_score.musicxml \
  --allow-lossy --output route_score.mid
```

`route_score.mid` is binary and begins with the SMF `MThd` header. Do not send
it through a UTF-8 pipe or paste it into a text editor. Convert it back by
naming the binary source language:

```sh
cargo run -p neume-cli -- convert \
  --from smf --to music-xml \
  --capability score route_score.mid \
  --allow-lossy --output returned.musicxml
```

The score focus preserves the fields represented by both formats. The
translation plan classifies every other field as native, normalized, retained,
or rejected. `--allow-lossy` permits only losses that the selected target
reports explicitly.

## Understand what conversion did not prove

Producing SuperCollider, Csound, Tidal, or LilyPond source proves that Neume's
target constructor accepted the selected route. It does not prove that an
independent language runtime parsed or executed that artifact. Those are
separate evidence claims.

The optional downstream workflow runs pinned external programs against a
maintained corpus. It records parse and execution results with the exact
runner version and artifact digest. A route can be locally lawful while its
downstream status remains `not_run`.

## What you accomplished

You selected finite score, cyclic pattern, structural transform, tuning, and
spelling-aware harmony routes; handled an ambiguous source; crossed a binary
SMF boundary; and saw unsupported capability pairs fail explicitly. The [translation
reference](../reference/foreign-languages.md) lists every current route. The
[bridge explanation](../explanation/foreign-bridges.md) explains why the
capabilities remain separate.
