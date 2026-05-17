# Summary

[Introduction](introduction.md)

# Tutorials

- [Overview](tutorials/README.md)
- [First piece (parse + export to MIDI)](tutorials/01-first-piece.md)
- [First sound (built-in synth)](tutorials/02-first-sound.md)
- [Composing a fugue](tutorials/03-composing-a-fugue.md)

# How-to

- [Overview](how-to/README.md)
- [Play a file through the built-in synth](how-to/play-with-builtin-synth.md)
- [Route events to external MIDI](how-to/route-to-external-midi.md)
- [Drive neume from external MIDI input](how-to/route-midi-input.md)
- [Sync to or from MIDI clock](how-to/sync-midi-clock.md)
- [Compose a multi-voice piece](how-to/compose-multivoice.md)
- [Switch synth presets live](how-to/switch-synth-presets.md)
- [Record audio input as a clip](how-to/record-input.md)
- [Render a JSON pattern to MIDI](how-to/render-to-midi.md)
- [Apply lenses to a pattern](how-to/apply-lenses.md)
- [Compose two named genres](how-to/compose-genres.md)
- [Add a device profile](how-to/add-a-device-profile.md)
- [Install the VSCode extension](how-to/install-vscode-extension.md)
- [Save and load runtime state](how-to/save-and-load-project.md)

# Reference

- [Overview](reference/README.md)
- [CLI](reference/cli.md)
- [TUI](reference/tui.md)
- [Directives](reference/directives.md)
- [Mini-notation](reference/mini-notation.md)
- [Composition operators](reference/composition-operators.md)
- [Bus targets](reference/bus-targets.md)
- [Runtime](reference/runtime.md)
- [Live runtime](reference/live-runtime.md)
- [`.neume-project` format](reference/project-format.md)
- [Built-in synth](reference/synth.md)
- [DSP effects](reference/dsp.md)
- [Genre registry](reference/genres.md)
- [Recipe registries](reference/recipes.md)

# Explanation

- [Overview](explanation/README.md)
- [Implementation status](explanation/implementation-status.md)
- [Test coverage](explanation/coverage.md)
- [Architecture](explanation/architecture.md)
- [Arrangement vs session](explanation/arrangement-vs-session.md)
- [Scheduling](explanation/scheduling.md)
- [Routing](explanation/routing.md)
- [Real-time safety](explanation/real-time-safety.md)
- [Denotational semantics](explanation/semantics/00-overview.md)
  - [Syntax](explanation/semantics/01-syntax.md)
  - [Domains](explanation/semantics/02-domains.md)
  - [Expressions](explanation/semantics/03-expressions.md)
  - [Statements](explanation/semantics/04-statements.md)
  - [Modules](explanation/semantics/05-modules.md)
  - [Effects](explanation/semantics/06-effects.md)
  - [Lenses](explanation/semantics/07-lenses.md)
  - [Devices](explanation/semantics/08-devices.md)
  - [Time](explanation/semantics/09-time.md)
  - [Soundness](explanation/semantics/10-soundness.md)
- [Core DSL design](explanation/core-dsl.md)
- [Module system](explanation/module-system.md)
- [Device taxonomy](explanation/devices.md)
- [Hosting external VST3 / CLAP instruments](explanation/plugins.md)
- [Denotational design](explanation/denotational-design.md)
