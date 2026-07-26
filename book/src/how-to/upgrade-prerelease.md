# Upgrade a prerelease installation

Neume does not preserve compatibility between prerelease versions. Upgrade the
applications, Python package, editor extension, source files, project files,
and external packages as one coordinated change.

No Neume release has been published yet. The `0.1.0` commands on this page
show the contract for the first tagged prerelease. Substitute the exact target
version after releases begin.

## Before upgrading

Record the version of each installed surface:

```console
neume --version
neume-tui --version
python -c "from importlib.metadata import version; print(version('neume'))"
code --list-extensions --show-versions | grep aaronstevenwhite.neume
```

Commit your `.neu` sources and any external package definitions to version
control. Export important projects to the current version's supported output
formats. An export is a musical interchange artifact, not a promise that every
Neume-specific structure can be reconstructed from it.

Read the target release notes before replacing anything. Notes are generated
from the repository history and call out clean language, API, schema, and
project-format changes.

## Verify the downloaded artifacts

Download `SHA256SUMS` from the target GitHub Release and place it beside the
artifacts you intend to install. The complete manifest covers every release
asset, so verify only the lines for files you downloaded.

On Linux, verify one file by filtering its exact name:

```console
grep '  neume-0.1.0-x86_64-unknown-linux-gnu.tar.gz$' SHA256SUMS |
  sha256sum --check -
```

On macOS:

```console
grep '  neume-0.1.0-aarch64-apple-darwin.tar.gz$' SHA256SUMS |
  shasum -a 256 -c -
```

On Windows, calculate each digest and compare it with the matching line:

```powershell
Get-FileHash -Algorithm SHA256 .\neume-0.1.0-x86_64-pc-windows-msvc.zip
```

Native and documentation archives also have adjacent `.sha256` files. These
are convenient when verifying one archive. Do not install an artifact whose
digest differs.

## Replace the CLI and TUI together

Extract the target archive and replace both binaries from the same directory.
Do not mix a new CLI with an older TUI.

On Linux or macOS:

```console
install neume-0.1.0-aarch64-apple-darwin/bin/neume ~/.local/bin/
install neume-0.1.0-aarch64-apple-darwin/bin/neume-tui ~/.local/bin/
neume --version
neume-tui --version
```

Use the archive target appropriate for your machine. On Windows, replace both
`.exe` files in the directory already on `PATH`, then open a new terminal.

## Upgrade Python

Install the exact target version into the environment that uses Neume:

```console
python -m pip install --pre --upgrade --no-cache-dir "neume==0.1.0"
python -c "from importlib.metadata import version; print(version('neume'))"
```

Neume wheels use the Python 3.10 stable ABI. Current release construction
tests the minimum Python 3.10 runtime and the newest supported runtime on Linux,
macOS, and Windows.

Recreate disposable virtual environments instead of layering a prerelease over
an environment with stale local builds.

## Upgrade the editor extension

Install the VSIX attached to the same release, or update through the VS Code
Marketplace when the release is available there:

```console
code --install-extension neume-0.1.0-darwin-arm64.vsix --force
```

Choose `linux-x64`, `darwin-x64`, `darwin-arm64`, or `win32-x64` for the
machine that runs VS Code. Each targeted VSIX contains the matching
`neume-lsp` binary, so replacing the extension replaces its default language
server as one unit.

Reload VS Code after installation. Remove any `neume.server.path` override
unless you deliberately built the exact target release from source. Run
`Neume: Show Language Server Output` and confirm that the bundled server
starts, then exercise diagnostics or package help in a `.neu` file.

## Upgrade a source checkout

Fetch the target tag, inspect it, and build with its committed lock file:

```console
git fetch --tags
git checkout v0.1.0
cargo build --release --locked -p neume-cli -p neume-tui -p neume-lsp
```

Replace all locally installed executables from that build together. If you
build the extension, package the target's language server and JavaScript
client from the same checkout. Do not combine a new source tree with an old
lock file or an old `neume-lsp`.

## Rebuild external Rust packages

Update the Neume crate versions in every external package, regenerate its lock
file, and run its package contract tests. Foundational crates are published as
registry packages, while application and implementation crates remain private
workspace details.

Do not add compatibility adapters merely to preserve a superseded prerelease
surface. Update the external package to the new structural contract.

The public foundational crates are `neume-core`, `neume-cat`,
`neume-hierarchy`, `neume-bus`, and `neume-package`. Other workspace crates are
not a registry integration surface.

## Validate owned sources

Run the new parser and scheduler over every owned `.neu` file:

```console
find examples -name '*.neu' -print0 |
  while IFS= read -r -d '' file; do
    neume parse "$file"
  done
```

Then render or play representative pieces and inspect their structural
provenance. A source that parses can still require an explicit new package,
target, approximation policy, or capability selection.

Project snapshots are strict prerelease snapshots. If a project file no longer
loads, return to the old release, export the source and interchange artifacts
you need, then reconstruct the project with the new release. Neume does not
ship a compatibility conversion tool for unreleased formats.

The same policy applies to `.neu` source. Rewrite it for the target language.
There is no promise that an old source file will parse or retain its meaning.

## Roll back

If validation fails, reinstall every surface from the earlier release rather
than rolling back only one component. Restore the corresponding source and
project files from version control.

Report the failure with:

- both release versions;
- the affected platform and target archive;
- the smallest source or project that reproduces it;
- parser, scheduler, or language-server diagnostics;
- whether playback, export, highlighting, or package resolution was affected.

## See also

- [Install and set up](./install.md)
- [Install the VS Code extension](./install-vscode-extension.md)
- [Project format reference](../reference/project-format.md)
