# Install and set up

Neume is a Cargo workspace. The minimum prerequisite is a Rust toolchain via `rustup`.

## Prerequisites

- **Rust**: stable toolchain 1.94 or newer. Install via [rustup](https://rustup.rs):
  ```text
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- **C toolchain**: needed by tree-sitter. On macOS, `xcode-select --install`. On Debian/Ubuntu, `apt install build-essential`.
- **Audio output**: cpal will use the system's default audio backend (CoreAudio on macOS, ALSA / PipeWire on Linux, WASAPI on Windows).

## Clone and build

```text
git clone https://github.com/aaronstevenwhite/neume
cd neume
cargo build --release
```

The first build compiles the Panproto crates selected by the workspace's
current feature graph plus the tree-sitter grammars under the `group-music`
feature. The exact crate count can change when Panproto reorganizes packages,
so the pinned tag in the root `Cargo.toml` is authoritative. Expect 5-10
minutes on a recent workstation.

Subsequent builds are incremental.

## Shell completions and manual pages

After installing the `neume` binary, generate completions for your shell on
standard output:

```text
neume completions zsh > _neume
neume completions bash > neume.bash
```

Generate the root and per-command manual pages into a staging directory with:

```text
neume man --dir ./man1
```

Install the resulting `.1` files in a directory on your system’s man path.

## Smoke test

```text
cargo run --release -p neume-cli -- parse examples/compositions/microhouse_d_dorian.neu
```

The CLI prints a one-screen summary of the declaration count and declines if the source is malformed.

```text
cargo run --release -p neume-cli -- play examples/compositions/microhouse_d_dorian.neu
```

Plays the four-minute microhouse track through your default audio output. Press Ctrl-C to stop.

## Common installation issues

- **`linker error: unable to find framework CoreAudio`** on macOS: install Xcode command-line tools via `xcode-select --install`.
- **`alsa: cannot open default device`** on Linux: install `libasound2-dev` and ensure your user is in the `audio` group.
- **Build fails inside a panproto crate**: typically a tree-sitter ABI mismatch. Clean and rebuild with `cargo clean && cargo build --release`.

## See also

- [Tutorial: your first sound](../tutorials/01-first-sound.md)
- [Reference: CLI](../reference/cli.md)
