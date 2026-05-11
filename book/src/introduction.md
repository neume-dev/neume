# neume

Composable composition and live-performance environment, expressed as a panproto-native Rust workspace with Python bindings.

This book follows the [Diátaxis](https://diataxis.fr) plan. The tutorial, how-to, and explanation halves are populated; the reference section is still landing.

## What is here today

- A [first-piece tutorial](tutorials/01-first-piece.md) that walks parse, unparse, export, and the recipe registries on a real `.neu` source.
- Three how-to recipes: [add a device profile](how-to/add-a-device-profile.md), [render a JSON pattern to MIDI](how-to/render-to-midi.md), and [compose two named genres](how-to/compose-genres.md).
- The full [Denotational semantics](explanation/semantics/00-overview.md) series for the DSL: domains, expressions, statements, modules, effects, lenses, devices, time, and the soundness theorem set.
- Four design essays on the DSL's shape: [core DSL](explanation/core-dsl.md), [module system](explanation/module-system.md), [device taxonomy](explanation/devices.md), and [denotational design](explanation/denotational-design.md).

## Quickstart

```bash
cargo install --path crates/neume-cli
neume genres list
neume recipes -a pitch show 12tet
```

## Status

Bootstrap, with the algebraic spine, the lens layer, the file-format writers (MIDI / LilyPond / MusicXML / RPP), the recipe data, and the CLI all in place. The DSL parser, the panproto Theory layer, the bridges, the live runtime, and the Python bindings are still landing.
