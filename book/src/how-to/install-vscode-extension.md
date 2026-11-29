# Install the VS Code extension

The Neume extension provides compiler-backed editing for `.neu` files. A
platform-specific VSIX contains both the JavaScript language client and its
matching native `neume-lsp` server. Syntax highlighting and the `neume Dark`
theme are included in the same package.

No Neume release has been published yet. Marketplace and GitHub Release
installation become available with the first tagged prerelease. You can build
and verify the same package from a checkout now.

The extension requires VS Code 1.91 or newer. Source packaging requires Rust
1.97 or newer, Node.js 22, and npm.

## Choose the artifact

Match the VSIX suffix to the machine that runs VS Code:

| Machine | VSIX suffix |
| --- | --- |
| Linux x86-64 | `linux-x64` |
| macOS Intel | `darwin-x64` |
| macOS Apple silicon | `darwin-arm64` |
| Windows x86-64 | `win32-x64` |

The native server inside one target's VSIX cannot run on another target.

## Install a release artifact

Download the matching VSIX and `SHA256SUMS` from one GitHub prerelease. Filter
the manifest to the exact VSIX you downloaded:

```console
grep '  neume-0.1.0-darwin-arm64.vsix$' SHA256SUMS |
  shasum -a 256 -c -
```

Use `sha256sum --check -` on Linux. On Windows, run
`Get-FileHash -Algorithm SHA256` and compare the digest with the matching
manifest line. Then install the VSIX from a terminal:

```console
code --install-extension neume-0.1.0-darwin-arm64.vsix
```

You can instead run `Extensions: Install from VSIX...` in the Command Palette.
For normal packaged use, leave `neume.server.path` empty. The client then
launches the server bundled in the extension.

When marketplace publication begins, search for publisher
`aaronstevenwhite` and extension `neume`. The marketplace package is still
target-specific, so VS Code selects the matching server artifact. The command
line equivalent is:

```console
code --install-extension aaronstevenwhite.neume
```

## Build from a checkout

From the repository root:

```console
cargo build --release --locked -p neume-lsp
mkdir -p editors/vscode/server
cp target/release/neume-lsp editors/vscode/server/neume-lsp
cd editors/vscode
npm ci
npm test
npm run package -- --target darwin-arm64 --out dist/neume-0.1.0-darwin-arm64.vsix
code --install-extension dist/neume-0.1.0-darwin-arm64.vsix
```

Select `linux-x64`, `darwin-x64`, or `darwin-arm64` for the current host. On
Windows, copy `target\release\neume-lsp.exe` to
`editors\vscode\server\neume-lsp.exe`, package with `--target win32-x64`, and
install the resulting VSIX.

The package command builds the JavaScript client, runs its tests, and refuses
to continue if the native server is absent. This is the same construction path
used by release automation.

Package only for the current operating system and architecture. The release
workflow uses native runners to construct all four targets.

## Verify editor intelligence

Open a `.neu` file and check the following:

1. The status bar shows textual state such as `Neume: Ready`. No state depends
   on interpreting an animated icon.
2. Invalid source produces an inline compiler diagnostic.
3. Hover over a local definition to see its inferred type and stable identity.
4. Invoke completion to see local names and installed package components.
5. Run `Format Document` on valid source.
6. Run `Neume: Show Package Help`, enter
   `org.neume.tonal.western`, and inspect the registry-backed response.
7. Run `Neume: Describe Language Server Status` and confirm that an editor
   notification says starting, ready, stopped, or failed.

Open the Problems view for invalid source and confirm the standard diagnostic
message contains a `Help:` line with parser hints or typed remediation. This
does not require a client to understand Neume-specific diagnostic data.

Run `Neume: Show Language Server Output` when startup or protocol behavior needs
inspection. `Neume: Restart Language Server` stops the current process and
starts a new one without reloading the editor.

These repository-level checks do not replace a physical screen reader or
clean-host installation run. The [accessibility status](../reference/accessibility.md)
lists the assistive-technology evidence required before a public claim.

## Configure a development server

Set `neume.server.path` only when developing a server from another checkout:

```json
{
  "neume.server.path": "${workspaceFolder}/target/release/neume-lsp",
  "neume.trace.server": "messages"
}
```

The path may be absolute, relative to the active workspace, start with `~`, or
contain `${workspaceFolder}`. Optional `neume.server.arguments` and
`neume.server.environment` settings adjust the child process. Changing a
server setting restarts the client.

Remove the override before validating a packaged release. Otherwise VS Code
will use the custom binary instead of the server inside the VSIX.

## Upgrade

Neume does not preserve compatibility between prerelease versions. Upgrade the
extension together with the CLI, TUI, Python package, sources, and external
packages:

```console
code --install-extension neume-0.1.0-darwin-arm64.vsix --force
```

Reload VS Code after replacement. Confirm that `neume.server.path` is empty,
then repeat the verification steps above. See
[Upgrade a prerelease installation](./upgrade-prerelease.md) for the complete
coordinated procedure.

Do not depend on extension or language-server protocol compatibility between
prereleases. The bundled client and server are one tested unit.

## Editors other than VS Code

Other editors can consume the tree-sitter grammar in `crates/neume-grammar`.
They do not automatically receive the VS Code client's package-help command or
server lifecycle management. A separate client should launch `neume-lsp` over
standard input and standard output and use the capabilities described in the
[language server reference](../reference/language-server.md).

## See also

- [Language server reference](../reference/language-server.md)
- [Accessibility status](../reference/accessibility.md)
- [Release artifact reference](../reference/release-artifacts.md)
- [Rebuild the tree-sitter grammar](./rebuild-grammar.md)
