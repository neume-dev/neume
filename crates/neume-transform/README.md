# neume-transform

A `TransformTerm` describes an operation on musical structure.
Its `TransformSignature` names the input and output sorts. For
instance, you can combine two typed primitives into a composition
and check that the first output fits the second input. The same
term vocabulary describes products and alternatives.

Put the declarations and handlers in a `TransformRegistry` and
call `evaluate` with the term and its input. The result carries
the steps taken. A structural focus can carry evidence for its
laws, and the execution classes let a caller distinguish
structural operations, analysis, realization, and materialized
work.

A package supplies the particular transformation, and this workspace
crate supplies the term and trace. To change the velocity or timing
of already materialized events, see `neume-pattern-transform`.
[Typed transform terms](../../book/src/explanation/typed-transform-terms.md) ·
[Transforms and optics](../../book/src/explanation/semantics/06-transforms-and-optics.md) ·
[Registry and evaluation examples](src/runtime.rs)

[MIT license](../../LICENSE)
