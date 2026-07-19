# Tutorials

The tutorials build skill by building music. Each is a worked example. None of them assume category-theoretic background or experience with live-coding languages. They do assume you have a Rust toolchain installed (`rustup`) and a working audio device.

## Path

| Time | Tutorial | What you build |
| --- | --- | --- |
| 5 min | [Your first sound](./01-first-sound.md) | A single kick drum playing through the built-in synth |
| 20 min | [Your first track](./02-first-track.md) | A four-voice loop with drum kit and a one-bar bass line |
| 3 hr | [Building Microhouse in D Dorian](./03-microhouse/index.md) | A 128-bar rominimal piece, with full mix, in seven chapters |
| 30 min | [Switching language views as you compose](./04-language-views.md) | The same piece rendered through Lilypond, ABC, SuperCollider, Csound, Tidal, and TidalMini |
| 20 min | [A live-coding tour of the TUI](./05-tui-tour.md) | The composition / improv modes, the inspectors, scene launching |

A typical path is "first sound" then "first track" to get oriented, then the microhouse walkthrough for depth. The language-view tutorial and the TUI tour are best read after you have a piece worth looking at.

## Setup

Every tutorial assumes a checkout of [neume](https://github.com/aaronstevenwhite/neume):

```text
git clone https://github.com/aaronstevenwhite/neume
cd neume
cargo build --release
```

The first build takes a few minutes (the panproto stack and tree-sitter parsers compile from source). Subsequent commands are fast.

The CLI lives at `cargo run --release -p neume-cli --` and the TUI at `cargo run --release -p neume-tui --`. Most commands accept `--help`.

## See also

- [How-to: install and set up](../how-to/install.md) for installation troubleshooting.
- [Reference: CLI](../reference/cli.md) for the full command surface.
- [Reference: TUI](../reference/tui.md) for the full keybind list.
