# Switch semantic translation routes in the TUI

Use the language picker when you want to edit the current document through one
of its valid text routes.

## Open the picker

In the TUI, use any of these controls:

- **Alt-Shift-V** on ordinary terminals;
- **Ctrl-Shift-L** on terminals using the Kitty keyboard protocol; or
- `:language`, `:lang`, or `:view` as an ex-command.

Use the arrow keys to move, Enter to select, and Esc to cancel.

## Read the route labels

Each entry names both a target language and semantic capability, for example:

```text
SuperCollider (annotated score)
SuperCollider (cyclic pattern)
Tidal Cycles (structural transform)
```

The list is computed from the current source. The TUI projects the document
and constructs each target under the default no-loss policy before showing the
entry. It does not list every registered grammar.

A simple Neume voice can produce both score and pattern entries. Select the
one that matches your intended musical meaning. The application never chooses
between ambiguous capabilities by registry order.

## Edit a routed text document

Choose a route and edit the rendered target source. Save with **Alt-s** or
`:save`. When you switch again, the TUI projects the edited native source
through the active capability and retains its typed complement.

An unchanged projection preserves the checked exact source carrier. Supported
native edits update the selected focus. State outside that focus remains in the
capability-specific complement, such as score metadata, pattern tempo and bus
identity, base transform patterns, or tuning reference state.

If the edited source no longer belongs to the active capability, the switch is
rejected. The editor keeps the current buffer and displays a diagnostic naming
the route and failure.

## Understand which targets are absent

The picker contains text carriers only. Standard MIDI File routes are valid in
the library and CLI but produce binary bytes, so they are not shown as editable
TUI panes.

Other absent entries are semantic restrictions. Examples include:

- LilyPond has no structural transform route;
- SCL has only a tuning route;
- a raw Neume chord list has no MusicXML voice, entity, or onset slots;
- a dynamic Tidal orbit is not a routing witness;
- a dynamic Neume parameter expression is not an automation witness; and
- a nonidentity transform is not advertised for SuperCollider.

Use the CLI when you need a binary SMF conversion or an explicit lossy score
policy.

## Follow playback highlighting

While transport runs, highlighting follows native nodes in the active text
route. A Tidal pattern highlights mini-notation tokens. A LilyPond score
highlights notation tokens. A Csound score highlights score-event fields.

Highlighting is an editor projection. It does not establish that an independent
Tidal, LilyPond, Csound, or SuperCollider runtime executed the source.

## Check the evidence boundary

Route availability uses the current implementation and default policy.
Revision 8 evidence separately records the named route-law corpus. That corpus
is scoped evidence, not a promise over every grammar input.

Grammar shape, exact source bytes, semantic route laws, retained complement,
loss accounting, downstream parse, and downstream execution are independent
claims. The TUI does not promote one claim into another.

## See also

- [Tutorial: translate by semantic capability](../tutorials/04-language-views.md)
- [Reference: foreign-language translation](../reference/foreign-languages.md)
- [Explanation: capability-indexed partial lenses](../explanation/foreign-bridges.md)
