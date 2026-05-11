# Devices, surfaces, and mappings; fine-grained typing

A *device* in neume is anything that produces or consumes
information at the boundary of the runtime: a Launchpad pad, an
Elektron Digitakt sequencer, an ES-9 CV pin, an audio input, a
camera doing pose estimation, another neume runtime over a network.
The DSL treats every one of them uniformly through a single
**device-sort taxonomy**.

This page is the normative spec for the taxonomy and for the
`bus` / `device` / `surface` / `mapping` forms that consume it.

## 1. The taxonomy

There is one root sort, `Device`, and a fixed set of *device sorts*
underneath it.  Each device sort is a sub-Theory of `Devices.Core`
that adds the sensors/actuators characteristic of that sort.  All
sub-theories extend a small *capability lattice*:

```
Device
├── input              produces events / signals into the runtime
│   ├── DiscreteInput  buttons, pads (bool / one-shot / velocity)
│   ├── ContinuousInput knobs, faders, sliders, joysticks (Real ∈ [0,1])
│   ├── PositionalInput X-Y pads, touchscreens, IMU (Real² / Real³)
│   ├── TimedInput      MIDI-clock-synced input streams
│   └── StreamInput     audio, MPE per-note channels, OSC bundles
├── output             consumes events / signals from the runtime
│   ├── DiscreteOutput pad LEDs, scribble-strip LEDs
│   ├── ContinuousOutput motor faders, haptic actuators
│   ├── DisplayOutput   text/image scribbles, screens
│   ├── AudioOutput     MIDI/OSC/CV audio events
│   └── StreamOutput    audio streams, video out
├── stateful           devices with internal addressable memory
│   ├── PatternMemory  Elektron pattern slots, MPC sequences
│   ├── Slots          clip slots (Ableton), scenes, banks
│   └── ParamLock      Elektron-style per-step parameter locks
└── network            non-physical "devices"
    ├── OscEndpoint    OSC over UDP / TCP
    ├── MidiPort       MIDI 1.0 or MIDI 2.0 port
    ├── LinkClock      Ableton Link master/follower
    └── PeerRuntime    another neume runtime (panproto over network)
```

A real device implements *one or more* of those sorts.  A Launchpad
is `DiscreteInput × DiscreteOutput × MidiPort` (an 8×8 grid of pads
with RGB feedback, over MIDI).  An Elektron Digitakt is
`DiscreteInput × ContinuousInput × DisplayOutput × PatternMemory ×
ParamLock × MidiPort × AudioOutput`; a much richer record.  Each
sort is independent, so the *intersection* of capabilities is what
the runtime can address.

This is exactly the **structural-subtyping / row-polymorphism**
encoding from PL: a device's type is the record of capabilities it
implements; a mapping requires a sub-record; a binding is well-typed
iff every requested capability is present.

## 2. Device declarations

Every concrete device is declared as an instance of a profile:

```neu
device dt = Devices.Elektron.Digitakt {
    midi_port  : 'Digitakt'          # MIDI in/out port name
    audio_port : 'Digitakt'          # USB-audio class-compliant port
    serial     : 'EDT-2-2317-0042'   # optional unique id
}

device launch = Devices.Novation.LaunchpadProMk3 {
    midi_port : 'Launchpad Pro MK3'
}

device es9 = Devices.ExpertSleepers.Es9 {
    audio_port : 'ES-9'
    pin_layout : :default
}
```

The `Devices.<Vendor>.<Model>` namespace lives in the
the `neume-devices` crate directory; each device profile is a small
file declaring which device sorts the model implements and how its
control surface maps onto each one.  Adding a new device is one new
file, no DSL change.

## 3. Bus declarations and capability projection

A `bus` is the sub-record of a device's capabilities the user wants
to expose under a name.  The DSL infers the bus's sort from the
projection:

