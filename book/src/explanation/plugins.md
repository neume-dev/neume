# Hosting external VST3 / CLAP instruments

neume's live runtime can host external audio-plugin instruments
alongside the built-in synth. Plugin instruments are declared as
buses, addressed by voices the same way the built-in synth is, and
driven by per-block parameter automations written directly in the
DSL. This chapter walks through the full end-to-end loop for a real
plugin, using Arturia Prophet 5 V as the running example.

## Declaring a plugin-instrument bus

A plugin-instrument bus pairs a path to a `.vst3` bundle (or `.clap`
dylib) with a selector. The selector may be the plugin's display
name or its stable id (VST3 TUID, CLAP plugin id). Class id is the
deterministic choice and is what the runtime stores internally.

```neume
bus prophet : vst3 '/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3' \
                  plugin '41727475-4156-4953-5052-4F3550726F63'
```

Voices then route to the bus by name, exactly as they would for a
built-in synth bus:

```neume
voice soprano on prophet = "a4 c5 e5 a5"
```

When multiple voices share the same plugin bus, the runtime opens a
single plugin host and dispatches every voice's notes into it on the
same MIDI channel. The plugin's own polyphony engine then mixes the
voices together. This is what makes polyphonic textures like fugues
audible through one instance of Prophet 5.

## Discovering plugin classes and parameter names

The `neume plugin-list` subcommand prints every plugin class inside
a bundle as `<id>\t<name>\t<vendor>\t<category>`:

```text
$ neume plugin-list "/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3"
neume plugin-list: /Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3 (VST3, 1 class)
41727475-4156-4953-5052-4F3550726F63	Prophet-5 V	Arturia	Audio Module Class
```

`neume plugin-params` instantiates the host, activates it, and prints
each parameter as `<id>\t<name>\t<min>..<max>\t<default>\t<flags>`:

```text
$ neume plugin-params "/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3" \
                      41727475-4156-4953-5052-4F3550726F63
neume plugin-params: ... `Prophet-5 V` (vendor `Arturia`) at 48000 Hz / block 128 -> 2681 parameters
0	VCO 1 Frequency	0..1	0.4	automatable,stepped
1	VCO 1 Pulse Width	0..1	0.49489796	automatable
...
20	Filter Frequency	0..1	1	automatable
21	Filter Resonance	0..1	0	automatable
24	Filter Envelope Modulation	0..1	0.5	automatable
...
```

The full Prophet 5 V parameter list captured this way is checked in
at `examples/dsl/fugue_a_minor_prophet5_params.txt`. Use the same
introspection for any other VST3 or CLAP instrument you want to host.

## Writing parameter automations

A `param <bus>.<name> = <expr>` statement binds a per-block evaluator
to one plugin parameter. The right-hand side is one of:

- a numeric literal: a constant value held throughout playback;
- `lfo(rate=<hz>, depth=<0..1>, center=<0..1>, shape=<symbol>)`: a
  per-block low-frequency oscillator;
- `ramp(from=<v0>, to=<v1>, over=<seconds>, repeat=<bool>)`: a
  linear sweep that can optionally wrap.

Parameter names with spaces are quoted with single quotes. The
example fugue at `examples/dsl/fugue_a_minor_prophet5.neu` uses
three real Prophet 5 V parameters:

```neume
param prophet.'Filter Frequency'            = lfo(rate=0.125, depth=0.35, center=0.55)
param prophet.'Filter Resonance'            = ramp(from=0.1, to=0.55, over=63)
param prophet.'Filter Envelope Modulation'  = lfo(rate=0.0625, depth=0.30, center=0.55)
```

The runtime samples each evaluator at the start of every audio block
and emits a VST3 `IParameterChanges` point so the plugin sees the
value interpolated to the block's first sample.

## Mixing plugin output through the master bus

Plugin-instrument output goes through the same mixer the built-in
synth uses. Each track has the usual volume / pan / mute / solo /
send controls; the plugin's stereo output is the track's audio
source, replacing the built-in synth's contribution. Multi-output
plugins are supported: the runtime renders the main (bus 0) output
into the track buffer and discards any auxiliary buses.

The host queries `IComponent::getBusCount` during activation and
sizes `ProcessData::inputs` / `ProcessData::outputs` to match. Pure
instrument plugins (no audio input) receive `numInputs = 0` and a
null input pointer; effect plugins receive the live track's input.
`setBusArrangements` configures every audio bus as stereo at host
load time so plugins like Prophet 5 V can initialise their internal
rebufferizers correctly.

## MIDI CC, pitch bend, and pressure routing

VST3 splits MIDI continuous controllers from note events: notes flow
through `IEventList`, while CCs, pitch bend, and channel pressure
arrive on the parameter automation channel (`IParameterChanges`) as
plugin-parameter writes. The mapping between the MIDI source and the
parameter id is owned by the plugin and queried through
`IMidiMapping::getMidiControllerAssignment(busIndex, channel,
controllerNumber, &paramID)`.

The neume host queries `IMidiMapping` immediately after the plugin's
edit controller is alive and walks every `(channel 0..15,
controllerNumber 0..127 + kPitchBend + kAfterTouch +
kCtrlPolyPressure)` triple, caching the returned parameter ids in a
lock-free table. At process time, inbound `PluginEvent::Cc`,
`PluginEvent::PitchBend`, `PluginEvent::ChannelPressure`, and
`PluginEvent::PolyAftertouch` events are looked up in the table and
turned into `IParamValueQueue` entries at the correct sample offset
with the documented normalisation:

- MIDI CC: `value / 127.0`.
- 14-bit pitch bend (`-8192..=8191`): mapped to `[0, 1]` with the
  signed value offset to `[0, 16383]` and divided by 16383. Centre
  (signed 0, raw 8192) is exactly `0.5`.
- Channel pressure: `value / 127.0`.
- Polyphonic aftertouch: routed both through `IEventList` as a
  `kPolyPressureEvent` and through the parameter table when the
  plugin exposes a `kCtrlPolyPressure` mapping.

CCs that the plugin does not advertise are dropped silently; this is
the documented VST3 contract. The TUI command `:plugin-midi-map
TRACK` prints the resolved mapping table so operators can see at a
glance which CCs the plugin honours and which parameters they target.

## Putting it together: render the fugue

End-to-end command line for the running example:

```text
neume plugin-list  "/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3"
neume plugin-params "/Library/Audio/Plug-Ins/VST3/Prophet-5 V.vst3" \
                    41727475-4156-4953-5052-4F3550726F63
neume parse        examples/dsl/fugue_a_minor_prophet5.neu
neume play         examples/dsl/fugue_a_minor_prophet5.neu
neume play         examples/dsl/fugue_a_minor_prophet5.neu \
                   --render-to /tmp/fugue_prophet.wav
```

`neume play` without `--render-to` opens the system audio device and
plays through to the end of the arrangement, with live tick / peak
meters printed once per second. With `--render-to`, the runtime
renders the same program offline at 48 kHz into a 16-bit stereo WAV
without opening any audio device, which is the path the test suite
uses to verify that example programs produce non-trivial audio.
