# Transform classes and free typed terms

`neume-transform` represents what a transformation is before any backend
evaluates it. The representation is a validated free typed term: it records
primitive operations and generic composition without baking every musical
operation into a Rust enum.

The crate currently owns declarations and traces. It deliberately does not
evaluate terms.

## In plain terms

A function from “music” to “music” says too little.

One operation may always return exactly one value. Another may fail outside a
register. Another may return alternatives, require optimization, consume a
seed, depend on live input, or vary continuously. Treating all of them as the
same callback hides behavior that affects composition, diagnostics, and
reproducibility.

A `TransformTerm` therefore records:

- a source sort;
- a target sort;
- a conservative evaluation profile;
- context and capability requirements;
- optional category-arrow evidence; and
- a tree describing how the operation was assembled.

## Sorts are qualified

An atomic `TransformSortRef` contains:

- the package reference that owns the vocabulary;
- theory and model identities; and
- a package-local sort name.

The local name alone is insufficient. Two packages may both export a sort
named `Row` or `Phrase` without making those sorts equal.

`TransformSort` currently has three structural forms:

- an atomic qualified sort;
- an ordered tensor of sorts; and
- a focused sort containing both the focus and its preserved complement.

Sequential composition requires adjacent target and source sorts to match.
Parallel composition derives tensor sources and targets from its children.
Focused composition checks the inner sort and the complement declared by the
registered optic.

## Evaluation classes are requirements, not adjectives

`TransformClass` currently distinguishes:

| Class | Required interpretation |
| --- | --- |
| `TotalDeterministicPure` | one deterministic result for every admitted input |
| `Partial` | typed failure remains possible |
| `Relational` | several results may be admitted |
| `Optimizing` | a policy or objective is required |
| `Stochastic` | a stable seed binding is required |
| `Interactive` | evaluation requires external/live input |
| `Continuous` | the result varies over time or another parameter |

A `TransformProfile` is a non-empty set of these requirements. Composition
joins profiles conservatively. Once an effectful class appears, an outer pure
wrapper cannot launder it back into `TotalDeterministicPure`.

This is an implementation property of the term validator. It does not yet mean
that every execution backend enforces every class, because generalized
evaluation is pending.

## The free syntax

`TransformExpression` currently contains only generic constructors:

- identity;
- package-defined primitive;
- sequential composition;
- parallel composition;
- lawful focus around a subterm;
- structural substitution;
- explicit choice among alternatives; and
- finite iteration under a registered iteration algebra.

There is no constructor named after jazz, serialism, raga, maqam, gamelan, or
another tradition. Package semantics enter through qualified primitive names,
typed payloads, model identity, and registration evidence.

“Free” here has a precise and limited meaning: the syntax tree records formal
composition before an evaluator interprets primitives. It does not mean that
all terms are automatically lawful, executable, invertible, or culturally
meaningful.

## Construction performs structural checking

The smart constructors reject:

- an empty transform profile;
- a stochastic primitive without a seed binding;
- a non-stochastic primitive with a spurious stochastic binding;
- sequential endpoint mismatches;
- parallel signatures that disagree with their tensor children;
- focus signatures that lose or change the declared complement;
- a substitution that is not a pure endomorphism;
- an invalid explicit choice; and
- iteration whose signature or registered algebra is incompatible.

Sequential construction also normalizes nested sequences and identities.
Normalization reduces representation drift; it is not by itself an
observational proof that a future evaluator preserves every musical meaning.

## Category arrows are optional and specific

A `TransformSignature` may attach a `CategoryArrowDeclaration`. That value
holds the stable key of a registry-ready model whose category laws have the
declared evidence.

Without that attachment, a transform is still a typed transform, but it is not
called a morphism. With it, the claim is only about the named category and
registered model. It does not imply:

- invertibility;
- stochastic or optimizing semantics;
- preservation by a realizer;
- a lens; or
- a culturally valid operation.

Composition checks that category-arrow declarations remain coherent. The law
evidence itself belongs to `neume-cat`'s registration and checker machinery,
not to the shape of the term.

## Focus is stronger than selection

A `FocusRegistration` names a focus, a registered model, and the complement
sort. It advertises:

- Get-Put;
- Put-Get;
- Put-Put; and
- complement preservation.

That contract is why an arbitrary selection callback is not a lens. A focus
term is valid only when its outer signature preserves the declared complement.
The registration key must resolve to actual law evidence before execution.

The term carrier stores the contract; it does not manufacture the proof.

## Terms and traces are different

A `TransformTerm` is an intention. A `TransformTraceStep` is immutable evidence
about one evaluated step. A trace links:

- the term;
- input and output entity identities;
- context and realization identities where applicable; and
- package-defined evidence.

The realization result requires traces for its concrete entities and checks
that they agree with the derivation and correspondence. That validates
evidence consistency after a backend supplies it.

The generic evaluator that turns arbitrary `TransformTerm` values into such
traces is still pending.

## Transform terms are not effect terms

`neume-effect::Term<R>` represents sequential effect requests and
continuations. `neume-transform::TransformTerm` represents typed musical
transformation syntax. They solve different problems.

An interactive transform may eventually be interpreted through effect
handlers, and a stochastic transform uses an explicit seed path, but a pure
transform should not be routed through an effect handler merely because one
exists. The transform profile determines which execution resources are
required.

The effect term's monad laws are tested observationally over bounded generated
programs. Those tests do not prove laws for `TransformTerm`; the two carriers
must not borrow one another's evidence.

## Current and pending boundary

Implemented now:

- qualified atomic, tensor, and focused sorts;
- signatures, profiles, context requirements, and optional category evidence;
- generic transform expressions and validation;
- canonical identities and Serde reconstruction;
- explicit stochastic seed bindings;
- trace-step carriers; and
- strict Panproto schemas and round-trip codecs for transform declarations,
  expressions, terms, and traces; and
- structural diffs through realization requests.

Pending:

- package primitive registration through the final package crate;
- generalized term evaluation over musical diagrams;
- handler wiring for interactive transforms;
- source-language elaboration into these terms;
- end-to-end execution from a term to realized and materialized output.

## See also

- [Effect terms and handlers](./effect-monad.md)
- [Correspondence and changing cardinality](./correspondences-and-cardinality.md)
- [Realization: feasibility, preference, and materialization](./realization-boundary.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
