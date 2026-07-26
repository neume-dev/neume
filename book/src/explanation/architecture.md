# Architecture

This chapter traces the current dataflow from `.neu` source text to audio
samples through the 34-crate prerelease workspace, then maps the same dataflow
onto the offline export paths (MIDI, MusicXML, Lilypond, Reaper RPP, WAV).
Some current stages are being replaced by the theory-indexed compilation
pipeline described in
[Theory-indexed musical structure](./generalized-musical-structure.md).
Because Neume is unreleased, the diagrams distinguish what runs now from the
clean target rather than presenting temporary crate boundaries as stable APIs.

## In plain terms

A neume program is a text file. Reading it and playing it goes through six stages:

1. **Parse**: tree-sitter reads the bytes and produces a syntax tree.
2. **Walk**: a typed walker turns the syntax tree into an in-memory `Program` (Rust structs).
3. **Schedule**: the `Program` is evaluated into a per-voice `Pattern<MidiEvent>` (a list of MIDI events tagged with start tick, duration, pitch, velocity, channel).
4. **Materialise**: the patterns become a `LiveRuntime` (tracks × scenes matrix, mixer, plugin host).
5. **Pump audio**: the audio callback advances the transport, drains the schedule, routes events to the synth or plugins, mixes outputs.
6. **Render or play**: the final stereo buffer goes to the audio device or to a WAV file.

Each stage is a separate crate or pair of crates. The pipeline is one-way (no stage rebuilds the upstream representation), so an edit to the source text re-runs from stage 1 with sub-millisecond latency on a typical workstation.

The target inserts semantic elaboration, transformation, and realization
between the AST and materialized patterns. That change keeps concise package
vocabulary out of the central scheduler:

```mermaid
flowchart LR
    A["Typed source AST"] --> B["Resolve package, theory, model, and context"]
    B --> C["Theory-indexed musical diagram"]
    C --> D["Typed transformation term"]
    D --> E["Realization request"]
    E --> F["Realized diagram and derivation"]
    F --> G["Materialized pattern and event provenance"]
    G --> H["Live runtime or file export"]
```

The existing direct schedule pass remains described below because it is still
executable during the migration. It is not the compatibility target.

## The dataflow diagram

```mermaid
flowchart LR
    A[.neu source<br/>bytes] -->|neume-grammar<br/>tree-sitter| B[Concrete<br/>syntax tree]
    B -->|neume-dsl::walk| C[Program AST]
    C -->|neume-dsl::schedule| D[HashMap voice -> Pattern]
    C -->|neume-dsl::denote| E[panproto-schema<br/>Schema]
    E -->|neume-history| H[panproto-vcs<br/>repository]
    E -->|neume-olog| O[Olog]
    D -->|neume-live::from_program| F[LiveRuntime]
    F -->|neume-rt::Engine| G[Audio out]
    F -->|neume-output| X[MIDI / MusicXML / RPP]
    F -->|neume-foreign| Y[Lilypond / ABC / SC / Csound / Tidal]
```

## Stage by stage

### Stage 1: parse (`neume-grammar`)

The tree-sitter grammar at [`crates/neume-grammar/grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js) reads the source bytes and produces a concrete syntax tree. The parser is compiled C generated from the grammar definition; the workspace's only `unsafe` block is the C FFI shim in `crates/neume-grammar/src/lib.rs`.

The parser is incremental: when the source changes by a small edit, tree-sitter reuses subtrees that did not change. Editor integration (the TUI, Helix, Zed) benefits from this on each keystroke.

### Stage 2: walk (`neume-dsl::walk`)

The walker at [`crates/neume-dsl/src/walk.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/walk.rs) consumes the syntax tree and produces a `Program`: a tagged-union AST of every statement and expression. The walker runs the lexical-position-tagging, type-checking, and theory-axis-binding passes; ill-typed programs surface as `WalkError`s here.

The `Program` shape lives in [`crates/neume-dsl/src/ast.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/ast.rs).
Top-level statements include `Stmt::VoiceDecl`, `Stmt::BusDecl`,
`Stmt::SectionDecl`, `Stmt::TransformDecl`, and `Stmt::LetDecl`.

### Stage 3: schedule (`neume-dsl::schedule`)

The schedule pass at [`crates/neume-dsl/src/schedule.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/schedule.rs) evaluates each `voice` declaration's RHS into a `Pattern<MidiEvent>`. This is the stage that resolves:

- Mini-notation strings into per-event MIDI data.
- `>>` and `||` combinators into shifted / merged event lists.
- `|>` transform applications by looking up the transform in the typed registry and calling its `apply` method.
- `repeat(N)`, `rest(N)`, `strip(...)`, `fade_in / fade_out` and other library combinators.
- `let`-binding references.

The output is a `HashMap<String, Pattern<MidiEvent>>` mapping voice names to materialised patterns. Plus per-voice metadata (which bus they route to), plus the section / scene structure.

### Stage 3': denote (`neume-dsl::denote`)

