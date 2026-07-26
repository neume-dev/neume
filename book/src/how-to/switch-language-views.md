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

This is scoped evidence, not a promise over every grammar input. Every
registered grammar passes its named corpus. The ABC and full Tidal canonical
sections repair Panproto's beam-boundary and Haskell-application defects from
the parsed schema. The registry records a semantic-view counterexample for
multi-voice TidalMini.

## Watch the playback highlight

While the transport is running, the source pane lights up the firing voices and tokens. The highlight follows the active language view: in Tidal Cycles view, the highlighted token is the Tidal `bd` in the `s "bd ~ bd ~"` string; in Lilypond view, the highlighted token is the `c, 4` quarter note.

## Stateful TidalMini views

TidalMini shows one voice's mini-string. The view state retains bpm, that
voice's name and bus, every additional voice, package declarations, and other
program-level entries in a typed complement. Editing the displayed pattern and
switching back restores that complement exactly.

Bare TidalMini text cannot carry the complement. If a caller requests
standalone emission for a program with external state, the bridge returns an
explicit warning error listing what cannot be encoded. Use the normal stateful
view switch to preserve it.

The other foreign views pass the named semantic-`ProgramView` corpus. The UI
does not turn those scoped corpus results into an unrestricted grammar-law
claim.

## See also

- [Tutorial: switching language views](../tutorials/04-language-views.md)
- [Reference: foreign-language bridges](../reference/foreign-languages.md)
- [Explanation: foreign bridges as lenses](../explanation/foreign-bridges.md)
