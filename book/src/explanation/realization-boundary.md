# Realization: feasibility, preference, and materialization

Realization is the explicit boundary between abstract musical structure and a
concrete expression of it. It is not scheduling, rendering, analysis, or model
validation.

The current `neume-realize` crate implements request, policy, correspondence,
derivation, result, rejection, and structural-diff carriers. It does **not**
yet generate candidates, evaluate transforms, choose an optimum, or
materialize scheduled events.

## In plain terms

“Voice this progression for four-note keyboard texture” contains several
different questions:

1. What concrete voicings are candidates?
2. Which candidates are impossible?
3. Among possible candidates, which are preferable?
4. How do choices across the whole progression interact?
5. Which concrete voice came from which abstract entity?
6. How do the chosen entities become timed backend events?

Collapsing these into one function makes it easy to treat an impossibility as
a high cost, optimize each moment greedily, or lose provenance at the final
event list. Neume gives each stage its own carrier.

## The boundary

```mermaid
flowchart LR
    A["Prescriptive analysis"] --> Q["Realization request"]
    T["Typed transform"] --> Q
    H["Hard constraints"] --> Q
    P["Soft policy and tie breaks"] --> Q
    S["Seed path and provenance"] --> Q
    Q --> G["Candidate generation (pending)"]
    G --> F["Feasibility filter (pending)"]
    F --> O["Global selection (pending)"]
    O --> R["Validated realization result"]
    R --> M["Materialization (pending generalized path)"]
    M --> E["Patterns and events"]
```

The current implementation has the boxes for the request and validated result.
The three search boxes and the generalized materializer remain integration
work.

## A request is a reproducible specification

`RealizationRequest` contains:

- an `AnalysisRealizationRequest`;
- a typed `TransformTerm`;
- a `RealizationPolicy`;
- a hierarchical deterministic seed path; and
- structural provenance.

Its stable identity is derived from those fields. Changing a hard constraint,
soft weight, transform subtree, or seed path produces a semantic change rather
than an invisible runtime option.

`structural_diff` reports those edits at their own level. It distinguishes,
for example, adding a hard constraint from changing a soft-policy weight.

The request is immutable evidence of intent. Constructing it does not perform
search.

## Hard constraints are not large penalties

`HardConstraint` is a mandatory predicate description. A violated hard
constraint produces `ConstraintViolation` evidence and makes the candidate
unreachable.

Examples of hard constraints might include:

- an instrument cannot produce a pitch;
- a bend exceeds the selected target's capability;
- required entities cannot be assigned;
- a package-defined directional movement is invalid; or
- a structural relation would be broken.

The core carrier does not implement those package predicates. It records their
stable kinds and typed parameters so a registered realizer can evaluate them.

A `RejectedCandidate` carries all recorded violations plus deterministic
tie-break diagnostics. It does not carry a finite soft cost pretending that
the candidate could still win.

## Soft policy ranks only feasible candidates

`SoftPolicyTerm` has:

- a stable package-defined kind;
- an exact non-negative rational weight; and
- typed parameters.

`RealizationPolicy` stores hard constraints and soft terms separately. It
canonicalizes them, rejects duplicate keys, and may declare an explicit order
for deterministic equal-cost tie breaking.

`ExactCost` is always finite. Infeasibility is represented outside it.
Consequently:

\[
\text{feasible candidate} \longrightarrow \text{finite soft cost},
\]

while

\[
\text{hard violation} \longrightarrow \text{unreachable}.
\]

This separation is implemented and tested. The actual evaluation of a
package's policy terms is pending.

## Weighted paths explain global choice

The weighted-path algebra in `neume-cat` represents unreachable paths
separately from reachable paths with exact vector costs. Sequential composition
adds costs. Alternative selection uses a declared deterministic ordering.

That algebra is suitable for global realization because a locally cheapest
candidate may force an expensive or impossible continuation. A path search can
compare complete compatible sequences rather than greedily committing at each
region.

The stronger algebraic claims are conditional:

- the base structure supplies the documented monoid behavior;
- an ordering policy may claim distributivity only when it is translation
  invariant and passes the relevant checks; and
- an algebraic path model does not itself provide a musical candidate graph.

The generalized candidate generator and global optimizer are not yet wired
into `neume-realize`. This chapter describes the boundary they must satisfy,
not a completed end-to-end solver.

## Projection and admissible lifts

`neume-cat` separates projection from construction.

A `ProjectionFunctor` maps concrete objects and morphisms back to their
abstract counterparts and checks endpoint, identity, and composition
preservation over supplied carriers.

An `AdmissibleLiftSystem` then asks whether a concrete morphism over an
abstract one is allowed and can return a chosen lift. A chosen lift is not
called cocartesian unless the requested factorization existence and uniqueness
properties are also checked.

`RealizationLiftBackend` is currently a marker over that admissible-lift
interface. It constrains future search backends to use the shared abstraction
instead of inventing an unrelated callback path. No production candidate
generator is implied by the marker.

## A result is evidence, not only output

`RealizationResult` contains:

- the concrete `MusicalDiagram`;
- a `CorrespondenceRecord`;
- an acyclic derivation graph;
- one origin trace for each concrete entity;
- concrete assignments;
- exact finite soft cost;
- equal-cost tie-break diagnostics; and
- structural provenance.

Construction validates cross-links:

- the correspondence names the supplied abstract and concrete diagrams;
- derivation inputs exist and are acyclic;
- every concrete entity has exactly one origin trace;
- traces name the result's correspondence and a matching transform step;
- abstract trace sources exist and are represented by branches; and
- assignments refer to concrete entities.

These checks prove that supplied result evidence is internally coherent. They
do not prove that the result is globally optimal, that candidate enumeration
was complete, or that the package's musical policy is appropriate.

## Materialization is the only event boundary

The intended final step turns a realized diagram into finite patterns,
automation, routing, and scheduled backend events. It must preserve:

- abstract, concrete, transform-step, correspondence, and derivation identity;
- temporal or cyclic support;
- deterministic assignment choices; and
- target capability decisions.

The audio callback must receive bounded runtime data, not run package
resolution, Panproto decoding, transform evaluation, solver search, or
derivation construction.

The existing workspace can schedule its legacy AST and patterns. The
generalized realized-diagram materializer is pending. Describing the
architectural boundary must not be mistaken for claiming that the new
source-to-sound path already executes.

## Current evidence and remaining work

Implemented:

- exact quantities and costs;
- separate hard constraints and soft policy terms;
- canonical policy construction and deterministic tie-break declarations;
- rejected-candidate evidence;
- realization requests with stable identity and localized diffs;
- correspondence, derivation, trace, assignment, and result validation;
- strict Panproto schemas and round-trip codecs for policies, rejected
  candidates, requests, correspondences, derivations, traces, assignments,
  and full results;
- finite projection, lift, preservation, correspondence, and weighted-path
  abstractions in `neume-cat`; and
- positive and deliberate-negative tests for those carriers.

Pending:

- package constraint and policy evaluators;
- candidate generation;
- complete/global search;
- transform evaluation;
- production realization backends;
- generalized DSL elaboration; and
- realized-diagram materialization into the runtime.

## See also

- [Analysis is not material](./analysis-and-material.md)
- [Transform classes and free typed terms](./typed-transform-terms.md)
- [Correspondence and changing cardinality](./correspondences-and-cardinality.md)
- [Scheduling and real-time safety](./scheduling-and-rt-safety.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
