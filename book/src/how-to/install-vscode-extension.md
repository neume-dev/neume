# Install the VSCode extension

The neume VSCode extension provides syntax highlighting, error squigglies, and a hover-tip parameter inspector for `.neu` files.

## Status

The extension is not yet published to the VSCode marketplace. The current workflow is to install from the workspace's `editor/vscode/` directory (when present in your checkout). If `editor/vscode/` is missing in your tree, syntax highlighting is still available through tree-sitter editors that consume `crates/neume-grammar` directly (Helix, Zed, Emacs with tree-sitter-mode).

## Install locally

Open VSCode in the workspace root:

```text
cd neume
code .
```

Then:

1. Open the Command Palette (`Cmd/Ctrl-Shift-P`).
2. Run `Developer: Install Extension from Location...`.
3. Select the `editor/vscode/` directory.

VSCode reloads with the extension active.

## Verify

Open any `.neu` file. The status bar in VSCode should report "Neume" as the file's language. Comments, keywords, mini-notation strings, and lens names should be coloured.

## Configuration

The extension reads `neume.cli.path` from your VSCode settings (defaults to `neume` on `PATH`). If you are running from the workspace without installing, set it to the workspace's `target/release/neume` binary:

```json
{
  "neume.cli.path": "/path/to/neume/target/release/neume"
}
```

## Editors other than VSCode

The same tree-sitter grammar at [`crates/neume-grammar/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-grammar) and the queries at `crates/neume-grammar/queries/highlights.scm` plug into:

- **Helix**: add `[[language]]` and `[[grammar]]` blocks for `neume` in `~/.config/helix/languages.toml` pointing at the workspace's grammar.
- **Zed**: drop the queries into Zed's tree-sitter directory.
- **Emacs**: install `tree-sitter` (the Emacs package) and load the neume grammar.
- **Neovim**: `nvim-treesitter` with a custom parser configuration.

## See also

- [Reference: grammar](../reference/grammar.md)
- [How-to: rebuild the tree-sitter grammar](./rebuild-grammar.md)
