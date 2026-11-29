# Strudel capability baseline

Use this inventory to ask whether a musician can get the same musical
result or complete the same task in Neume. Use the native inventory when
you are carrying an existing Neume feature into the browser. [Native browser parity](browser-parity.md)

## Sources reviewed

The 29 November 2026 review records the Strudel REPL and the 50 pages
linked from the documentation navigation. It records the SHA-256 of
each rendered page and the exact anchors of all 549 entries in the
public function reference. The documentation deployment returned
27 November 2026 modification times. The Strudel repository HEAD
observed at review was `98b71bcb4d55fce58e562a4940494c23678cfa7a`.
The deployment fingerprints and the source revision identify separate
observations. [Pinned source index](strudel-public-baseline.json) ·
[Strudel documentation](https://strudel.cc/workshop/getting-started/) ·
[Strudel reference](https://strudel.cc/reference/) ·
[Strudel source revision](https://codeberg.org/uzu/strudel/commit/98b71bcb4d55fce58e562a4940494c23678cfa7a)

The reference and manual establish pattern and scheduling behavior. The
learning pages establish musical workflows, media, external instruments,
and visual feedback. The project, FAQ and offline pages establish
embedding, sharing, export and installable or offline use. This review
records the public baseline. Historical community posts and individual
community compositions fall outside it. [Strudel REPL manual](https://strudel.cc/technical-manual/repl/) ·
[Strudel integrations](https://strudel.cc/learn/input-output/) ·
[Strudel embedding](https://strudel.cc/technical-manual/project-start/) ·
[Strudel FAQ](https://strudel.cc/learn/faq/) ·
[Strudel offline guide](https://strudel.cc/learn/pwa/)

## Read a capability row

The manifest names the user action, source, Neume owner, browser work
item, capability tier and expected evidence for each of 44 groups. A
reference anchor belongs to one group. A guide can support several
groups. The web milestone tracks implementation and the evidence needed
to ship it. [Capability assignments](strudel-parity.toml) ·
[Neume web milestone](https://github.com/neume-dev/neume/milestone/2)

| Claim | Evidence to collect |
| --- | --- |
| Exact musical | Independent event, signal, audio or visual fixtures with a stated comparison and tolerance. |
| Equivalent workflow | A browser interaction or adapter fixture that verifies the same outcome, permission state and recovery. |
| Companion or bridge | Real or independently simulated device tests joined to browser bridge, timing and reconnect evidence. |
| Implementation detail | Review of helper APIs used to understand another capability. The resulting musical behavior has its own capability group. |

An `open` evidence state records a planned route and its acceptance
fixture. A `native-reference` state points to a current Neume primitive
that can be reused in that route. Both states leave browser acceptance
open. The browser release needs executed conformance or scoped device
evidence for each capability that it ships. The native prerelease has
its own release criteria. [Feature availability](../../book/src/reference/roadmap-boundaries.md)

Neume uses public behavior to write original teaching examples and
fixtures. Implement patterns and effects with typed Neume operations
and an independent runtime and interface. Use Neume-owned or separately
licensed assets and record asset provenance. Arbitrary JavaScript is
outside the executable product contract. A foreign translation route
may cover a declared subset of Strudel source after its own round-trip
tests. Any adoption of upstream implementation or media needs a
separate license and provenance review. [Strudel project license guidance](https://strudel.cc/technical-manual/project-start/#respect-the-license)

## Advance the baseline

Read the official upstream HEAD and capture the site into a temporary
file. The command downloads rendered documentation and outputs only
digests, source paths and function anchors.

```console
git ls-remote https://codeberg.org/uzu/strudel HEAD
python3 scripts/check-browser-parity.py --capture-strudel-baseline FULL_COMMIT > /tmp/neume-strudel-baseline.json
```

Review the changed pages and anchor assignments. Update the source
index, capability groups and review record together. Record the SHA-256
printed on standard error in the reviewed manifest. Notes for changed
capabilities should identify the closest Neume owner and a fixture that
can distinguish the described behavior. Update the browser work item
when a route needs different acceptance evidence.

```console
python3 scripts/check-browser-parity.py
python3 -m unittest discover -s scripts/tests -p test_browser_parity.py -v
```

CI checks the local baseline and manifest without fetching the site.
An added page or function anchor requires an assignment. A removed
anchor makes its old assignment obsolete. A changed page fingerprint
calls for review of the page content even when the headings match.
