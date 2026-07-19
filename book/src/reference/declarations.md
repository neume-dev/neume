# Declarations

Top-level statements that introduce a named entity into the program. Each form below shows the syntax skeleton and the role of every field. The authoritative grammar is [`crates/neume-grammar/grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js).

## theory

```text
theory AXIS : VALUE
```

Registers a per-axis recipe choice for the program. `AXIS` is an identifier (`pitch`, `rhythm`, `groove`, `motif`, `form`, `control`, `space`, `timbre`, `interaction`). `VALUE` is a recipe name (an identifier). The semantic-check pass verifies the recipe exists in the registry.

```neume
theory pitch  : dorian
theory rhythm : four_on_floor
```

## bus

Two forms:

```text
bus NAME [@ KEY=VAL,...] : TARGET
bus NAME = EXPR
```

The first binds the bus to an external target (synth preset, plugin, MIDI port, OSC address, CV pin, device profile). The optional `@ KEY=VAL,...` attribute block sets channel / velocity / other key-value attributes. Targets: see [Reference: bus targets](./bus-targets.md).

The second form is the *projection*: the bus is the output of an expression (typically a lens chain over another bus, e.g. `bus master = drums |> humanize(4, 3)`).

```neume
bus drums @ ch=10 : synth 'default'
bus sub : synth 'deep_bass'
bus master = drums |> bus_comp
```

## voice

```text
voice NAME on BUS = EXPR
```

`NAME` and `BUS` are identifiers; `EXPR` is the pattern body. The schedule pass evaluates `EXPR` into a `Pattern<MidiEvent>` and routes it to the named bus.

```neume
voice kick on drums = "bd ~ bd ~"
voice sub  on sub   = sub_phr |> sub_groove
```

## section

```text
section 'NAME' bars LO..HI [voices SELECTOR] [strategy ID] [scene ID] [intensity EXPR]
                          [theory ID : EXPR] [click on|off]
section 'NAME' cycles LO..HI ...
section 'NAME' gongans LO..HI ...
section 'NAME' free ...
```

`SELECTOR` is `all` or `[VOICE_NAME, ...]`. `cycles` and `gongans` are non-bar-grid range types (for cyclic / Indonesian time grids). `free` is a rangeless section (used when the timeline is improvised).

Optional modifiers attach metadata. `strategy ID` and `scene ID` are name slots the TUI's improv mode reads. `intensity EXPR` is a numerical value the mixer or arrangement-level dynamics reach for. `theory ID : EXPR` overrides one axis's theory within the section. `click on|off` toggles the metronome for this section.

```neume
section 'intro'   bars 0..8   voices all
section 'main'    bars 56..96 voices all   intensity 0.85
section 'bridge'  bars 96..104 voices [kick, sub]   theory rhythm: triplet
```

## loop

```text
loop 'NAME' [voices SELECTOR]
```

A session-view launchable cell. Loops launch in improv mode through the scene grid; they repeat until stopped.

```neume
loop 'A' voices [kick, snare, hat]
loop 'B' voices all
```

## let

```text
let NAME = EXPR
```

Binds a name to a value at file scope. Used to factor out reusable patterns, lens chains, or chord voicings.

```neume
let kick_pat = "bd ~ bd ~"
let dm7 = ("57" || "60" || "65" || "69")
```

## lens

Two forms.

**Short form**:

```text
lens NAME = EXPR
```

The expression is a lens-valued expression; typically `__in__ |> ...` to compose existing lenses into a new one.

```neume
lens micropocket = __in__ |> swing(7, 16) |> humanize(4, 3) |> velocity_arc(0, 16, 10, 0.82)
```

**Long form**:

```text
lens NAME : SOURCE_SORT -> TARGET_SORT where
  PATTERN_LHS -> PATTERN_RHS
  ...
  complement
    LINE
    ...
```

The long form defines a bridge lens between two sorts (typically two tradition-specific schemas), with rewrite rules between patterns and a `complement` clause listing information the lens carries through as a side-channel. The semantic-check pass validates the GetPut / PutGet / PutPut laws against the rule set.

## import / export / module

```text
import 'path'
import 'path' as ALIAS
import a.b.c

export A, B, C

module NAME [(PARAMS)] [extends OTHER] [exports A, B, ...] where
  ...
```

Modules group related declarations. `extends OTHER` pulls in another module's bindings; `exports A, B, ...` restricts what the module re-exports.

## record

```text
record NAME where
  FIELD_NAME : SORT
  ...
```

Defines a structural record type. `SORT` is a sort expression (an identifier, qualified identifier, or sort index like `Pattern[MidiEvent]`).

```neume
record Note where
  pitch : Int
  velocity : Int
  duration : Ticks
```

Records are constructed with the literal form `Name { field = value, ... }`.

## mod (modulation source)

```text
mod NAME = lfo KW=V ...
mod NAME = env KW=V ... [trigger EXPR]
mod NAME = env.follow EXPR KW=V ...
mod NAME = cc N
mod NAME = EXPR
```

Declares a named modulation source. Used as the RHS of `param X = NAME` to apply the modulator to a parameter.

## send (declaration form)

```text
send NAME : <effect> KW=V ...
```

Declares an FX send (a named return slot). The effect's keyword arguments map directly onto the effect's `Params` struct in [`crates/neume-dsp/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-dsp).

