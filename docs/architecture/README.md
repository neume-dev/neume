# Architecture for contributors

Start with the book's source-to-sound walkthrough. Use the design
records here when a change affects ownership, semantics, or the claims
we make about them. [Neume architecture](../../book/src/explanation/architecture.md)

| Record | What it specifies |
| --- | --- |
| [Musical structure](generalized-musical-architecture.md) | Theory-indexed structure, analysis, transformations, realization, and tradition packages |
| [Language ADR](generalized-musical-language-adr.md) | Typed values and explicit effects in the target language architecture |
| [Crate boundaries](generalized-musical-crate-boundaries.md) | Crate responsibilities and dependency directions |
| [Semantic glossary](generalized-musical-glossary.md) | Terms shared by the design records and checked examples |
| [Behavior baselines](generalized-musical-behavior-baselines.md) | Executable fixtures and measurements for parsing, scheduling, and rendering |
| [Categorical claims audit](categorical-claims-audit.md) | The exact scopes of categorical and algebraic evidence |
| [Browser parity inventory](browser-parity.md) | Capability assignments for the future browser and companion workflows |
| [Strudel capability baseline](strudel-parity.md) | Reviewed public behavior and the Neume evidence required for browser parity |
| [Browser render batches](browser-render-abi.md) | Scheduled event layout and render fixtures shared by native Rust and WebAssembly |
| [Browser project storage](browser-storage.md) | Atomic revision publication and browser storage adapter evidence |

## Application boundaries

Extending an application feature starts with its existing owner. The
application port owns revisioned commands, queries, and subscriptions.
The live runtime owns the endpoint publication, transport, and callback.
An integration uses these owners through the API or protocol its host
supports. [Application control](../../book/src/reference/application-control.md) ·
[OSC control input](../../book/src/reference/osc-control-input.md)

Browser workbench development uses the portable runtime and the browser
fixtures linked above. The native prerelease ships the CLI and TUI
applications with their documented companion artifacts.
The Ableton Extensions SDK audit and actual Live Set acceptance have
their own evidence requirements. [Feature availability](../../book/src/reference/roadmap-boundaries.md)
