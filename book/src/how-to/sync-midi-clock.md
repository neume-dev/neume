# Synchronise to or from MIDI clock

## Become a clock master

Send MIDI clock (`F8` per quarter-24th, plus Start / Continue / Stop / SPP) out a port:

```neume
@midi-clock master on 'IAC Driver Bus 1'
@midi-clock send-transport on
```

`send-transport on` includes the transport messages (Start / Stop / Continue). With `send-transport off`, only clock pulses flow.

## Slave to an external clock

Receive clock from a port and lock the transport to it:

```neume
@midi-clock slave on 'IAC Driver Bus 1'
@midi-clock pll-bandwidth 0.1
@midi-clock offset-ms 5
```

`pll-bandwidth` (default 0.1) controls the PLL's responsiveness. Higher values lock faster but jitter more; lower values jitter less but take longer to catch up after a tempo change.

`offset-ms` is a fixed latency compensation. Adjust based on the upstream device's MIDI output latency. Negative values are accepted.

## Inspect the PLL state

In the TUI, `Alt-Shift-M` (MIDI monitor) shows incoming clock pulses; the diagnostic pane (F3) shows the current PLL phase error and the active tempo estimate.

## See also

- [Reference: directives (`@midi-clock`)](../reference/directives.md)
- [Reference: bus targets](../reference/bus-targets.md)
- Implementation: [`crates/neume-rt/src/midi_clock.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-rt/src/midi_clock.rs).
