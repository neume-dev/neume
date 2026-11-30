# neume-realize

A *realization* supplies the concrete choices left open by a musical
structure. For a chord sequence, those choices might be the pitches
and registers played by each voice. A `RealizationPolicy` distinguishes
constraints a candidate must satisfy from costs used to choose among
candidates. `RealizationEngine::realize` generates bounded candidate
layers, applies the policy, and compares paths with deterministic
ranking and exact costs.

Start with a package's generator and policy, then inspect the selected
path with `RealizationInspection`. The inspection carries alternatives,
hard rejections, anchors, and the frozen prefix when a live horizon
limits the search. Assignment and correspondence records let you
follow a realized output back to its source, including cases where
one source leads to several outputs or several sources share one
output.

In the engine examples you can see the same request go through
candidate generation and global selection, and check why a candidate
was ruled out. Event-bearing results also have a checked persistence
format. Neume uses the decoded plan to keep playback, rendering, export,
highlighting, and history on the same choices.
[Engine examples](tests/engine.rs) ·
[The realization boundary](../../book/src/explanation/realization-boundary.md) ·
[Structural system](../../book/src/reference/structural-system.md)

The engine lives in the workspace. The package supplies the musical
meaning of a candidate and the engine supplies the shared evaluation
and materialization protocol.

[MIT license](../../LICENSE)
