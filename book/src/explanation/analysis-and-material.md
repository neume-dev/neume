# Analysis is not material

An analysis is a typed, provenance-bearing assertion about a region of a
diagram. It is not the region, not the sounding material, and not an edit to
either.

This distinction is implemented in `neume-structure` and is central to
supporting several interpretations of the same music.

## In plain terms

One passage might simultaneously be described as:

- a root-position sonority in one analytical frame;
- a set class in another;
- an arrival on a melodic pole;
- a high-density phase of a cycle; and
- the result of a particular generative process.

Those descriptions can coexist, disagree, or be removed independently. The
notes, strokes, or other entities do not disappear when one interpretation is
removed.

Neume represents this with an immutable subject diagram and region plus an
`AnalysisOverlay` containing zero or more `Analysis` values.

## Subject and assertion

The subject side consists of:

- a `MusicalDiagram`;
- a `MusicalRegion` selecting entities, relations, and support within it; and
- the shared `DiagramScope`.

The assertion side consists of:

- an `AnalysisFrameRef`;
- a package-defined `AnalysisKind`;
- a typed payload;
- method, package, source, and parameter provenance;
- optional exact confidence;
- authority; and
- status.

`Analysis::new` validates that the context, region, and selected frame agree.
The analysis identity includes the subject and the full specification, so two
different frames or provenances do not collapse merely because their display
labels match.

## Status is semantic

The current carrier distinguishes three statuses:

- **descriptive**: an interpretation of material that already exists;
- **prescriptive**: a proposal that may be selected for later realization;
- **generated**: an analysis produced by a process and retained with that
  provenance.

Status is not confidence. A low-confidence descriptive analysis remains
descriptive; a prescriptive analysis is not made true merely because a solver
can realize it.

Status is also not authority. `AnalysisAuthority` records the source of the
claim separately, rather than treating “authored,” “inferred,” or
package-specific authority as an ordering hidden inside confidence.

## Zero, one, or many interpretations

`AnalysisOverlay` is valid when empty. This is important: a diagram does not
need a chord label, modal label, or formal function to exist.

Adding an analysis validates its subject and stable identity. Querying by kind
or frame does not declare competing analyses compatible; it only retrieves
what was recorded. A package-specific layer may compare or reconcile two
analyses when it has an explicit relation for doing so.

Removing an analysis returns that analysis and leaves the subject diagram and
region untouched. The implementation tests this directly. This is the
operational meaning of “analysis is not material.”

## From prescription to realization

A prescriptive analysis can be selected with
`AnalysisOverlay::select_for_realization`. The result is an
`AnalysisRealizationRequest`.

That method does not:

- choose performers or register;
- run a solver;
- rewrite the diagram;
- create concrete entities;
- schedule events; or
- claim that the prescription is culturally authoritative.

It records an explicit request and an `AnalysisDerivationEdge` from the
analysis to a pending realization identity. The later realization request adds
a typed transform, hard and soft policy, seed path, and structural provenance.

A descriptive or generated analysis cannot be selected through this method as
though it were prescriptive. The caller must create an explicit new
prescriptive assertion if that is the intended musical act.

## Why annotations should not become identity fields

Suppose a sounding region is first labeled `C6`, then reanalyzed as `Am7/C`.
If that label were stored as the sounding structure's identity:

- reanalysis would rename or replace the material;
- two analysts could not disagree without duplicating events;
- history could not distinguish an interpretive edit from a musical edit; and
- realization provenance would confuse what sounded with what was asserted.

An overlay avoids those failures. The region remains the subject. Each
analysis carries its own frame, provenance, authority, and status.

## Descriptive and prescriptive information can interact

Keeping layers separate does not make analysis irrelevant to composition.
It makes the interaction explicit.

A realization request may use:

- a prescriptive analysis as its selected abstract input;
- descriptive analyses as additional context or candidate evidence;
- hard constraints derived from authored requirements; and
- soft policies informed by one analytical frame.

The resulting diagram is new material with a derivation. It does not mutate
the source analysis into notes or retrospectively turn a hypothesis into a
fact.

## Implementation boundary

Implemented now:

- analysis frames, kinds, payloads, provenance, confidence, authority, and
  status;
- immutable overlays with zero-or-more analyses;
- queries by kind and frame;
- strict scope and subject validation;
- explicit selection of prescriptive analyses for realization;
- registered bounded realization search and provenance-complete
  materialization from selected requests;
- Panproto round trips for analysis carriers; and
- CLI and TUI views for regions, overlapping analyses, derivations, candidates,
  and realized structure.

The remaining boundary is narrower:

- package-qualified DSL components can produce analyses and realization plans,
  but the language has no first-class general syntax for constructing and
  querying arbitrary `AnalysisOverlay` values; and
- package-specific compatibility or contradiction relations between analyses;

## Mathematical and cultural limits

The overlay proves no analytical theory correct. It guarantees that assertions
are typed, scoped, identifiable, and attributable.

Likewise, recording a package, citation, or authority is necessary but not
sufficient for a responsible cultural model. A package must still state:

- whose terminology it uses;
- what repertory or practice bounds its claims;
- whether a value is descriptive, pedagogical, prescriptive, or generative;
- which disagreements it cannot represent; and
- what musical knowledge remains outside the model.

Structural validity cannot settle those questions.

## See also

- [Theory-indexed diagrams and explicit context](./theory-indexed-diagrams.md)
- [Realization: feasibility, preference, and materialization](./realization-boundary.md)
- [Representing musical traditions without flattening them](./representing-traditions.md)
- [Verification scopes and claim boundaries](./verification-limits.md)
