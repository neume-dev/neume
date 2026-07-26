# Install the VSCode extension

The neume VSCode extension provides syntax highlighting and a colour theme for `.neu` files. It is purely declarative: it contributes a language definition, a TextMate grammar, and the "neume Dark" theme. It does not run the compiler, so there are no inline diagnostics, no parameter inspector, and no settings to configure.

## Status

The extension is not yet published to the VSCode marketplace. The current workflow is to install from the workspace's `editors/vscode/` directory (when present in your checkout). If `editors/vscode/` is missing in your tree, syntax highlighting is still available through tree-sitter editors that consume `crates/neume-grammar` directly (Helix, Zed, Emacs with tree-sitter-mode).

## Install locally

Open VSCode in the workspace root:

```text
cd neume
code .
```

Then:

1. Open the Command Palette (`Cmd/Ctrl-Shift-P`).
2. Run `Developer: Install Extension from Location...`.
3. Select the `editors/vscode/` directory.

VSCode reloads with the extension active.

## Verify

Open any `.neu` file. The status bar in VSCode should report "Neume" as the file's language. Comments, keywords, mini-notation strings, and transform names should be coloured. Select the "neume Dark" theme from the theme picker to match the colouring the extension ships.

## Editors other than VSCode

The same tree-sitter grammar at [`crates/neume-grammar/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-grammar) and the queries at `crates/neume-grammar/queries/highlights.scm` plug into:

- **Helix**: add `[[language]]` and `[[grammar]]` blocks for `neume` in `~/.config/helix/languages.toml` pointing at the workspace's grammar.
- **Zed**: drop the queries into Zed's tree-sitter directory.
- **Emacs**: install `tree-sitter` (the Emacs package) and load the neume grammar.
- **Neovim**: `nvim-treesitter` with a custom parser configuration.

## See also

- [Reference: grammar](../reference/grammar.md)
- [How-to: rebuild the tree-sitter grammar](./rebuild-grammar.md)
