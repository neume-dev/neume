# neume

Composable composition and live-performance environment. Rust workspace with Python bindings.

This book uses the [Diátaxis](https://diataxis.fr) layout: tutorials, how-to, explanation, reference.

## Quickstart

```bash
cargo install --path crates/neume-cli
neume genres list
neume recipes -a pitch show 12tet
```

## Status

Algebraic spine, lens layer, file-format writers (MIDI / LilyPond / MusicXML / RPP), recipe data, and CLI are in place. DSL parser, panproto Theory layer, bridges, live runtime, and Python bindings are still landing.
