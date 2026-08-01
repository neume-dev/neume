# Install and set up

Neume can be built from source today. Tagged prereleases will add native
archives, Python wheels, and target-specific VS Code extensions. Pick one
version and install every Neume surface from that version.

No Neume release has been published yet. Build from source today. The archive,
wheel, and extension procedures below define the installation path that the
checked-in release workflow will publish for the first tagged prerelease.

## Prerequisites

- **Rust**: stable toolchain 1.94 or newer. Install it through
  [rustup](https://rustup.rs):

  ```text
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

- **Git and a native compiler**: required for a source build. On macOS, run
  `xcode-select --install`. On Debian or Ubuntu, install `git`,
  `build-essential`, `pkg-config`, and `libasound2-dev`. On Windows, install
  Git and the Visual Studio Build Tools with the Desktop development with C++
  workload.
- **Audio output**: the applications use the system audio backend. This is
  CoreAudio on macOS, ALSA or PipeWire on Linux, and WASAPI on Windows.
- **Python, optional**: Python 3.10 or newer is required only for the Python
  package and binding development.
- **Node.js, optional**: Node.js 22 and npm are required only when packaging
  the VS Code extension from source.

## Build applications from source

```text
git clone https://github.com/aaronstevenwhite/neume
cd neume
cargo build --release --locked -p neume-cli -p neume-tui -p neume-lsp
```

The first build compiles the Panproto crates selected by the workspace's
current feature graph plus the tree-sitter grammars under the `group-music`
feature. The exact crate count can change when Panproto reorganizes packages,
so the pinned tag in the root `Cargo.toml` is authoritative. Expect 5-10
minutes on a recent workstation.

Subsequent builds are incremental. The executables are:

| Program | Unix path | Windows path |
| --- | --- | --- |
| CLI | `target/release/neume` | `target\release\neume.exe` |
| Terminal interface | `target/release/neume-tui` | `target\release\neume-tui.exe` |
| Language server | `target/release/neume-lsp` | `target\release\neume-lsp.exe` |

Copy the CLI and terminal interface into one directory on `PATH`. Keep the
language server in the checkout unless an editor client needs a custom path.
The packaged VS Code extension contains its own server.

Confirm that the two user-facing applications came from the same build:

```text
target/release/neume --version
target/release/neume-tui --version
```

On Windows, use the corresponding `.exe` paths.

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
Release. Replace `0.1.0` in the commands below with the version named by that
release. Verify the archive before extracting it.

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

The archive also installs maintained rehearsal inputs under
`share/neume/rehearsal` inside its top-level directory. They let you verify the
same installed binary without locating a source checkout. For example:

```text
neume parse /path/to/neume-0.1.0-TARGET/share/neume/rehearsal/first-sound.neu
neume play /path/to/neume-0.1.0-TARGET/share/neume/rehearsal/first-sound.neu \
  --output /tmp/neume-first-sound.wav --seconds 1
```

The release workflow additionally locks the installed project specification,
parses its installed audio profile, and activates its exact sandboxed Wasm
component. `provenance.json` records the source, license, purpose, and digest
of every rehearsal file.

The release also provides `SHA256SUMS` for users who mirror every asset. An
adjacent checksum is simpler when downloading one archive. Do not run
`sha256sum --check SHA256SUMS` against a partial download directory because
the command will correctly report every absent release asset as missing.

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
Apple silicon. The release workflow tests every wheel with Python 3.10 and
Python 3.14. The package metadata permits later Python 3 versions, but a
runtime outside the tested pair is not part of the release evidence.

For an offline installation, download the matching `.whl` from the GitHub
Release, verify it against `SHA256SUMS`, then install that exact file:

```text
python -m pip install ./neume-0.1.0-cp310-abi3-PLATFORM.whl
```

Use the wheel's actual platform tag in place of `PLATFORM`.

For binding development from a checkout, use Maturin instead:

```text
python -m pip install "maturin>=1.8,<2" "pytest>=8,<10"
maturin develop -m crates/neume-py/Cargo.toml
python -m pytest crates/neume-py/tests
```

Do not use a development install as evidence that a release wheel is complete.
The release workflow tests imports and the Python suite against installed
artifacts.

## Install the VS Code extension

Download the VSIX that matches the machine running VS Code. The available
suffixes are `linux-x64`, `darwin-x64`, `darwin-arm64`, and `win32-x64`.
The extension requires VS Code 1.91 or newer.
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

From a source checkout, parse a complete composition:

```text
cargo run --release -p neume-cli -- parse examples/compositions/microhouse_d_dorian.neu
```

The CLI prints a one-screen summary of the declaration count and declines if the source is malformed.

Create a host-specific profile with
[Play through the built-in synth](play-with-builtin-synth.md), then replace the
placeholder in the live command:

```text
cargo run --release -p neume-cli -- play examples/compositions/microhouse_d_dorian.neu \
  --audio-profile /path/to/studio.toml
```

Plays the four-minute microhouse track through the persistent output and exact
configuration selected by your audio profile. Press Ctrl-C to stop.

For an archive installation, run the same commands without the Cargo prefix:

```text
neume parse /path/to/composition.neu
neume play /path/to/composition.neu --audio-profile /path/to/studio.toml
```

## Common installation issues

- **`linker error: unable to find framework CoreAudio`** on macOS: install Xcode command-line tools via `xcode-select --install`.
- **`alsa: cannot open default device`** on Linux: install `libasound2-dev` and ensure your user is in the `audio` group.
- **A source build needs an unavailable dependency**: update to the exact
  Rust 1.94 toolchain, keep `Cargo.lock`, and rebuild with the `--locked`
  commands above. Panproto is pinned by tag in the workspace.
- **`pip` cannot find a matching wheel**: confirm that Python is at least 3.10
  and that the platform is Linux x86-64, macOS Intel or Apple silicon, or
  Windows x86-64.
- **Python imports the checkout**: leave the repository directory and print
  `neume.__file__` again. Remove stale editable installs from the environment.
- **The extension cannot start its server**: confirm that the VSIX target
  matches the editor host and that `neume.server.path` is empty.

## See also

- [Tutorial: your first sound](../tutorials/01-first-sound.md)
- [Reference: CLI](../reference/cli.md)
- [Upgrade a prerelease installation](./upgrade-prerelease.md)
- [Install the VS Code extension](./install-vscode-extension.md)