```neume
send room : reverb decay=2.2 damping=0.50 mix=1.0
send slap : delay  time=0.369 feedback=0.40
```

See [Reference: DSP effects](./dsp-effects.md) for every effect's signature.

## send (route form)

```text
send SOURCE -> TARGET [amount=DB] [mode=pre|post]
```

Routes a source bus, voice, group, or another send into a target. `amount=DB` is the level in dB (default 0); `mode=pre|post` selects pre-fader or post-fader (default post).

```neume
send drums_mix -> room amount=-18
send keys -> bus_comp amount=0
```

## group

```text
group NAME { VOICE_OR_BUS ... } [volume DB] [pan X] [mute] [solo]
group NAME submix { VOICE_OR_BUS ... } [volume DB] [pan X]
```

A VCA-style group: applies a shared fader and pan to a list of members. `submix` is the explicit keyword for clarity. `mute` / `solo` flag the group.

## param (mapping)

```text
param HOST.PARAM_NAME = EXPR
```

Maps a value or modulator to a host parameter. `HOST` is a voice name, bus name, or send name; `PARAM_NAME` is the parameter on that host (e.g. `'Cutoff'`, `gain`, `drum_drive`). `EXPR` is a constant or a modulator (`lfo`, `env`, `cc`).

```neume
param pad.'Cutoff' = lfo(rate=0.061, depth=0.020, center=0.040)
param sub.gain     = lfo(rate=2.033, depth=0.18, center=0.74, shape=saw)
```

## scene

```text
scene 'NAME' = ACTION, ACTION, ...
```

Actions: `mute [VOICES]`, `unmute [VOICES]`, `unmute all`, `TARGET = VALUE`. Scenes are TUI-improv-mode-launchable; see [Reference: TUI](./tui.md).

```neume
scene 'A' = mute [kick], unmute [hat]
```

## device

```text
device NAME = profile.path { KW=V, ... }
```

Binds a device profile (loaded from a TOML file under `devices/`) to a name with optional override kwargs.

```neume
device dt2 = elektron.digitakt_ii { channel=1, latency_ms=2 }
```

See [Reference: device profiles](./device-profiles.md).

## surface / mapping

```text
surface NAME
  layout EXPR
  control_protocol 'PROTOCOL'
  caps EXPR
mapping NAME :=
  sensor_pat -> target
  on press sensor : action
  on hold sensor MS ms : action
```

Hardware controller surface description. `layout` is a controller grid expression (e.g. `grid_8x8`); `control_protocol` names the protocol; `caps` is a list of capabilities the controller supports. The mapping declares per-sensor actions.

## cue / on cue

```text
cue 'NAME' = EXPR
on cue 'NAME' : EXPR
```

Cues are named triggers; `on cue ... :` defines a handler that fires when the named cue is triggered. Used for live-set sectioning.

## constraint

```text
constraint NAME(ARG, ...) = EXPR
```

A boolean expression over the program; used by the constraint-check pass to flag invalid voicings or scheduling conflicts.

## album

```text
album NAME = [TRACK, TRACK, ...]
```

Groups several tracks into an album-level structure. Used by `neume export` to produce multi-track outputs.

## improv kernel

```text
improv kernel KIND on VOICE [, VOICE] [SEED] where
  state STATE_VAR = INITIAL
  ...
  handler PATTERN -> EXPR
  ...
```

Declares an improv kernel: a stateful free-monad evaluator that the runtime can advance to generate new patterns. See [Reference: effect families](./effect-families.md).

## input / route (MIDI input)

```text
input NAME : midi 'PORT' [channel K]

route SOURCE [note RANGE | cc N [channel K]] -> TARGET
```

`input NAME : midi 'PORT'` opens an external MIDI port at runtime. `route SRC [filter] -> TGT` routes incoming events from a source through an optional filter (note range, CC number) to a target (host parameter, scene, launch command, bus).

## zoom

```text
zoom <selector> where
  BODY
```

Restricts a block of statements to a subset of the program (a specific voice, a section's bar range, a specific lens chain), used for parameter automation and analysis at a sub-program level.

## macro

```text
macro NAME = EXPR
macro NAME(PARAMS) = EXPR

macro NAME controls
  TARGET LO..HI [unit]
  ...
```

The first two forms define an inline macro expanded at parse time. The third declares a macro with control inputs (a parametric macro that takes runtime values).

## hook (directive form)

```text
@on_load
  BODY
@on_save
  BODY
@on_export
  BODY
@on_compile
  BODY
```

Lifecycle hooks. See [Reference: directives](./directives.md).

## See also

- [Reference: grammar](./grammar.md)
- [Reference: expressions](./expressions.md)
- [Reference: bus targets](./bus-targets.md)
- [Reference: DSP effects](./dsp-effects.md)
