# Browser parity inventory

Use this inventory when a browser workbench should preserve an existing
Neume capability. For example, scheduling a pattern should produce the
same events and evidence. A terminal chord that opens the diagnostics
pane can become a browser action that opens the same diagnostics.

The [workflow assignments](browser-parity.toml) reuse the book's feature
IDs and the native sources for command names, keyboard actions, widgets,
focus, and synth engines. Aliases follow their registered command.
Each group names a source owner and the browser work that needs it.

The action catalog owns ex-command names, aliases, argument hints, and
surface-specific availability. The terminal registers each handler by action
ID. A typed application client can discover the catalog and translate its
play and stop routes into application transport commands.
[Action catalog](../../crates/neume-app/src/actions.rs)

| Assignment | Acceptance target |
| --- | --- |
| Exact browser | Reuse the owner and compare its semantic results with the native results. |
| Equivalent browser | Preserve the task with browser controls and equivalent state or recovery evidence. |
| Companion | Preserve the native behavior through the authorized companion process. |
| Inherently native | Keep the operation in the companion and test the browser path to its projection or control. |
| Outside workflow | Maintain the distribution or pending design independently of browser task parity. |

These assignments describe planned browser behavior. Runtime and companion
conformance still need execution evidence. [Feature availability](../../book/src/reference/roadmap-boundaries.md)

The Strudel baseline defines the musical and workflow behavior the browser
workbench also needs to cover. [Strudel capability baseline](strudel-parity.md)

## Verify an inventory change

Run the check from the checkout root. It rejects entries missing an owner
or work reference and compares each assigned set with the current sources.
When a native capability changes, update its assignment alongside its
owner and the feature map.

```console
python3 scripts/check-browser-parity.py
```
