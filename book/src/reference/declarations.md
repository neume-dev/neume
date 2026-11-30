# Declarations

A *declaration* gives the rest of a program something to refer to. For
example, we can declare a voice named `bass` and use that name later in a
section. The forms below show what each top-level declaration accepts.
[Grammar](grammar.md)

## theory

```text
theory AXIS : VALUE
```

Registers a per-axis recipe choice for the program. `AXIS` is an identifier (`pitch`, `rhythm`, `groove`, `motif`, `form`, `control`, `space`, `timbre`, `interaction`). `VALUE` is a recipe name (an identifier). The semantic-check pass verifies the recipe exists in the registry.

```neume
theory pitch  : dorian
theory rhythm : four_on_floor
```

A rhythm recipe supplies both cycle structure and pulse unit. For example,
`four_on_floor` is sixteen sixteenth-note pulses, so its cycle occupies one
4/4 bar; `hindustani_teental` is sixteen quarter-note matras, so its complete
cycle is longer. `@bars` controls the arrangement horizon and never changes
the duration of either pulse.

## instrument and percussion

Use typed declarations for built-in sound sources:

```text
instrument NAME = synth [:PRESET]
percussion NAME = kit [:PRESET]
```

```neume
instrument bass = synth :deep_bass
percussion drums = kit :default
```

Both declarations introduce a routable name. `instrument` is pitched and
participates in the active `@scale` and `@tuning`; `percussion` is unpitched
and selects the drum realization path without relying on a magic channel
number. The preset is a registry symbol and defaults to `:default`.

## bus

Two forms:

```text
bus NAME [@ KEY=VAL,...] : TARGET
bus NAME = SOURCE [|> STEP ...]
```

The first binds the bus to an external or explicitly configured target
(plugin, MIDI port, OSC address, CV pin, device profile, or a synth with
manual attributes). The optional `@ KEY=VAL,...` attribute block sets channel
/ velocity / other key-value attributes. Prefer the typed declarations above
for ordinary built-in synths and kits. Targets: see
[Reference: bus targets](./bus-targets.md).

The second form is a projection from an earlier bus. It can add pattern
transforms and audio inserts. [Projection form](bus-targets.md#projection-form)

```neume
bus keys : synth 'default'
bus shaped = keys |> compressor(ratio=4) |> limiter
```

## voice

```text
voice NAME on TARGET = EXPR
voice NAME with synth [:PRESET] = EXPR
voice NAME with kit [:PRESET] = EXPR
```

`NAME` and `TARGET` are identifiers; `EXPR` is the pattern body. The schedule
pass evaluates `EXPR` into a `Pattern<MidiEvent>` and routes it to the named
instrument, percussion target, or bus. The `with` form declares a private
target inline; use it when no other voice, send, or parameter mapping needs to
name that target.

```neume
voice kick on drums = "bd ~ bd ~"
voice sub  on sub   = sub_phr |> sub_groove
voice guide with synth :pluck = "c4 e4 g4 c5"
```

## voices from … using roles

```text
voices from EXPR using roles :SCHEME
  role :ROLE [as VOICE] on TARGET
  ...
```

This declaration evaluates its source once and wires multiple registered role
projections from it. It is the canonical spelling for complementary parts:

```neume
instrument polos = synth :default
instrument sangsih = synth :default

let figure = "60 62 64 65 67 69 71 72"
voices from figure using roles :kotekan_polos_sangsih
  role :polos on polos
  role :sangsih on sangsih
```

`as` is useful when the voice name should differ from the registered role.
The declaration desugars to ordinary role transforms without copying or
discarding the role-scheme abstraction.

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

Binds a name to a value at file scope. Used to factor out reusable patterns,
transform chains, or package-defined structural values.

```neume
let kick_pat = "bd ~ bd ~"
```

For structural harmony, bind the result of a tonal-package constructor such as
`chord_symbol('Dm7')`; a parallel MIDI-number stack is a realized pattern, not
the chord's semantic definition.

## transform

Two forms.

**Short form**:

```text
transform NAME = EXPR
```

The expression is a transform-valued expression; typically `__in__ |> ...` to compose existing transforms into a new one.

```neume
transform micropocket = __in__ |> swing(7, 16) |> humanize(4, 3) |> velocity_arc(0, 16, 10, 0.82)
```

**Long form**:

```text
transform NAME : SOURCE_SORT -> TARGET_SORT where
  PATTERN_LHS -> PATTERN_RHS
  ...
  complement
    LINE
    ...
```

The long form defines a typed one-way bridge transform between two sorts
(typically two tradition-specific schemas), with rewrite rules between
patterns and a `complement` clause naming source information not emitted by
the rewrite. The semantic-check pass validates recoverability, complement
disjointness, and single-use rebinding. It does not claim the bidirectional
GetPut / PutGet / PutPut laws.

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

File imports search the importing directory first, then the configured
module roots in order. In each directory, `import 'rhythm'` tries `rhythm`
before `rhythm.neu`. Bindings enter the surrounding scope under their
declared names. `export` selects the named bindings an imported file
exposes. An open file exposes all of its bindings. Lifecycle hooks belong
to the entrypoint composition.

Native imports follow filesystem realpaths for source identity and nested
lookup. A host can also supply an in-memory project snapshot with
`ProjectModuleSource`. Its paths use slash-separated names. For example,
an import of `../rhythm` from `scores` can resolve `rhythm.neu` at the
project root. Absolute paths, drive names, and paths that leave the project
produce an import error. The snapshot accepts up to 512 module files and
512 ordered search roots, with 4 MiB of module text in total and paths
up to 1,024 UTF-8 bytes long. Both sources use the same export and cycle
checks. [Import resolver](https://github.com/neume-lang/neume/blob/main/crates/neume-dsl/src/resolver.rs)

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

Declares an FX send (a named return slot). The effect's keyword arguments map directly onto the effect's `Params` struct in [`crates/neume-dsp/`](https://github.com/neume-lang/neume/tree/main/crates/neume-dsp).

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
param sub.gain     = lfo(rate=2.033, depth=0.120000, center=0.493333, shape=saw)
```

LFO coordinates are normalized to the target parameter range. Since synth
gain spans `0.0..1.5`, the second mapping realizes direct gain
`0.56..0.92`. See [Expressions](./expressions.md#modulation-sources).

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

Restricts a block of statements to a subset of the program (a specific voice, a section's bar range, a specific transform chain), used for parameter automation and analysis at a sub-program level.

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

The host evaluates the applicable blocks when it accepts a compile, load,
save, or export. [Lifecycle hooks](directives.md#lifecycle-hooks)

## fx

```neume
voice lead with synth :pluck = "c4 e4 g4 e4"
fx lead : compressor threshold_db=-14 ratio=2
fx lead : saturator drive_db=6
```

`fx TRACK : EFFECT KW=VALUE ...` inserts a processor on the named track
before its fader. Several declarations append in source order. See the
[DSP reference](dsp-effects.md#effect-chain) for supported insert kinds.

## See also

- [Reference: grammar](./grammar.md)
- [Reference: expressions](./expressions.md)
- [Reference: bus targets](./bus-targets.md)
- [Reference: DSP effects](./dsp-effects.md)
