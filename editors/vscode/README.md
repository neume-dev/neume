# neume for VSCode

Language support and colour theme for the neume DSL (`.neu`).

## What it provides

- **Syntax highlighting** for every construct described in
  `crates/neume-grammar/queries/highlights.scm`: directives,
  declarations, expressions, operators, pitch atoms, mini-notation,
  comments, numbers.
- **Language configuration**: line / block comments, bracket
  matching, auto-closing pairs, simple indentation rules for `do`
  / `end` blocks.
- **`neume Dark` colour theme** matching the TUI palette
  (`crates/neume-tui/src/theme.rs`). Voice = blue, section /
  cue / loop = green, transform = orange, kernel = purple, bus / device
  = cyan, directive / pitch atom = yellow / lavender.

## Install (from source)

```bash
cd editors/vscode
npm install -g @vscode/vsce
vsce package
code --install-extension neume-0.1.0.vsix
```

Then open any `.neu` file. The status bar should read **neume**.
Pick **neume Dark** under `View > Command Palette > Preferences:
Color Theme` for the palette to take effect.

## Token scope reference

| TextMate scope | Used for | Theme colour |
|---|---|---|
| `comment.line.number-sign.neu` | `# line comment` | `#7a8290` (fg_dim) |
| `comment.block.neu` | `/* block comment */` | `#7a8290` (fg_dim) |
| `storage.modifier.directive.neu` | `@bpm`, `@key`, `@bars`, etc. | `#e0d97a` (accent_clock) |
| `keyword.declaration.*.neu` | `bus`, `voice`, `section`, `loop`, `let`, `transform`, `improv`, `module`, ... | `#f7768e` (accent_motif) |
| `entity.name.type.bus.neu` | bus identifiers | `#7dcfff` (accent_device) |
| `entity.name.voice.neu` | voice identifiers | `#7aa2f7` (accent_voice) |
| `entity.name.section.neu` | section / loop / cue names | `#9ece6a` (accent_section) |
| `entity.name.transform.neu` | transform names | `#e0af68` (accent_transform) |
| `entity.name.kernel.neu` | improv kernel names | `#bb9af7` (accent_kernel) |
| `entity.name.module.neu` | module names | `#7dcfff` (accent_device) |
| `keyword.control.neu` | `if`, `then`, `match`, `do`, `automate`, etc. | `#f7768e` (accent_motif) |
| `support.type.neu` | `lfo`, `env`, `cc`, `osc`, `cv`, etc. | `#7dcfff` (accent_device) |
| `keyword.operator.composition.neu` | `|>`, `>>`, `||` | `#e0af68` (accent_transform) |
| `constant.other.pitch.neu` | `c4`, `a#3`, `db5` | `#bb9af7` (accent_kernel) |
| `constant.other.symbol.neu` | `:linear`, `:tag` | `#e0d97a` (accent_clock) |
| `string.quoted.double.mini.neu` | mini-notation `"bd ~ bd ~"` | `#9ece6a` (accent_section) |
| `constant.numeric.*.neu` | integers, floats, fractions | `#e0d97a` (accent_clock) |

## Limitations

- The TextMate grammar is regex-based, so context-sensitive cases
  (an identifier that is sometimes a voice name and sometimes a
  bus name depending on position) are coloured by the surrounding
  keyword. The TUI uses tree-sitter for the same job and is
  authoritative when the regex grammar is ambiguous.
- Tree-sitter language servers (rust-analyzer-style hover /
  go-to-definition) are not yet shipped; a future release will
  pair this extension with a language server that walks the AST
  via `crates/neume-dsl`.
