# Strudel capability baseline

This baseline groups documented Strudel behavior by what a musician
can do with it. For instance, you can ask whether a rate change
produces the same timing or whether a musician can continue playing
the last working section after an edit fails. The native inventory
asks a different question about preserving behavior Neume already
exposes. [Native capability inventory](browser-parity.md)

## Pinned sources

The source index records the 51 pages and 549 function-reference
anchors in the 29 November 2026 capture. It pins rendered-page
SHA-256 digests and records the upstream repository revision separately.
These are independently identified observations of the published
documentation and source. [Source index](strudel-public-baseline.json) ·
[Strudel manual](https://strudel.cc/technical-manual/repl/) ·
[Strudel reference](https://strudel.cc/reference/) ·
[Source revision](https://codeberg.org/uzu/strudel/commit/98b71bcb4d55fce58e562a4940494c23678cfa7a)

## Read a capability row

Each of the 44 capability groups names the user task, sources, closest
Neume owner, and evidence that would support the comparison. A reference
anchor belongs to one group. A guide can support several groups.
[Capability assignments](strudel-parity.toml)

| Claim | Evidence |
| --- | --- |
| Exact musical | Independent event, signal, audio, or visual fixtures with a stated comparison and tolerance |
| Equivalent workflow | Browser interaction or adapter fixtures exercising the task, permissions, and recovery |
| Companion or bridge | Device and browser bridge checks covering timing and reconnect behavior |
| Implementation detail | A helper grouped with the musical behavior it supports |

In the manifest, `native-reference` identifies a Neume primitive with
a verified owner declaration. `open` identifies a comparison with
expected evidence. Browser availability depends on executed checks for
each capability. Use original Neume examples and fixtures to compare
observable behavior. Record the provenance of any external assets.
[Feature availability](../../book/src/reference/roadmap-boundaries.md) ·
[Strudel licensing guidance](https://strudel.cc/technical-manual/project-start/#respect-the-license)

## Refresh the source index

Capture the rendered documentation with the full upstream revision.
The command emits public page paths, digests, and function anchors.

```console
git ls-remote https://codeberg.org/uzu/strudel HEAD
scratch=$(mktemp -d)
python3 scripts/check-browser-parity.py --capture-strudel-baseline FULL_COMMIT > "$scratch/strudel-baseline.json"
printf '%s\n' "$scratch/strudel-baseline.json"
```

Review the changed pages. Update the index and capability assignments
together, and record the baseline digest printed on standard error in
the manifest. An added page or anchor needs an assignment. A removed
anchor retires its old assignment. A changed digest calls for a review
of the page, even when the headings still match.

```console
python3 scripts/check-browser-parity.py
python3 -m unittest discover -s scripts/tests -p test_browser_parity.py -v
```
