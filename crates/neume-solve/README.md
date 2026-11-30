# neume-solve

A pattern template can leave some values open while fixing the
rest. Use `PatternTemplate` for those slots and `ScoreCsp` for
the constraints over their finite domains. The engine applies
propagators to rule out values, then searches and enumerates
assignments deterministically. It also has anytime control and
a refinement chain when callers want results before the full
search finishes.

The example below parses a score template and its constraints.
You can see how those declarations describe the variables and
then read the law tests for examples of propagation and search
over finite domains.

```sh
cargo run --locked -p neume-cli -- parse examples/solve.neu
```

This is the workspace solver for finite-domain holes. For a
package's musical realization policy, including retained
source-to-output correspondence, use the separate realization
engine.
[Constraint solver laws](tests/laws.rs) ·
[Generative surfaces](../../book/src/reference/generative-surfaces.md) ·
[Realization engine](../neume-realize/README.md)

[MIT license](../../LICENSE)
