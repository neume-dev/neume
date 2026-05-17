# Sync to or from MIDI clock

neume can act as a **MIDI clock master**, generating 24 PPQ timing
clock plus Start / Stop / Continue / Song Position Pointer messages
on an output port, or as a **MIDI clock slave**, following an
external master via a 2nd-order software PLL. The same DSL surface
covers both directions.

## DSL

```neume
@midi-clock master on 'IAC Driver Bus 1'   # we drive
@midi-clock slave  on 'Octatrack MIDI'     # we follow

# Settings (attach to the most recently declared role):
@midi-clock send-transport on              # default; off = clock-only
@midi-clock pll-bandwidth 0.1              # 0.01..1.0, slave only
@midi-clock offset-ms 3.5                  # latency compensation
```

A program may declare at most one master and one slave; later role
declarations of the same role replace earlier ones.

## CLI

The same bindings are also reachable from `neume play` without
editing the source file:

```bash
neume play --midi-clock-master 'IAC Driver Bus 1' my-piece.neu
neume play --midi-clock-slave 'Octatrack MIDI' my-piece.neu
```

CLI flags win over `@midi-clock` declarations in the program.

## TUI status bar

When the runtime is bound to a master, the status bar shows
`[MCK->]`. When slaved, it shows `[MCK<- 120.5]` with the live PLL
BPM estimate (or `[MCK<- ---]` while acquiring lock).

## TUI commands

```
:midi-clock                          # report current binding + PLL
:midi-clock master on '<port>'       # set master decl in source buffer
:midi-clock slave  on '<port>'       # set slave decl in source buffer
:midi-clock off                      # remove every @midi-clock decl
```

The mutating commands rewrite the source buffer; restart the
runtime (`:run`) for them to take effect.

## Master semantics

- One 0xF8 timing clock byte every `60 / (bpm * 24)` seconds. At
  120 BPM that's exactly one byte every 1000 samples at 48 kHz,
  scheduled with sub-block frame offsets so receivers see a steady
  cadence regardless of audio buffer size.
- 0xFA Start on resume from tick 0; 0xFB Continue on resume from a
  non-zero tick; 0xFC Stop on transport stop.
- 0xF2 Song Position Pointer on any cue jump (large tick delta) and
  on every Continue, so external receivers re-align with the local
  transport.
- `send-transport off` suppresses Start / Stop / Continue / SPP and
  emits clock bytes only.
- `offset-ms <n>` delays clock emission so external receivers (with
  their own buffering latency) align with the local transport tick.

## Slave semantics

- Industry-standard 2nd-order PLL: a proportional path tracks
  phase, an integral path tracks frequency. `pll-bandwidth` sets
  the loop's natural frequency in `0.01..1.0` (clamped). Lower
  values reject more jitter; higher values respond faster to real
  tempo changes.
- The PLL converges to within 0.5 BPM in under 50 clock bytes at
  the default bandwidth (verified in `crates/neume-rt/src/midi_clock.rs`).
- Incoming Start rewinds + plays; Continue plays; Stop stops; Song
  Position Pointer drives `Transport::set_tick(...)` so cue jumps
  from the master are honoured.
- Drift policy: if the PLL estimate disagrees with the live
  transport BPM by more than 5%, the slave snaps to the new tempo
  with a brief glide (the industry-standard approach used by
  Octatrack, Live, Logic, etc.).

## Demo program

`examples/dsl/midi_clock_demo.neu` ships a minimal master setup that
exercises every form. Comment-flip its lines to switch to slave mode,
or pass `--midi-clock-slave '<port>'` on the command line.
