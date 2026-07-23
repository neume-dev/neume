# Directives

Directives are composition-level metadata attached to the program rather than to any one voice. Each directive starts with `@`. The grammar's `directive_name` non-terminal is a closed list; only the names below parse.

The value of a directive is an expression (the grammar uses `_expr`). In practice each directive expects a specific shape; ill-typed values fail at the semantic-check pass (`crates/neume-dsl/src/walk.rs`) rather than at the parser.

## Metadata directives

| Directive | Value shape | What it sets |
| --- | --- | --- |
| `@bpm` | Integer or float | The global tempo in beats per minute. Default: 120. |
| `@meter` | Fraction (`4/4`, `6/8`, `7/16`) | The global time signature. Default: `4/4`. |
| `@key` | String (`'D minor'`, `'F# major'`) | The key for documentation; informational. |
| `@scale` | String | The scale name (informational, useful for analysis tools). |
| `@tuning` | String | Built-in synth tuning table. Keys advance by table degree; absent means ordinary MIDI 12-EDO. |
| `@root` | String (`'C'`, `'D'`) | The tonic pitch class for tonal analysis. |
| `@swing` | Float (0.50..0.75) | Global swing ratio for downstream lens defaults. |
| `@title` | String | The track title (carried into MIDI / MusicXML / Reaper exports). |
| `@composer` | String | The composer name (carried into exports). |
| `@album` | String | The album name (carried into exports). |
| `@ppq` | Integer | Ticks per quarter note. Default: 480 (the PPQ neume-core constant). |
| `@bars` | Integer | The arrangement's total bar length for offline render duration computation. |

A typical header:

```neume
@bpm 122
@meter 4/4
@key 'D dorian'
@tuning '24edo'
@title 'Microhouse, D Dorian'
@composer 'Your Name Here'
```

## Click and count-in

```neume
@click on accent_on=1 volume=-12.0
@click off
@count-in 1 bars
```

`@click on` enables the metronome with optional kwargs (`accent_on=1` to accent beat 1, `volume=-12.0` for level in dB). `@click off` disables it. `@count-in N bars` arms an N-bar count-in before the transport unfreezes. Both directives can be overridden at the CLI (`--click`, `--no-click`, `--count-in N` on `neume play`).

## MIDI clock

```neume
@midi-clock master on 'IAC Driver Bus 1'
@midi-clock slave on 'External Hardware'
@midi-clock send-transport on
@midi-clock send-transport off
@midi-clock pll-bandwidth 0.1
@midi-clock offset-ms 5
```

The first two forms set the role (master generates MIDI clock; slave follows external clock through a PLL). `send-transport` toggles whether Start / Stop / Continue messages flow alongside the clock pulses. `pll-bandwidth` and `offset-ms` are tuning parameters for the PLL when in slave mode.

## Tempo automation

```neume
tempo at bar 0  = 120
tempo at bar 16 ramp to 130 over 8 bars
tempo at bar 16 ramp to 130 over 8 bars curve 'ease_in_out'
@tempo curve 'linear' from 110 to 130 over 32 bars
```

`tempo at bar N = BPM` sets a step change. `tempo at bar N ramp to BPM over M bars [curve 'NAME']` ramps over M bars with an optional named curve (`linear`, `ease_in_out`, `exp`, etc.). The `@tempo` form is a global initial-ramp shortcut.

## Lifecycle hooks

The four hooks fire at specific phases of the build pipeline:

```neume
@on_load
  let warmed_up = true

@on_save
  ...

@on_export
  ...

@on_compile
  ...
```

Each takes an indented body. `@on_load` runs when the file is first parsed. `@on_save` runs when the user saves through the TUI. `@on_export` runs before an `export` command writes its file. `@on_compile` runs after the schedule pass succeeds.

The body is a sequence of `let` bindings (or any expression that evaluates for its side effect). Hooks are useful for stage-specific computation that should not pollute the main program flow.

## See also

- [Reference: declarations](./declarations.md)
- [Reference: expressions](./expressions.md)
- [Tutorial: foundations chapter of the microhouse tutorial](../tutorials/03-microhouse/01-foundations.md) for a worked example.