In parallel with the schedule pass, the denote pass at [`crates/neume-dsl/src/denote.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/denote.rs) emits a panproto-schema Schema for the program. This Schema is the input to the panproto-vcs repository ([`crates/neume-history`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-history)) and to the olog projection ([`crates/neume-olog`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-olog)). The denote pass is what makes neume programs versionable as schemas rather than as text.

### Stage 4: materialise (`neume-live::from_program`)

[`from_program`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/from_program.rs) takes the scheduled program and the program AST and builds a `Session`: tracks (one per voice), scenes (one per section), mixer state, send routes, plugin instances. The `LiveRuntime` ([`crates/neume-live/src/runtime.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/runtime.rs)) wraps the session with a command channel, transport state, and a launcher.

### Stage 5: pump audio (`neume-rt::Engine`)

The audio callback runs on a dedicated thread at the host audio buffer size (typically 256 or 512 frames). On each callback:

1. The transport's `advance(N_frames)` method moves the playhead.
2. The scheduler drains events whose start ticks fall within the new buffer.
3. Each event is dispatched to its bus's host: built-in synth, CLAP / VST3 plugin, external MIDI port, OSC sender, or CV out.
4. The synth and plugins render audio into per-bus buffers.
5. The mixer (`mix_block` in [`crates/neume-live/src/mixer.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-live/src/mixer.rs)) sums the bus buffers with their respective gains and pans into the master.
6. The send returns (reverb, delay, compressor) process their inputs into the master.
7. The master goes to the audio output (cpal) or to the WAV writer.

The audio callback is the only thread that touches audio buffers; all command flow (parameter changes, launch requests, scene transitions) goes through atomic / lock-free channels.

### Stage 6: render or play

`neume play` opens the default audio output via cpal and pumps audio until Ctrl-C. `neume play --output PATH.wav` swaps the audio device for an offline WAV writer running in tight-loop mode (no real-time pacing; the engine pumps audio blocks as fast as the host can handle, writing each into the WAV).

## The export paths

`neume export -i FILE -o PATH -f FORMAT` does not go through the LiveRuntime. Instead, after Stage 3 the schedule's `Pattern<MidiEvent>` per voice is fed to one of the writers in [`crates/neume-output/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-output) (or for Lilypond, the foreign-language bridge in [`crates/neume-foreign/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-foreign)). The result is a file, not a sound.

This is what makes neume composition reproducible: the same `.neu` source produces the same MIDI / MusicXML / Lilypond / Reaper RPP every time, because Stages 1-3 are deterministic and the writers are pure functions of the schedule. The only place randomness enters is in transforms with explicit seed arguments (`humanize(8, 4, 42)`) and in stochastic chooser expressions (`weighted_choice [...]`).

## Cross-cutting concerns

### Real-time safety

The generalized architecture stops at a tested control/audio boundary. DSL
parsing, package and Panproto work, transform evaluation, realization search,
and schedule materialization happen off the callback. The callback
non-blockingly takes an ownership token for its `AudioWorld`; contention
produces one silent block instead of priority inversion. Sparse schedule edits
cross as pre-materialized, capacity-bounded clip-slot replacements, and
retired patterns and sessions move to a teardown worker before they are
dropped.

This does not turn arbitrary plugin code into hard-real-time code, and several
legacy routing and telemetry branches still have narrower follow-up audits.
The precise guarantees, known limits, and fixed queue/fixture budgets are
recorded in the linked explanation rather than summarized as a blanket
"lock-free and allocation-free" claim.

See [Explanation: scheduling and real-time safety](./scheduling-and-rt-safety.md) for the full discipline.

### Language views

The TUI's language-view switching does NOT rebuild the LiveRuntime. Switching from Native to Lilypond view re-renders the source pane through the Lilypond bridge in `neume-foreign`, but the underlying schedule and runtime are untouched. Edits in a foreign view parse back through the inverse lens; on save the canonical `.neu` source is updated and the runtime reparses.

### Plugin hosting

CLAP and VST3 plugins live in-process. The engine boots them through `clack-host` (CLAP) and `vst3` (VST3); their audio rendering runs inside the audio callback, their MIDI input flows through the same scheduler as built-in voices, their native GUIs open via `objc2` on macOS (or future per-platform window managers).

### History and olog

The denote pass (Stage 3') produces a Schema. The Schema flows into:

- **`neume-history`**: a panproto-vcs repository. Each `save` commits a revision; `history diff` shows the structural difference between revisions; `history blame` traces attribution; `history merge` is a three-way Schema merge.
- **`neume-olog`**: a Spivak olog over the program's concepts (voices, buses, sends, groups, transforms, recipes). The olog is a categorical knowledge graph; queries like "which voices route through `room`?" become path queries.

## See also

- [Reference: crate map](../reference/crate-map.md) for what each crate does in isolation.
- [Explanation: scheduling and real-time safety](./scheduling-and-rt-safety.md).
- [Explanation: composition history](./composition-history.md).
- [Explanation: foreign bridges](./foreign-bridges.md).
