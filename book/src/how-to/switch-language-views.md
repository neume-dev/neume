# Switch language views in the TUI

## Open the picker

In the TUI:

- **Alt-Shift-V** (primary; works on every terminal).
- **Ctrl-Shift-L** (Kitty-protocol terminals only).
- **`:language`**, **`:lang`**, **`:view`** (ex-commands; keyboard-free fallback).

The picker lists seven views: Native (.neu), Lilypond, ABC notation, SuperCollider, Csound, Tidal mini-notation, Tidal Cycles. Arrow keys navigate, Enter selects, Esc cancels.

## Edit in a foreign view

Selecting a non-native view re-renders the source pane in that language. The buffer is now editable as that language's source. Save with **Alt-s** (or `:save`); the inverse lens folds your edit back into the canonical neume schema.

For capabilities with positive registered evidence on the checked corpus, the
round-trip laws establish:

- Switching to a view and back to Native preserves the checked schema modulo
  its declared complement.
- Checked edits that introduce supported complement data are re-emitted when
  you switch views again.

This is scoped evidence, not a promise over every grammar input. The registry
records a grammar counterexample for full Tidal and a semantic-view
counterexample for multi-voice TidalMini. ABC's checked canonical section
repairs Panproto's beam-boundary defect from the parsed schema.

## Watch the playback highlight

While the transport is running, the source pane lights up the firing voices and tokens. The highlight follows the active language view: in Tidal Cycles view, the highlighted token is the Tidal `bd` in the `s "bd ~ bd ~"` string; in Lilypond view, the highlighted token is the `c, 4` quarter note.

## Lossy views

TidalMini is documented as lossy: it shows only one voice's mini-string. Switching to TidalMini and back loses every other voice and the bpm. A warning banner appears in the TUI when you switch to TidalMini on a multi-voice program.

The other foreign views pass the named semantic-`ProgramView` corpus. Full
Tidal still retains a separate grammar-level counterexample, so the UI does not
turn semantic success into an unrestricted grammar-law claim.

## See also

- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Reference: foreign-language bridges](../reference/foreign-languages.md)
- [Explanation: foreign bridges as lenses](../explanation/foreign-bridges.md)
