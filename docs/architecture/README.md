# Architecture for contributors

Suppose a change lets the source specify a new kind of phrase. We
need to work out where its meaning is determined, how it becomes a
set of scheduled events, and what a saved project can keep about
those events. The walkthrough follows those transitions in one
place. Use the records below to find the owner and contract for
the transition you're changing.
[Follow a score from source to sound](../../book/src/explanation/architecture.md)

| If you're changing | Start with |
| --- | --- |
| A musical type, analysis, or realization policy | [Musical structure and realization](generalized-musical-architecture.md) · [Semantic glossary](generalized-musical-glossary.md) |
| Source syntax, typed elaboration, or scheduling | [Language and scheduling](generalized-musical-language-adr.md) · [Crate boundaries](generalized-musical-crate-boundaries.md) |
| A law or musical relationship | [Mathematical contracts](categorical-claims-audit.md) · [Reproducible behavior baselines](generalized-musical-behavior-baselines.md) |
| The frame events sent to a renderer | [Render batch ABI in Rust, C, and WASM](browser-render-abi.md) |
| Storage commits or revision recovery in a browser | [Browser storage fixtures](browser-storage.md) |
| How a native capability maps to the browser or Strudel | [Browser capability inventory](browser-parity.md) · [Strudel comparison and source versions](strudel-parity.md) |

## Application boundaries

An editor can submit a new source revision through the application
port and subscribe to the result. An OSC controller discovers
endpoints published by the live runtime and works against its transport.
That difference determines where to add a revision check and where
to read callback state.
[Application control](../../book/src/reference/application-control.md) ·
[OSC control input](../../book/src/reference/osc-control-input.md)

To reproduce one browser behavior, run the semantic, rendering, or
storage fixture that exercises it. For instance, the rendering fixture
runs the portable runtime in an AudioWorklet and checks the samples it
returns. The availability reference describes what you can use today.
[Browser and integration availability](../../book/src/reference/roadmap-boundaries.md)
