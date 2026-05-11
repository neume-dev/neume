# Bus targets

Voices route their events through a named bus. The bus's
declaration determines where those events are dispatched at
runtime.

Grammar:

```text
bus_decl: 'bus' identifier attr_block? (':' bus_target | '=' expr)
bus_target: device_target | osc_target | cv_target | midi_target | synth_target
device_target: 'device' string
osc_target:    'osc'    string
cv_target:     'cv'     identifier
midi_target:   'midi'   string
synth_target:  'synth'  string?
```

AST: `Stmt::BusDecl { name, body, attrs }` with
`body: BusBody::{ Target(BusTarget), Projection(Expr) }`.

## Target kinds

| Target | Routing string format | Resolved by |
|---|---|---|
| `device 'profile'` | `device:profile` | external integration (DAW / hardware device template); the live runtime does not currently dispatch this. |
| `osc 'addr'` | `osc:addr` | `OscSink` when configured; an `Osc` event has its own `address` field, so this routing tag is unused today. |
| `cv pin` | `cv:pin` | CV / gate hardware; not wired in the live runtime. |
| `midi 'port'` | `midi:port` | `MidiSink` whose open port name contains the substring `port` (case-insensitive). |
| `synth 'preset'` | `synth:preset` | `DefaultSynth`: applies `set_program(channel, preset)` and routes events. |
| `synth` | `synth:default` | Same as `synth 'default'`. |

For `bus name = expr` (a projection chain), the live runtime falls
back to the built-in synth. Projection chains are parsed but not
yet given a routing semantics; see
[Implementation status](../explanation/implementation-status.md#dsl-surface).

## Attribute overrides

`bus name @ ch=N : target` sets the track's MIDI channel to `N`
(`1..=16`, stored 0-indexed). Other attributes are walked but
ignored.

```text
bus piano @ ch=3 : midi 'IAC'
# -> Track.output = "midi:IAC", Track.midi_channel = 2
```

## Default routing

`crates/neume-live/src/from_program.rs` resolves each voice's
declared bus against the bus registry. Voices whose bus is not
declared anywhere in the file fall back to the built-in synth.
Bus names containing `drum`, `kit`, `perc`, or `percussion`
(case-insensitive) default to MIDI channel 10 so the synth's drum
kit responds:

```text
# No `bus drums : ...` declaration anywhere
voice kick on drums = "bd ~ bd ~"
# -> Track.output = "synth:drums", Track.midi_channel = 9
```

A non-percussion bus name without a declaration defaults to
`synth:default` on channel 0:

```text
voice lead on keys = "60 62 64 65"
# -> Track.output = "synth:default", Track.midi_channel = 0
```

This is what makes a zero-setup `.neu` file audible through
`neume play`.

## Channel selection summary

```text
bus drums : synth 'kit'          ch 10 (drum kit)
bus drums : synth                ch 10 ('drums' bus name triggers drum routing)
bus drums : midi 'IAC'           ch 10
bus piano : synth 'epiano'       ch 1
bus piano : midi 'IAC'           ch 1
bus piano @ ch=3 : midi 'IAC'    ch 3 (attribute override)
voice x on undeclared = "..."    ch 10 if "undeclared" contains drum/kit/perc, else ch 1
voice x = "..."                  not allowed: the `on bus` clause is required
```

## Programs per channel

The synth holds one preset per MIDI channel. If multiple voices
route to `synth:default` on channel 0 plus one voice routes to
`synth:epiano` on channel 0, the most-recently-set preset wins
for every voice on that channel. Use distinct channels (via `@
ch=N`) when you want different presets per voice.

Channel 10 is always the drum kit regardless of the configured
preset name; `set_program(9, "...")` updates the channel state's
`preset` field but does not change which voices respond.

## Routing path at runtime

In the audio block:

1. `Engine::pump_block_window` returns every dispatched event with
   its `destination` string.
2. `event_goes_to_synth(ev, external_midi_open)` decides whether
   the synth should receive it:
   - `synth:*` and empty destinations always go to the synth;
   - `midi:*` goes to the synth only when no external MIDI port
     opened (fallback path);
   - `Osc` events never go to the synth.
3. The engine also forwards `midi:*` events to its attached
   `MidiSink`, which sends to ports whose names contain the
   destination substring.

`OscSink` is fanned to from `Engine::dispatch_one` for `Osc`
events; non-OSC destinations are ignored by `OscSink`.
