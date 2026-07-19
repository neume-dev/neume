# Switch language views in the TUI

## Open the picker

In the TUI:

- **Alt-Shift-V** (primary; works on every terminal).
- **Ctrl-Shift-L** (Kitty-protocol terminals only).
- **`:language`**, **`:lang`**, **`:view`** (ex-commands; keyboard-free fallback).

The picker lists seven views: Native (.neu), Lilypond, ABC notation, SuperCollider, Csound, Tidal mini-notation, Tidal Cycles. Arrow keys navigate, Enter selects, Esc cancels.

## Edit in a foreign view

Selecting a non-native view re-renders the source pane in that language. The buffer is now editable as that language's source. Save with **Alt-s** (or `:save`); the inverse lens folds your edit back into the canonical neume schema.

The lens laws guarantee:

- Switching to a view and back to Native preserves the schema (modulo declared complement).
- Edits in the foreign view that introduce constructs without a neume equivalent are stored in the complement and re-emitted when you switch views again.

## Watch the playback highlight

While the transport is running, the source pane lights up the firing voices and tokens. The highlight follows the active language view: in Tidal Cycles view, the highlighted token is the Tidal `bd` in the `s "bd ~ bd ~"` string; in Lilypond view, the highlighted token is the `c, 4` quarter note.

## Lossy views

TidalMini is documented as lossy: it shows only one voice's mini-string. Switching to TidalMini and back loses every other voice and the bpm. A warning banner appears in the TUI when you switch to TidalMini on a multi-voice program.

The remaining foreign views (Lilypond, ABC, SuperCollider, Csound, Tidal Cycles) are lossless: the round-trip is identity modulo the lens's declared complement.

## See also

- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Reference: foreign-language bridges](../reference/foreign-languages.md)
- [Explanation: foreign bridges as lenses](../explanation/foreign-bridges.md)
