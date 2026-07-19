# Bus targets and routing

A `bus` declaration binds a name to a *target*: the destination where the bus's events flow. Targets fall into two families: synthesis targets (the built-in synth, or a CLAP / VST3 plugin) and routing targets (external MIDI, OSC, CV, or a device profile).

This page covers the seven target forms plus the routing surface (`send`, `route`, `group`).

## Target forms

```text
bus NAME [@ KEY=VAL,...] : <target>
bus NAME = EXPR                             -- the projection form (see below)
```

The optional `@ KEY=VAL,...` attribute block lives between the name and the colon. Common attributes:

| Attribute | Meaning |
| --- | --- |
| `ch=N` | Pin to MIDI channel `N` (1-16). |
| `vel=N` | Default velocity for events on this bus. |
| `latency_ms=N` | Override the bus's render latency. |

### `synth`

```neume
bus drums : synth                       -- default preset
bus pad   : synth 'warm_pad'            -- named preset
bus drums @ ch=10 : synth 'default'     -- on MIDI channel 10 (the drum channel)
```

Routes the bus through the built-in synth. The optional preset string is one of the names in [Reference: built-in synth presets](./synth-presets.md). Without a preset, the bus uses the channel's default voice (set at engine init).

The built-in synth listens for the magic `ch=10` attribute: any bus on channel 10 is interpreted as drums (routed through `crates/neume-synth/src/drums.rs`, regardless of the named preset). Other channels go through the channel's tonal voice.

### `vst3`

```neume
bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet 5 V.vst3'
bus prophet : vst3 '/path' plugin 'Prophet5' preset 'Lead 1'
```

Loads a VST3 plugin from the given path. Optional `plugin 'CLS'` selects a specific plugin class inside the bundle (a VST3 bundle can contain multiple plugins); `preset 'NAME'` loads a named preset on instantiation.

The hosting runs in-process through the `vst3` crate; see [How-to: host CLAP and VST3 plugins](../how-to/host-plugins.md). Plugin parameters are reachable via `param BUS.PARAM_NAME = EXPR` and through the TUI's plugin pane (F9).

### `clap`

```neume
bus drum_machine : clap '/Library/Audio/Plug-Ins/CLAP/DrumMachine.clap'
bus drum_machine : clap '/path' plugin 'com.foo.DrumMachine' preset 'Pattern A'
```

Same shape as `vst3` but for CLAP plugins. Hosted in-process through [`clack-host`](https://github.com/prokopyl/clack).

### `midi`

```neume
bus ext : midi 'IAC Driver Bus 1'
```

Sends the bus's MIDI events out through the named external MIDI port. The string is matched case-insensitively as a substring against available output ports; the first match wins. Use `neume midi list-outputs` to enumerate available ports.

### `osc`

```neume
bus osc_out : osc '/synth/cutoff'
```

Sends events as OSC messages to the given address. Each event becomes one OSC bundle with `[start_tick, duration_ticks, pitch, velocity]` as float arguments. The OSC destination host:port is set globally (see [Reference: project format](./project-format.md)).

### `cv`

```neume
bus cv1 : cv pin1
bus cv2 : cv pin2
```

Sends events as control-voltage values out a named CV pin (when a CV-capable interface is configured at runtime). Each event's pitch maps to a 1V/octave voltage; velocity maps to a separate gate / trigger pin.

### `device`

```neume
bus dt_out : device 'elektron.digitakt_ii'
```

Resolves the bus through a device profile (a TOML file under `devices/` or registered programmatically). The profile carries port assignments, CC tables, and channel layout; see [Reference: device profiles](./device-profiles.md).

Combine with a separate `device` declaration to override profile attributes:

```neume
device dt = elektron.digitakt_ii { channel=1, latency_ms=2 }
bus dt_out : device 'elektron.digitakt_ii'
```

## Projection form

```text
bus NAME = EXPR
```

The bus *is* the output of an expression, typically a lens chain over another bus or a stack of buses. Useful for creating named sub-mixes or post-effect taps:

```neume
bus drums : synth 'default' @ ch=10
bus master = drums |> bus_comp
```

Projection buses are pure derivations; you cannot route events directly to them. They sit downstream of their source bus.

## Sends

### Send declaration

```text
send NAME : <effect> KW=V ...
```

Declares an FX return slot:

```neume
send room : reverb decay=2.2 damping=0.50 mix=1.0
send slap : delay  time=0.369 feedback=0.40
```

Each effect's parameter names are documented in [Reference: DSP effects](./dsp-effects.md).

### Send route

```text
send SOURCE -> TARGET [amount=DB] [mode=pre|post]
```

Routes a bus, voice, group, or another send into a target. The target is usually a previously-declared `send`:

```neume
send drums -> room amount=-18
send drums -> bus_comp amount=0
```

`amount` is the level in dB (default 0 = unity). `mode` is `pre` (pre-fader) or `post` (post-fader, default).

## Groups

```text
group NAME { MEMBER ... } [volume DB] [pan X] [mute] [solo]
group NAME submix { MEMBER ... } [volume DB] [pan X]
```

A VCA-style group: a shared fader and pan applied to its members. `submix` is the explicit keyword. Members are voice names, bus names, or other groups.

```neume
group drums_mix submix { hat_closed clap shaker } volume -17 pan 0.0
group bass      submix { sub } volume -9 pan 0.0
```

## Parameter mapping

```text
param HOST.PARAM_NAME = EXPR
```

Maps a value or modulator to a host parameter. `HOST` is a voice, bus, send, or group. `PARAM_NAME` is the parameter on the host (a synth field, a plugin parameter, a send mix amount, ...).

```neume
param pad.'Cutoff'  = lfo(rate=0.061, depth=0.020, center=0.040)
param sub.gain      = lfo(rate=2.033, depth=0.18, center=0.74, shape=saw)
param prophet.'Resonance' = 0.5
```

When the parameter is named with non-identifier characters (quotes, slashes), wrap in single-quoted string literal: `param send.'Dry/Wet' = 0.32`.

## See also

- [Reference: declarations](./declarations.md) for the full statement grammar.
- [Reference: DSP effects](./dsp-effects.md) for effect parameter signatures.
- [Reference: built-in synth presets](./synth-presets.md) for synth target presets.
- [Reference: device profiles](./device-profiles.md) for device profile schema.
