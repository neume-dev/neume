# neume

Composable composition and live-performance environment, expressed as a panproto-native Rust workspace with Python bindings.

This book is the project's reference and explanation. It will be organised on the [Diátaxis](https://diataxis.fr) plan when the tutorial, how-to, and reference sections are written. Today only the **Explanation** half is in place.

## What is here today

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
