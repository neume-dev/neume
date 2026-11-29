# Synchronise to or from MIDI clock

Decide which application owns musical time. If Neume owns it, send
its clock to the other application. If you want Neume to follow, let
its transport track the pulses from the other application's output.

## Become a clock master

Use an output port. MIDI clock sends 24 `F8` pulses per quarter note.

```neume
@midi-clock master on 'IAC Driver Bus 1'
@midi-clock send-transport on
```

`send-transport on` includes Start, Stop, Continue, and Song Position
Pointer messages. Set it to `off` for timing pulses alone.

## Slave to an external clock

Use an input port when Neume should follow.

```neume
@midi-clock slave on 'IAC Driver Bus 1'
@midi-clock pll-bandwidth 0.1
@midi-clock offset-ms 5
```

`pll-bandwidth` (default 0.1) controls the PLL's responsiveness. Higher values lock faster but jitter more; lower values jitter less but take longer to catch up after a tempo change.

`offset-ms` is a fixed latency compensation. Adjust based on the upstream device's MIDI output latency. Negative values are accepted.

## Inspect the PLL state

Run `:midi-clock` with no arguments while the runtime is running.
Its status tells you whether Neume is sending clock, acquiring an
incoming lock, or locked to an estimated tempo. To select a port from
the TUI, use `:midi-clock master on 'PORT'` or
`:midi-clock slave on 'PORT'`. The command updates the source
directive and reparses it. `:midi-clock off` clears the directive.

The CLI can select the port for one invocation with
`neume play FILE.neu --audio-profile PROFILE.toml --midi-clock-master PORT`
or `--midi-clock-slave PORT`.

## See also

- [Reference: directives (`@midi-clock`)](../reference/directives.md)
- [Reference: bus targets](../reference/bus-targets.md)
- Implementation: [`crates/neume-rt/src/midi_clock.rs`](https://github.com/neume-dev/neume/blob/main/crates/neume-rt/src/midi_clock.rs).
