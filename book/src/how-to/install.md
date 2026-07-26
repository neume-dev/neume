# Install and set up

Neume is a Cargo workspace. The minimum prerequisite is a Rust toolchain via `rustup`.

No Neume release has been published yet. Build from source today. The archive,
wheel, and extension procedures below define the installation path that the
checked-in release workflow will publish for the first tagged prerelease.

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

## Install a prerelease binary archive

GitHub Release archives are the canonical binary distribution for the `neume`
CLI and `neume-tui`. Crates.io packages are library artifacts, not the
canonical application installer.

Choose the archive whose target matches your machine:

| Platform | Archive target |
| --- | --- |
| Linux on x86-64 | `x86_64-unknown-linux-gnu` |
| macOS on Intel | `x86_64-apple-darwin` |
| macOS on Apple silicon | `aarch64-apple-darwin` |
| Windows on x86-64 | `x86_64-pc-windows-msvc` |

Download both the archive and its adjacent `.sha256` file from the GitHub
Release. Verify it before extracting.

On Linux:

```text
sha256sum --check neume-0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
tar -xzf neume-0.1.0-x86_64-unknown-linux-gnu.tar.gz
install neume-0.1.0-x86_64-unknown-linux-gnu/bin/neume ~/.local/bin/
install neume-0.1.0-x86_64-unknown-linux-gnu/bin/neume-tui ~/.local/bin/
```

On macOS:

```text
shasum -a 256 -c neume-0.1.0-aarch64-apple-darwin.tar.gz.sha256
tar -xzf neume-0.1.0-aarch64-apple-darwin.tar.gz
install neume-0.1.0-aarch64-apple-darwin/bin/neume ~/.local/bin/
install neume-0.1.0-aarch64-apple-darwin/bin/neume-tui ~/.local/bin/
```

Use the Intel target name instead on an Intel Mac.

On Windows, compare the displayed digest with the contents of the downloaded
`.sha256` file, then expand the archive:

```powershell
Get-FileHash -Algorithm SHA256 neume-0.1.0-x86_64-pc-windows-msvc.zip
Expand-Archive neume-0.1.0-x86_64-pc-windows-msvc.zip
```

Add the extracted `bin` directory to `PATH`. Finally, verify both applications:

```text
neume --version
neume-tui --version
```

## Install the Python wheel

Python wheels are the canonical distribution for notebooks and Python
applications. Neume requires Python 3.10 or newer and uses the Python 3.10
stable ABI.

Create an isolated environment, then install the prerelease version you intend
to use:

```text
python -m venv .venv
source .venv/bin/activate
python -m pip install --upgrade pip
python -m pip install --pre "neume==0.1.0"
```

On Windows PowerShell, activate with:

```powershell
.\.venv\Scripts\Activate.ps1
```

Verify that Python loaded the installed wheel rather than a source checkout:

```text
python -c "import neume; print(neume.__file__)"
python -c "from importlib.metadata import version; print(version('neume'))"
```

Release construction builds and installs wheels on Linux x86-64, macOS
universal2, and Windows x86-64. A macOS universal wheel supports both Intel and
Apple silicon.

For binding development from a checkout, use Maturin instead:

```text
python -m pip install "maturin>=1.8,<2"
maturin develop -m crates/neume-py/Cargo.toml
python -m pytest crates/neume-py/tests
```

Do not use a development install as evidence that a release wheel is complete.
The release workflow tests imports and the Python suite against installed
artifacts.

## Install the VS Code extension

Download the VSIX that matches the machine running VS Code. The available
suffixes are `linux-x64`, `darwin-x64`, `darwin-arm64`, and `win32-x64`.
Install the matching artifact with:

```text
code --install-extension neume-0.1.0-darwin-arm64.vsix
```

Each VSIX includes the native `neume-lsp` server for that target. Leave
`neume.server.path` empty to use it. See
[Install the VS Code extension](./install-vscode-extension.md) for checksum
verification, source construction, settings, commands, and editor feature
checks.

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
- **`pip` cannot find a matching wheel**: confirm that Python is at least 3.10
  and that the platform is Linux x86-64, macOS Intel or Apple silicon, or
  Windows x86-64.
- **Python imports the checkout**: leave the repository directory and print
  `neume.__file__` again. Remove stale editable installs from the environment.

## See also

- [Tutorial: your first sound](../tutorials/01-first-sound.md)
- [Reference: CLI](../reference/cli.md)
- [Upgrade a prerelease installation](./upgrade-prerelease.md)
- [Install the VS Code extension](./install-vscode-extension.md)
