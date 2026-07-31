# Foreign-language translation reference

Neume provides grammar-backed views for Neume, Lilypond, ABC, SuperCollider,
Csound, Tidal Cycles, and Tidal mini-notation. Translation is defined over a
typed common subset. Registering a grammar does not imply that every program in
that grammar has an equivalent in every other language.

The implementation is in
[`crates/neume-foreign/src/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign).

## Translation operation

Every full program view uses this hub type:

```rust,ignore
pub struct ProgramView {
    pub bpm: Option<u32>,
    pub voices: Vec<VoiceView>,
    pub complement: Vec<String>,
}

pub struct VoiceView {
    pub name: String,
    pub bus: String,
    pub body: String,
}
```

Translation performs two checked steps:

```text
parse_view(source_language, source)
emit_view(target_language, program_view)
```

Either step can return `LanguageError::UnencodableComplement`. This is a
normal result when the source contains valid material outside the shared
semantic subset.

## Executable common subset

The stateless full-language views currently share these fields:

| Field | Representation |
| --- | --- |
| Tempo | Integer beats per minute |
| Voice identity | One stable name per voice |
| Bus identity | One identifier per voice |
| Rhythm | One bar of linearly spaced notes and rests |
| Pitch | MIDI pitches 0 through 127 |
| Velocity | A fixed bridge velocity |

Voice bodies in this subset use quoted linear mini-notation, for example
`"c2 ~ e2 g2"` or `"bd ~ sn ~"`. Nested mini-notation, probability,
polyrhythm, target-specific effects, arbitrary Neume expressions, and
target-specific executable structures are outside this stateless subset.

Full views retain voice and bus identity plus program-level complement in
grammar-parsed structural carriers. A voice carrier always uses an empty Neume
body such as `@neume voice bass on synth = ""`. Native notes, rests, timing,
and pitches remain the sole musical authority.

The two retained fields have different semantics:

| Carrier field | Purpose | Foreign runtime effect |
| --- | --- | --- |
| Empty voice sentinel | Neume voice identity and bus metadata | None; the native voice supplies the music |
| `@neume-complement` entry | One unselected Neume program line | None; it is restored by the inverse bridge |

A nonempty complement is accepted when every entry fits safely on one source
line. This preserves the whole `ProgramView` as data, but only the selected
common subset has equivalent foreign behavior. This is distinct from
TidalMini, whose typed complement lives outside its bare source text.

## Capability matrix

| View | Native output | Native edits read back | Important current boundary |
| --- | --- | --- | --- |
| Neume | Neume declarations and expressions | Yes | Owns opaque Neume expressions |
| Lilypond | `\new Voice`, pitches, rests, durations, tempo | Yes | No opaque Neume expressions |
| ABC | Tunes, headers, notes, rests, accidentals, durations | Yes | No arbitrary ABC directives or ornaments in the hub |
| SuperCollider | `TempoClock`, `Pdef`, `Pbind`, `Pseq`, `Rest` | Yes | No `SynthDef`, arbitrary functions, or pattern transforms in the hub |
| Csound | Complete CSD, named instruments, oscillator, score `i` events | Yes | No arbitrary orchestra opcodes or score features in the hub |
| Tidal Cycles | `setcps`, human-named `p` channels, and `s` patterns | Yes | Full mini-notation is accepted; host-level transforms and controls are not |
| TidalMini | Bare mini-notation | Yes, with stateful projection | Source alone has no tempo, voice name, bus, or extra voices |

## Native forms

### Lilypond

Each voice is a real Lilypond context:

```lilypond
\tempo 4 = 120
% @neume voice bass on synth = ""
\new Voice = "bass" { c,4 r4 e,4 g,4 }
```

The label stays human-facing. The structural comment retains independent bus
identity, while notes and rests remain native music tokens. An opaque body such
as `(line |> repeat(4))` is rejected. A bare top-level block such as
`{ c'4 d'4 e'4 }` projects to the documented default `voice_1` on `synth`.

### ABC

Each voice is a separate tune with real ABC note material:

```abc
X:1
T:bass
M:4/4
L:1/4
Q:1/4=120
N: @neume voice bass on synth = ""
K:C
C, z E, G, |
```

`T:` carries the voice name. The `N:` structural carrier retains bus identity
because ABC has no execution bus concept. Its body is empty. The genuine ABC
body remains renderable, and the bridge reads edits to notes, rests,
accidentals, octaves, and lengths from the parsed ABC tree.

### SuperCollider

Each voice is an executable pattern:

```supercollider
TempoClock.default.tempo = 2;
// @neume voice bass on synth = ""
Pdef(\bass, Pbind(
    \dur, Pseq([1, 1, 1, 1], inf),
    \midinote, Pseq([36, 40, 43, 48], inf),
    \amp, 0.2,
    \neumeBus, \synth
)).play;
```

`\neumeBus` is a harmless event key used for reversible bus identity. Pitch
edits in the `\midinote` sequence translate back to Neume. A standalone
`SynthDef` has no equivalent `ProgramView` voice and is rejected.

### Csound

Emission produces a complete CSD with executable named instruments and score
events:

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
</CsScore>
</CsoundSynthesizer>
```

The named instrument preserves the human-facing voice name. The structural
comment retains its bus. Score `p4` is MIDI pitch and `p5` is amplitude.
Editing `p4` changes the translated Neume pitch. An orchestra with no supported
MIDI-pitch score events is rejected.

### Tidal Cycles

Each voice is a real Tidal connection:

```haskell
setcps $ 120 / 60 / 4
-- @neume voice bass on synth = ""
p "bass" $ s "c2 ~ e2 g2"
```

The generated `p` channel keeps the user's voice name. The structural comment
retains its bus and complement without introducing a fake Tidal control. The
bridge recognizes `p` and numbered `d` channels plus the supported pattern
source functions. Tidal emission accepts the full mini-notation language,
including nested and repeated patterns. Host-level transforms and controls are
rejected by the common view. A valid Haskell module with no supported Tidal
connection is not treated as an empty composition.

### TidalMini

Bare Tidal mini-notation contains one visible pattern:

```text
bd ~ sn ~
```

`TidalMiniProjection` pairs this text with a typed complement containing tempo,
voice identity, bus identity, extra voices, declarations, and other program
state. Standalone emission succeeds only for the canonical anonymous drums
voice with no external state.

## Rejection behavior

The following are explicit errors, not lossy success:

- a target cannot execute an opaque Neume expression;
- foreign source parses but contains no supported musical projection;
- a full carrier-backed view receives a voice or bus name that is not a valid
  Neume identifier;
- a native voice name or bus representation disagrees with its structural
  carrier;
- a program-complement entry contains a line break and cannot remain one
  carrier node;
- bare TidalMini would discard program-level state.

Callers should show the `UnencodableComplement` detail to the user and leave
the original source unchanged.

## Grammar and semantic evidence

Panproto grammar evidence, source-byte evidence, and semantic-view evidence are
reported separately. Passing a grammar corpus establishes parser and optic
behavior for that corpus. It does not establish semantic equivalence for all
programs in the source language.

The executable common subset is tested across every full-language pair in
[`e2e_translation.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/tests/e2e_translation.rs).
The same suite verifies native pitch edits, content-free voice sentinels,
one-line program-complement retention, multiline-carrier rejection, and
explicit failure for opaque voice expressions.

## Playback spans

Playback highlighting follows native AST nodes:

- ABC tune and note nodes;
- SuperCollider `Pdef` regions and sounding `\midinote` values;
- Csound named score events and pitch p-fields;
- Lilypond voice blocks and pitch tokens;
- Tidal connections and mini-notation tokens.

The implementation is
[`voice_spans.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-foreign/src/views/voice_spans.rs).

## Dedicated structural file lenses

MusicXML, SMF, and Scala use typed structural codecs rather than the stateless
language-view hub.

| Format | Typed view | Retained boundary |
| --- | --- | --- |
| MusicXML | `ImportedScore` and structural projection | Original bytes retained as complement |
| SMF | `ImportedScore` | Controllers and other unselected events remain outside the typed view |
| Scala SCL | `ScalaScaleView` | Comments and layout canonicalized |

## See also

- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Explanation: foreign bridges as partial semantic lenses](../explanation/foreign-bridges.md)
- [Explanation: playback highlighting](../explanation/playback-highlighting.md)
