# Release artifacts

This page defines the current prerelease distribution contract. A release tag,
workspace packages, Python distribution, and VS Code extension share one
version.

No Neume release has been published yet. The tables specify the artifacts and
channels enforced by the checked-in construction and publication workflow for
the first tag.

## Canonical channels

| Surface | Canonical channel | Artifact |
| --- | --- | --- |
| CLI and TUI | GitHub Releases | Target-specific archive containing both binaries |
| Python | PyPI | Python 3.10 stable ABI wheel |
| VS Code | VS Code Marketplace | `aaronstevenwhite.neume` extension |
| Rust foundations | Crates.io | Public foundational library crates |
| Book and Python API | GitHub Pages | Static documentation site |

Application crates are not published as a Cargo installation surface. Install
the CLI and TUI from the same GitHub Release archive.

## Native archive matrix

| Operating system | Architecture | Rust target | Format |
| --- | --- | --- | --- |
| Linux | x86-64 | `x86_64-unknown-linux-gnu` | `.tar.gz` |
| macOS | Intel | `x86_64-apple-darwin` | `.tar.gz` |
| macOS | Apple silicon | `aarch64-apple-darwin` | `.tar.gz` |
| Windows | x86-64 | `x86_64-pc-windows-msvc` | `.zip` |

An archive is named:

```text
neume-VERSION-TARGET.EXTENSION
```

Its top-level directory contains:

```text
neume-VERSION-TARGET/
├── bin/
│   ├── neume
│   └── neume-tui
├── LICENSE
└── README.md
```

Windows binary names end in `.exe`.

Every archive has an adjacent `.sha256` file. The release also contains
`SHA256SUMS`, which covers every attached archive, wheel, VSIX, documentation
bundle, and Rust package archive.

## Python wheel matrix

| Platform tag family | Architecture | Minimum Python |
| --- | --- | --- |
| manylinux 2014 | x86-64 | 3.10 |
| macOS universal2 | Intel and Apple silicon | 3.10 |
| Windows | x86-64 | 3.10 |

The extension module uses Python's `abi3` stable ABI with Python 3.10 as the
minimum. Release construction installs the built wheels and runs the Python
suite on Python 3.10 and Python 3.14 across all three operating systems.

## VS Code artifact

The VSIX is named:

```text
neume-VERSION-EDITOR-TARGET.vsix
```

It contains the language declaration, language configuration, TextMate
grammar, theme, license, bundled language client, and native `neume-lsp`
binary. The editor targets are `linux-x64`, `darwin-x64`, `darwin-arm64`, and
`win32-x64`.

The release workflow builds each native server on its target runner, checks
its version, packages it into the matching VSIX, extracts that VSIX, and runs
the packaged binary's version probe before publication. Marketplace
publication uploads all four target packages for one extension version.

## Public Rust crates

The public foundational set is:

- `neume-core`;
- `neume-cat`;
- `neume-hierarchy`;
- `neume-bus`;
- `neume-package`.

The release job packages and rebuilds each generated registry manifest in
dependency order. No public crate may depend on an unpublished internal crate.
Other workspace crates remain explicit implementation details and use
`publish = false`.

## Documentation

The GitHub Pages site contains:

- the complete Rust book;
- generated API documentation for the installed Python wheel.

The same content is attached to the GitHub Release as:

```text
neume-VERSION-documentation.tar.gz
```

Its adjacent checksum supports offline documentation installation.

## Release status

Every release is marked as a GitHub prerelease. The release notes list changes
since the prior tag and repeat that compatibility is not promised.

Tags are immutable. If publication fails after one external registry accepts
an artifact, maintainers publish a new version instead of replacing the
existing tag or silently changing attached files.

## See also

- [Install and set up](../how-to/install.md)
- [Upgrade a prerelease installation](../how-to/upgrade-prerelease.md)
- [Install the VS Code extension](../how-to/install-vscode-extension.md)
