# Test coverage

`cargo test --workspace` runs every test across every crate.
At the end of the test-coverage swarm (see the project history
for the `merge(neume-*): agent N - ...` commits) the workspace
ships roughly 1148 tests, with green clippy at `--all-targets`.

## Running the suite

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo doc --workspace --no-deps
```

Real-cpal-device tests, real-MIDI-port tests, and the
plugin-host smoke tests are `#[ignore]`-gated. Run them with:

```bash
cargo test --workspace -- --ignored
```

## Per-crate coverage floor

Each crate aims for "every public function has at least one
unit test, and every documented invariant has at least one test
that fails when violated." Specific anchors:

- **neume-core** - `Pattern::from_events`, `Event::new` round-trips.
- **neume-grammar** - accept / reject corpus under
  `crates/neume-grammar/test/corpus/`.
- **neume-dsl** - `walk.rs` exercises every `Stmt` and `Expr`
  variant; `ast.rs` serde round-trips; `unparse.rs` parse-unparse
  property test over every fixture in `examples/dsl/`.
- **neume-rt** - `transport.rs` state transitions + sample-rate
  clamping; `scheduler.rs` ordering + half-open window; `engine.rs`
  pump_block_window round-trip; `audio_out.rs` / `audio_in.rs`
  lifecycle + ring drain (real-device paths `#[ignore]`-gated);
  `clip_player.rs` Hermite resampling math; `midi_out.rs` /
  `osc_out.rs` SPSC ring + UDP localhost round-trip; `plugin_host.rs`
  trait + stub passthrough.
- **neume-live** - `routing.rs` mixer math; `runtime.rs`
  apply_command coverage for every variant; `from_program.rs`
  bus-target kinds + projection + automation + LFO + cue;
  `launcher.rs` quantize grids; `session.rs` / `clip.rs`
  serde round-trips; `effect.rs` chain + CLAP/VST3 dispatch;
  `kernel_runtime.rs` tick-driven kernel dispatch.
- **neume-dsp** - numerical-correctness tests with documented
  tolerances. EQ: bell peak within +/-0.5 dB. Compressor:
  steady-state reduction within +/-1 dB. Reverb: RT60 within
  +/-25% of `decay_s`. Delay: impulse echo at the configured
  delay, geometric feedback decay. Saturator: `tanh` curve
  regression. Limiter: ceiling clamp + lookahead latency.
- **neume-synth** - `synth.rs` polyphony + voice stealing +
  CC#7/CC#10/CC#91; `voice.rs` ADSR + filter + pitch tracking;
  `osc.rs` FFT-bin assertions; `lfo.rs` waveform shapes;
  `drums.rs` every GM kind; `patch.rs` serde; `presets.rs`
  sanity (oscillator levels, cutoff, reverb_send ranges);
  `wavetable.rs` band-limited tables + A4 frequency;
  `sample.rs` root-note identity + octave-up half-rate.
- **neume-lens** - per-lens invariant tests (event count,
  velocity bounds, axis isolation, seed determinism) and
  chained-lens identity properties.
- **neume-cli** - every subcommand: parse summary block,
  diagnostic rendering, play mode resolution, export
  golden-file round-trips, genres / recipes listing.
- **neume-tui** - every widget has a TestBackend render test;
  status_bar, help_overlay, tutorial_overlay, diagnostic_pane,
  and transport_bar pin buffer snapshots.
- **neume-output** - golden-file round-trips for MIDI, LilyPond,
  MusicXML, Reaper RPP. Output is deterministic; no
  normalisation needed.
- **neume-features** - per-axis recipe enumeration + lookup
  tables.
- **neume-genres** - pre-existing coverage of pushout
  composition + registry lookups.

## Tolerance conventions

Numerical tests use explicit dB-domain tolerances documented
inline. Where a strict-math tolerance had to be widened to
match the implementation's actual parameterisation (e.g. the
SVF's `k` mapping, or the EQ bell's analytic gain formula),
the test comment names the formula and the reason. See
`Agent 6 / 7 / 8` reports in the project history for the
relevant tolerances.

## Adding new tests

For a new module:
1. Add a `#[cfg(test)] mod tests` block.
2. Reuse `neume_core::Pattern::from_events` / `Event::new` for
   pattern fixtures.
3. For DSP tests, use a fixed 48 kHz sample rate; write a `db()`
   helper and `assert_relative_eq!`-style tolerance checks.
4. For TUI tests, use `ratatui::backend::TestBackend` and
   scan the rendered buffer for known substrings.
5. For real-device paths (cpal output, cpal input, midir, OSC
   UDP, CLAP / VST3 plugins), gate with `#[ignore]` and a
   `// requires X` comment.

## Future work

- `cargo llvm-cov` integration: not wired today; install via
  `cargo install cargo-llvm-cov` and run
  `cargo llvm-cov --workspace --html` for a coverage report.
- A CI step running `cargo test --workspace` + a coverage
  report on every PR is a follow-up.
