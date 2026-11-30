# Browser capability inventory

The inventory describes which native behaviors have a direct browser
counterpart and which require a different interface or a companion.
For instance, a browser can display the same compiler diagnostic
in response to a button even when the terminal uses a key chord.

The inventory links each group to a source owner and tracks the
features, commands, aliases, key actions, widgets, focus targets,
and synth engines that group covers. The action catalog is the source
for ex-command names, argument hints, and available surfaces.
[Native workflow assignments](browser-parity.toml) ·
[Action catalog](../../crates/neume-app/src/actions.rs)

| Classification | What to compare |
| --- | --- |
| Exact browser | The semantic result produced by the shared source owner |
| Equivalent browser | The task, its result, and recovery behavior through browser controls |
| Companion | Native behavior accessed through an authorized companion process |
| Inherently native | The native operation and its browser-facing projection or control, if one is provided |
| Outside workflow | An independent distribution concern or design outside the comparison |

A classification records the kind of comparison a capability needs.
The executable examples establish what the portable runtime already
does. For live-coding workflows from a separate system, see the
[Strudel baseline](strudel-parity.md). [Browser fixture scope](README.md#application-boundaries) ·
[Feature availability](../../book/src/reference/roadmap-boundaries.md)

## Verify an inventory change

Run the check from the checkout root. A native concept, action,
widget, focus target, or synth engine needs exactly one assignment
whose source owner exists. Add or update its classification alongside
the change to its owner.

```console
python3 scripts/check-browser-parity.py
```
