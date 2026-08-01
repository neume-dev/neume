# Neume for VS Code

Neume for VS Code provides compiler-backed language support for `.neu` source
files. Each platform-specific VSIX contains the matching `neume-lsp` binary,
so the extension and compiler services are installed as one versioned unit.

No Neume release has been published yet. The checked-in release workflow builds
and tests the artifacts described here for the first tagged prerelease.

The extension requires VS Code 1.91 or newer.

## Language features

The extension starts one language client for Neume documents and delegates
source meaning to `neume-lsp`. The server uses the same grammar, typed
elaborator, canonical formatter, stable source identities, and immutable
package registry as the command line application.

Available features include:

- syntax and typed package diagnostics;
- hover information with inferred types and stable core identities;
- package-aware and local completion;
- go to definition, references, and document-wide rename;
- canonical whole-document formatting;
- semantic tokens; and
- package contract help through `Neume: Show Package Help`.

The extension also includes the Neume language configuration, TextMate syntax
grammar, and the `neume Dark` colour theme.

## Install a packaged VSIX

Choose the VSIX matching the editor host:

| Host | VSIX suffix |
| --- | --- |
| Linux x86-64 | `linux-x64` |
| macOS Intel | `darwin-x64` |
| macOS Apple silicon | `darwin-arm64` |
| Windows x86-64 | `win32-x64` |

Install an artifact from the matching prerelease:

```console
code --install-extension neume-0.1.0-darwin-arm64.vsix
```

Download `SHA256SUMS` from the same GitHub Release and verify the exact VSIX
before installation. Use `sha256sum` on Linux, `shasum -a 256` on macOS, or
`Get-FileHash -Algorithm SHA256` on Windows.

Alternatively, run `Extensions: Install from VSIX...` from the Command Palette.
Reload VS Code, open a `.neu` file, and check for the `Neume` status item.
The item always includes text such as `Neume: Ready` or `Neume: Failed`; no
status depends on an animated icon.

After Marketplace publication begins, install the target-specific extension
with:

```console
code --install-extension aaronstevenwhite.neume
```

## Build and install from a checkout

Use Rust 1.94 or newer, Node.js 22, and npm:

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

On Windows, copy `target\release\neume-lsp.exe` to
`editors\vscode\server\neume-lsp.exe` and use the `win32-x64` target. Select
the target suffix for the machine running VS Code, even when the source tree is
shared with another machine.

The package command refuses to construct a VSIX when the native server is
missing or is not executable. Tests cover platform resolution and configured
path expansion before packaging.

Build and package only for the current operating system and architecture. The
release workflow uses four native runners to produce all supported targets.

## Commands

Open the Command Palette and run:

- `Neume: Restart Language Server` after investigating a server failure;
- `Neume: Show Language Server Output` for startup and protocol logs; or
- `Neume: Describe Language Server Status` to present the current starting,
  ready, stopped, or failed state in an editor notification; or
- `Neume: Show Package Help` to inspect validated package contracts from the
  server's application registry.

The package-help view is server data rendered as JSON. The extension does not
carry a second package list.

The status item has button accessibility information, and standard LSP
diagnostic messages contain `Help:` remediation. These are repository-tested
integration properties, not evidence from a VoiceOver, NVDA, JAWS, Orca, or
Narrator session. See the [workspace accessibility
status](../../book/src/reference/accessibility.md) before making an
accessibility or release-readiness claim.

## Settings

`neume.server.path`

: Overrides the bundled `neume-lsp` executable. Absolute paths, paths relative
  to the first active workspace, `${workspaceFolder}`, and `~` are supported.
  Leave this empty for normal packaged use.

`neume.server.arguments`

: Adds command-line arguments when launching the server.

`neume.server.environment`

: Adds environment variables to the server process.

`neume.trace.server`

: Selects `off`, `messages`, or `verbose` protocol tracing.

Changing a server setting restarts the client in order. Startup errors appear
as a notification and in the Neume output channel.

## Upgrade

Neume is fully prerelease and does not promise compatibility. Install the VSIX
from the same release as the rest of the Neume tools:

```console
code --install-extension neume-0.1.0-darwin-arm64.vsix --force
```

Do not retain a custom `neume.server.path` that points to an older checkout.
Remove the override to use the binary bundled with the upgraded extension.
The client and server form one prerelease unit and carry no cross-version
compatibility promise.

## Syntax and theme scopes

The TextMate grammar covers every construct represented by
`crates/neume-grammar/queries/highlights.scm`, including directives,
declarations, expressions, operators, pitch atoms, mini-notation, comments,
and numbers. TextMate highlighting is lexical. Compiler-backed diagnostics and
semantic tokens remain authoritative when a token's meaning depends on context.

Select `neume Dark` through `Preferences: Color Theme` to use the palette
shared with the terminal interface.
