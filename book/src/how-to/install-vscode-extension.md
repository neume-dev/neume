# Install the VSCode extension

Build and install the neume language extension so `.neu` files in
VSCode get the same syntax colouring the TUI uses.

## Prerequisites

- VSCode (1.80 or later).
- Node.js 18+ with `npm`.

## Build the `.vsix`

```bash
cd editors/vscode
npm install -g @vscode/vsce      # one-time
vsce package
```

`vsce` reads `editors/vscode/package.json`,
`editors/vscode/language-configuration.json`,
`editors/vscode/syntaxes/neume.tmLanguage.json`, and
`editors/vscode/themes/neume-dark.json`. It packages them into a
single `neume-0.1.0.vsix` (or whatever the current version is)
in the same directory.

## Install

```bash
code --install-extension neume-0.1.0.vsix
```

Or, from inside VSCode, run **Extensions: Install from VSIX...**
from the command palette and pick the file.

## Activate

Open any `.neu` file. The status bar should read **neume**.

For the matching colour palette, switch to the **neume Dark** theme:

1. **Command Palette** (Cmd/Ctrl-Shift-P).
2. **Preferences: Color Theme**.
3. Select **neume Dark**.

## Verify

Open `examples/dsl/fugue_a_minor.neu`:

- `@bpm`, `@bars`, `@meter`, `@title` should be yellow (the
  directive scope, mapped to the `accent_clock` palette colour).
- `bus`, `let`, `voice`, `section`, `loop` should be pink (the
  `accent_motif` colour).
- The bus identifier (`epiano`, `organ`, `bass`) after `bus` and
  the bus reference after `on` should be cyan
  (`accent_device`).
- The section name (`'fugue'`) and any loop / cue names should be
  green (`accent_section`).
- The lens calls (`transpose`, `octave`) inside `|>` should be
  orange (`accent_lens`).
- Pitch atoms inside the mini-strings (`a4`, `c5`, `d5`) should
  appear in lavender (`accent_kernel`).

The TUI uses the same palette: launch
`cargo run -p neume-tui -- examples/dsl/fugue_a_minor.neu` and the
source pane should show identical colours.

## Updating the extension after a grammar change

If you edit `crates/neume-grammar/grammar.js` or
`crates/neume-grammar/queries/highlights.scm`, you also need to
keep `editors/vscode/syntaxes/neume.tmLanguage.json` in sync. The
TextMate grammar is regex-based and does not auto-derive from the
tree-sitter sources. After editing the `.tmLanguage.json`, repeat
the `vsce package` / `code --install-extension` cycle.