```neu
bus drums   = dt.audio_out                            # AudioOutput
bus seq     = dt.pattern[2]                           # PatternMemory slot 2
bus dt_grid = dt.grid[0..3, 0..3]                     # 4x4 sub-grid (DiscreteInput)
bus cv1     = es9.cv[1]                               # ContinuousOutput (CV pin)
bus pads    = launch.grid                             # DiscreteInput
bus knobs   = launch.row(:control_top)                # ContinuousInput
```

Bus sorts compose via the same algebra as the device taxonomy; a
`bus` of sort `DiscreteInput × ContinuousInput` (a sub-grid of pads
plus a row of knobs) is a single value.

## 4. Mappings

A `mapping` is a *natural transformation* from a device's sensor
sort to a parameter sort (denotational-design §4).  The DSL gives
one uniform form for every device sort:

```neu
mapping launch =
    grid 0..7, 0..7 -> scene_grid
    knob 1          -> intensity
    knob 2          -> elec.bass.cutoff
    pad  64         -> scene 'minimal'
    on press pad 8  : kernel.lead.branch

mapping dt =
    pattern[1..16]  -> section[1..16]                 # device-pattern → section
    knob :param[1]  -> kernel.lead.density
    encoder :tempo  -> tempo                          # bidirectional
    out_audio       -> drums                          # device → bus

mapping es9 =
    cv[1] -> intensity (range :unipolar)
    cv[2] -> kernel.lead.surprise (range :bipolar)
    cv[8] -> tempo
```

The same `->` operator binds:

- a *DiscreteInput pad* to a `scene` switch,
- a *ContinuousInput knob* to a `Real` parameter,
- a *PatternMemory slot* to a `Section`,
- a *ContinuousOutput CV pin* to a `Real` source,
- a *DisplayOutput* to a `string` template.

The mapping rule's left side is a sensor expression; the right side
is anything of the appropriate parameter sort.  `range`, `curve`,
`smoothing`, `quantize` are optional modifiers on the arrow.

## 5. The capability lattice as a sort hierarchy

Sub-typing is by *capability containment*:

    LaunchpadProMk3 ≤ DiscreteInput × DiscreteOutput × MidiPort
    Digitakt        ≤ DiscreteInput × ContinuousInput × DisplayOutput
                       × PatternMemory × ParamLock × MidiPort × AudioOutput
    Es9             ≤ ContinuousOutput × ContinuousInput × StreamOutput

A `mapping` requires only the sub-record it actually addresses, so
"swap your Launchpad for any other 8×8 grid + 8-knob device" is a
typed, mechanical move: the mapping continues to type-check against
the sub-record `DiscreteInput[8×8] × ContinuousInput[8]`.

## 6. The full device-sort table

A non-exhaustive but representative list of devices keyed by their
sort signatures:

