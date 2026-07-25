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
| 90 min | [A Hindustani Yaman study](./06-hindustani/index.md) | A Yaman frame, alap-like space, teental theka, and an explicit ornament model |
| 90 min | [Javanese gamelan: cycles and density](./07-javanese-gamelan/index.md) | A 32-pulse colotomic scaffold, fixed-cycle density, and a bounded irama model |
| 90 min | [Balinese kotekan: complementary parts](./08-balinese-kotekan/index.md) | Two- and four-role interlocks kept distinct from core melody and garap |
| 50 min | [Son clave as a two-sided cycle](./09-son-clave/index.md) | Named 3-2 and 2-3 orientations and an inspectable onset cell |
| 55 min | [Aksak: meter, grouping, and named usul](./10-ottoman-aksak/index.md) | The difference between 9/8 meter, additive grouping, and Aksak usul |
| 90 min | [Build a melodic study in Maqam Rast](./11-maqam-rast/index.md) | A directed Rast frame, phrase poles, a seeded sketch, and a complete study |

A typical path is "first sound" then "first track" to get oriented. Choose
microhouse for one long production walkthrough, or choose one of the six
tradition tutorials for a focused path through the newly activated cycle,
role, modal, ornament, and density abstractions. The tradition tutorials are
not style generators. Each names the limits of its computational model and
links to sources and listening beyond the software.

## Setup

Every tutorial assumes a checkout of [neume](https://github.com/aaronstevenwhite/neume):

```text
git clone https://github.com/aaronstevenwhite/neume
cd neume
cargo build --release
```

The first build takes a few minutes (the panproto stack and tree-sitter parsers compile from source). Subsequent commands are fast.

The CLI lives at `cargo run --release -p neume-cli --` and the TUI at `cargo run --release -p neume-tui --`. Most commands accept `--help`.

Every program in the new tradition tutorials is included from
`examples/book/` and verified by:

```text
cargo test -p neume-dsl --test book_examples
```

## See also

- [How-to: install and set up](../how-to/install.md) for installation troubleshooting.
- [Reference: CLI](../reference/cli.md) for the full command surface.
- [Reference: TUI](../reference/tui.md) for the full keybind list.
- [Explanation: representing musical traditions](../explanation/representing-traditions.md)
  for the modeling principles used by the sourced tutorials.
