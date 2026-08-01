# Glossary

Terms used across the book, with one-sentence definitions and pointers to the chapter where each is treated in depth.

## A

**Arrangement mode.** A `.neu` program with explicit `section` declarations and no `loop`s: the timeline plays through once. See [Arrangement vs session](./explanation/arrangement-vs-session.md).

**Audition mode.** A `.neu` program with neither `section` nor `loop`: the runtime synthesises a default scene holding every voice and loops it.

**Asymmetric lens.** A pair `(get, put)` satisfying GetPut / PutGet / PutPut, in the formulation of @foster2007combinators. See [Lenses and round-trip laws](./explanation/semantics/06-transforms-and-optics.md).

## B

**Bar.** The unit of musical time defined by the meter. At default PPQ 480 and 4/4 meter, one bar = 1920 ticks.

**Bridge.** A grammar or semantic connection at one explicitly named layer.
A semantic translation bridge is indexed by capability, source language, and
target language. See [Foreign-language translation](./reference/foreign-languages.md).

**Bundle.** A function from axes to recipes, resolved from and projected back to genre metadata. See [Recipe sections and merge](./explanation/recipe-section-merge.md).

**Bus.** A named routing destination for events. Bound to a target (synth, plugin, MIDI, OSC, CV, device) or defined as a projection of another bus. See [Bus targets and routing](./reference/bus-targets.md).

## C

**Catamorphism.** A fold over an initial algebra; the canonical recursion scheme on a free hierarchy. See [Free hierarchy](./explanation/free-hierarchy.md).

**Complement.** Typed information outside a route focus that is retained so an
unchanged put can restore native state. Complement retention does not claim
native target behavior. See [Foreign bridges](./explanation/foreign-bridges.md).

**Composition.** (1) The application of a function to another's output (`f ∘ g`). (2) A finished neume program (a 128-bar piece, for example).

**Composition mode.** The TUI mode where the source pane has primary focus and the user edits `.neu` text. Contrasts with improv mode.

## D

**Diátaxis.** The documentation-framework split into Tutorials / How-to / Reference / Explanation that this book follows. <https://diataxis.fr>

