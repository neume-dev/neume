# neume-steer

Suppose you want to try several values for a transform argument
in one voice and keep the one that gives the closest contour.
A `Genome` identifies the expression paths and the values you
want to vary. Give it to `try_steer_genome` with a search
strategy and an objective. Candidates run through the usual
scheduler and the objective uses the registered analyzers.

The chosen candidate is still an ordinary `neume_dsl::Expr`.
You can format it as editable source and see which arguments
changed. Start with the contour objective example and the
search tests to see what the caller supplies.
[Contour score](../../examples/objective_contour.neu) ·
[Search implementation and examples](src/steer.rs) ·
[Generative surfaces](../../book/src/reference/generative-surfaces.md)

The search crate stays in the workspace. It varies the expression
paths you give it. Packages supply their own realization policies
for structural material.

[MIT license](../../LICENSE)