| Vendor / model | sort signature |
|---|---|
| Novation Launchpad family (X, Mini, Pro, Pro Mk3) | `DiscreteInput[8×8] × DiscreteOutput[8×8] × MidiPort` |
| Ableton Push 1/2/3 | `DiscreteInput[8×8] × ContinuousInput[8] × DisplayOutput × MidiPort` |
| Native Instruments Maschine | `DiscreteInput[4×4] × ContinuousInput[8] × DisplayOutput × MidiPort` |
| monome grid (64/128/256) | `DiscreteInput[grid] × DiscreteOutput[grid] × OscEndpoint` |
| Elektron Digitakt / Digitone / Syntakt | `DiscreteInput × ContinuousInput × DisplayOutput × PatternMemory × ParamLock × MidiPort × AudioOutput` |
| Elektron Octatrack | `…` + `Slots[8]` (cue/track) + `StreamInput` (sampler) |
| Roland MC-707 / Akai MPC | `DiscreteInput × ContinuousInput × DisplayOutput × PatternMemory × Slots × MidiPort × AudioOutput` |
| Akai MPK / NI Komplete Kontrol | `DiscreteInput × ContinuousInput × Keyboard × MidiPort` |
| Mackie Control / Behringer X-Touch | `DiscreteInput × ContinuousOutput[motor_faders] × DisplayOutput × MidiPort` |
| ROLI Seaboard / Lightpad / MPE controller | `PositionalInput[per_finger] × MidiPort` (MIDI 2.0 / MPE) |
| Akai EWI / Sylphyo / wind controller | `ContinuousInput × MidiPort` |
| Foot pedal (expression / sustain) | `ContinuousInput / DiscreteInput × MidiPort` |
| Game controller (XInput / PS) | `DiscreteInput × ContinuousInput × PositionalInput[2D]` |
| TouchOSC / generic OSC | `DiscreteInput × ContinuousInput × PositionalInput × OscEndpoint` |
| Phone / IMU | `PositionalInput[3D] × OscEndpoint` |
| Camera + pose estimation | `StreamInput × PositionalInput[2D]` (derived) |
| Audio input | `StreamInput × ContinuousInput` (derived: envelope, pitch) |
| Expert Sleepers ES-9 | `ContinuousOutput[CV] × ContinuousInput[CV] × StreamOutput[audio]` |
| Eurorack module (via ES-9) | `ContinuousInput / ContinuousOutput[CV/gate]` |
| Sequential / Moog desktop synth | `MidiPort × Keyboard? × AudioOutput` |
| Max/MSP, Pure Data, Reaktor | `OscEndpoint × MidiPort × ContinuousInput / Output` |
| VCV Rack | `OscEndpoint × ContinuousInput / Output` |
| Ableton Live (LOM/OSC) | `Slots × ContinuousInput × DisplayOutput × OscEndpoint` |
| Ableton Link clock | `LinkClock` |
| Network neume runtime | `PeerRuntime × OscEndpoint` |
| MIDI 2.0 host | `MidiPort` (with per-note articulation extensions) |

Anything not on this list is a single new file in
the `neume-devices` crate; the DSL absorbs it without change.

## 7. Bidirectional bindings and feedback

Every binding is implicitly *bidirectional* when both halves of the
device's capabilities exist.  Binding `knob 1 -> intensity` on a
controller with motor faders also drives the fader from the
parameter (denotational-design §4: a binding is a natural
transformation, the inverse direction is the fibre over the same
parameter).  When the device has no actuator counterpart, the
inverse direction silently degrades.

```neu
mapping push =
    fader 1 -> master.volume          # fader and motor fader both move
    pad  16 -> scene 'drop' light :red # pad reads input; LED reflects scene state
```

The `light :red` modifier is a parameter on the *output* sort of
the binding; absence of an output sort omits it.

## 8. Hot-swap, compose, override

`mapping M = …` declares; `mapping M := …` overrides; `mapping M
|> remap { … }` produces a new module that overrides selected
entries.  Every form has the same denotation: a value in the
binding lattice for surface `M`, applied atomically by the runtime.

```neu
mapping launch := grid 0..7, 0..7 -> scene_grid_alt   # one-line override
mapping push   = launch |> remap { knob 1 -> elec.bass.cutoff }
```

## 9. Why this taxonomy works

- **Adding a vendor's flagship** (e.g. a hypothetical Push 4) is one
  file in `Devices.Ableton.Push4` declaring its sort signature.
- **Re-using a mapping across vendors** is automatic when the sub-
  record they share covers the binding's needs.  An
  `8×8-grid + 8-knob` mapping written for Launchpad Pro retypes
  unchanged on Push 3.
- **Integrating a *very* idiosyncratic device** (say, an Elektron
  Octatrack) is the same workflow: declare its `Slots`,
  `PatternMemory`, `ParamLock` sorts, write its default mapping
  module.  All downstream `mapping` syntax already works.
- **Building synthetic devices** (camera + pose → controller) is
  also one file: declare a `PositionalInput[2D]` sort whose body
  reads from the camera pipeline, and you can `mapping camera =
  position 0..1, 0..1 -> intensity` from any user file.

The DSL never grows new syntax for a new device; the device's
*capabilities* select which existing forms apply.  This is the
same statement as "adding a new music DSL never grows new syntax
in the bridge layer"; every extension is a module.