**Denote pass.** The DSL pass that emits a `panproto-schema::Schema` for a parsed `.neu` program. Source: [`crates/neume-dsl/src/denote.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/denote.rs).

**Drum alias.** A short name (`bd`, `hh`, `cp`, ...) that resolves to a General-MIDI percussion pitch when used in a mini-notation string on a drum bus. See [Mini-notation](./reference/mini-notation.md).

## E

**Effect (algebraic).** A categorised operation against the program's
evaluation context (scheduling, transform application, schema denotation,
etc.). See [Effect monad](./explanation/effect-monad.md).

**Effect chain.** A sequence of DSP effects on a bus, applied in pipe order. See [How-to: write an effect chain](./how-to/write-effect-chain.md).

## F

**Fade-in / fade-out.** Transform that linearly scales velocity across a bar
window. See [Transform catalogue](./reference/transforms.md).

**Family (effect).** One of `sched`, `transform`, `bridge`, `schema`,
`kernel`, `recipe`, `bus`, `param`, or `rand`. See [Effect
families](./reference/effect-families.md).

**Fibration.** A functor from a total category to a base category with suitable cartesian lifts. Neume's recipe section/merge algebra does not itself establish this stronger structure. See [Recipe sections, projections, and realization lifts](./explanation/recipe-section-merge.md).

**Foreign-language bridge.** See *Bridge*.

**Free hierarchy.** The initial algebra `FreeHierarchy<E>` carrying every musical reduction (GTTM / Schenker / Narmour / nested-cyclic). See [Free hierarchy](./explanation/free-hierarchy.md).

**Free monad.** The monad on a signature whose terms are syntax trees of operations; the basis of neume's effect machinery.

## G

**Genre.** A coherent multi-axis bundle of recipes plus axis-spanning parameters. See [Genres](./reference/genres.md).

**GetPut, PutGet, PutPut.** The three classical lens laws
(@foster2007combinators). Neume's `FocusRegistry` checks them over an explicit
bounded sample carrier and records that scope in a certificate.

**Ghost notes.** Low-velocity grid hits added between primary onsets. The
`ghost` transform.

**GTTM.** Generative Theory of Tonal Music (@lerdahl1983generative). Time-span and prolongational reductions live in [`neume-hierarchy`](./explanation/free-hierarchy.md).

## H

**Handler.** A function from `Effect` to `Value` implementing an effect family. Handlers compose via `Chain<A, B>`. See [Effect monad](./explanation/semantics/07-effects.md).

**Humanize.** Transform that adds uniform timing and velocity noise. See
[Transform catalogue](./reference/transforms.md).

## I

**Improv mode.** The TUI mode where the session grid has primary focus and the user launches scenes live. Contrasts with composition mode.

**Improv kernel.** A stateful free-monad evaluator declared with `improv kernel KIND on VOICE ... where state ... handler ...`.

## L

**Lens.** A pair `(get, put)` satisfying the lens laws. One-way pattern
operations are transforms, not lenses. See [Transforms, lenses, and
round-trip evidence](./explanation/semantics/06-transforms-and-optics.md).

**Loop (declaration).** A session-view launchable cell declared `loop 'NAME' voices [...]`. Repeats indefinitely while launched.

## M

**Merge base.** The lowest common ancestor of two revisions in the history DAG. See [History](./explanation/composition-history.md).

**Mini-notation.** The string-literal pattern language inside `"..."` (kick / hat / pitched-note tokens, repeats, brackets, rests). Borrowed from Tidal Cycles. See [Mini-notation](./reference/mini-notation.md).

**Modulation source.** An LFO, envelope, envelope follower, or CC mapping that produces a stream of parameter values over time.

## O

**Olog.** Categorical knowledge graph in the sense of @spivak2012olog. Used for the workspace registry and per-revision program schemas. See [Olog projection](./explanation/olog-projection.md).

**Operad.** Algebraic structure of n-ary operations. The wiring-diagram operad organises typed bus composition. See [`neume-bus`](./reference/crate-map.md).

## P

**Pattern.** A list of events sorted by start tick, plus an overall span. The output of the schedule pass. See [Patterns and events](./explanation/semantics/05-patterns.md).

**Per-event highlight.** The token-level "now playing" highlight in the TUI source pane, computed from per-token byte spans in the mini-notation. Strudel-style (@roos2023strudel). See [Playback highlighting](./explanation/playback-highlighting.md).

**Pipe operator (`|>`).** Apply a transform to a pattern. See [Composition
operators](./reference/composition-operators.md).

**PPQ.** Pulses Per Quarter note. The PPQ constant (default 480) divides each quarter note into discrete ticks.

**Project file (`.neume-project`).** A JSON snapshot of runtime state for a `.neu` composition. See [Project file](./reference/project-format.md).

**Projection bus.** A bus defined as `bus NAME = EXPR` (an expression over other buses), rather than bound to an external target. See [Bus targets](./reference/bus-targets.md).

**Pushout.** A colimit shape in category theory with a universal mediating property. Neume's default-mediated genre merge does not claim to be one. See [Genre merge algebra](./explanation/genre-merge.md).

## R

**Recipe.** A named per-axis parameterisation. One per axis (pitch, rhythm, groove, motif, form, control, space, timbre, interaction). See [Recipes](./reference/recipes.md).

**Reduction.** A function from a `Pattern` to a `FreeHierarchy<MidiEvent>`. The five built-in reductions are GTTM time-span, GTTM prolongational, Schenkerian, Narmour, nested-cyclic. See [Free hierarchy](./explanation/free-hierarchy.md).

**Revision.** A content-addressed schema in the history repository. 64-char hex object id.

**Route capability.** One semantic translation focus: score, pattern,
transform, tuning, harmony, routing, or automation. See [Foreign-language
translation](./reference/foreign-languages.md).

**Round-trip.** A scoped equality at one declared layer, such as grammar shape,
exact source bytes, or a capability-specific focus plus complement. Evidence at
one layer does not establish the others.

## S

**Schedule.** The `HashMap<String, Pattern<MidiEvent>>` produced by the schedule pass. Maps voice names to materialised patterns. See [Schedule](./explanation/semantics/08-schedule.md).

**Schema.** A `panproto-schema::Schema`: a finite category of typed vertices and edges. The "denoted" form of any neume program; the basis for versioning, olog projection, foreign bridging.

**Section.** A named bar range with a list of voices, declared `section 'NAME' bars LO..HI voices SELECTOR`. See [Reference: declarations](./reference/declarations.md).

**Send.** A named FX return (`send NAME : EFFECT KW=V`) or a routing edge (`send SRC -> TGT amount=DB`). See [Bus targets](./reference/bus-targets.md).

**Session mode.** A `.neu` program with `loop` declarations and no `section` declarations. Launchable cells, no fixed timeline.

**Sidechain pump.** The amplitude-modulated ducking of non-kick voices in time with the kick, via a saw LFO on each non-kick voice's gain. See [Microhouse mixing](./tutorials/03-microhouse/06-mixing.md).

**Strudel.** Browser-based Tidal Cycles re-implementation (@roos2023strudel). The per-token playback highlight is borrowed from Strudel.

**Swing.** Transform that shifts odd-grid events by a small tick offset to add
shuffle feel.

## T

**Tick.** The unit of musical time. `Tick = i64` at PPQ resolution.

**Tidal Cycles.** The Haskell-host live-coding language (@mclean2010tidal) neume bridges to.

**Tidal mini-notation.** The string-literal pattern slice of Tidal, used as the surface for neume's `"..."` mini-notation. Its stateful view retains external program information in a typed complement; bare standalone text cannot encode that complement.

**Theory (axis).** A registered per-axis parameterisation. `theory pitch : dorian` binds the pitch axis to the dorian recipe. See [Recipes](./reference/recipes.md).

**Theory (panproto-gat).** A generalised algebraic theory: sorts, operations, equations. See [Why panproto?](./explanation/why-panproto.md).

**Three-way merge.** Schema merge over a common merge base. Neume does not currently claim its universal property as a categorical pushout. See [Composition history](./explanation/composition-history.md).

**Transport.** The runtime's playhead: tick position, tempo map, play / pause flag. Drives the audio thread.

## V

**View (language).** A renderable presentation of a program in a foreign DSL (Lilypond, ABC, SuperCollider, Csound, Tidal, TidalMini, or native Neume). Switchable in the TUI via Alt-Shift-V.

**Voice.** A `voice NAME on BUS = EXPR` declaration. Each voice has a name, a bus assignment, and a pattern. The schedule pass produces one `Pattern<MidiEvent>` per voice.

## See also

- [Reference: grammar](./reference/grammar.md) for the syntax these terms refer to.
- [Explanation: semantics](./explanation/semantics/index.md) for the formal definitions.
