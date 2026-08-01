# Reference

This section is the canonical specification of every public surface neume exposes. There is no exposition here. Each page is a tight enumeration of the form, parameters, and observable behaviour of one feature. Cross-references in the body point at:

- [How-to guides](../how-to/index.md) when you want a worked task.
- [Explanation](../explanation/index.md) when you want the model or the theory.
- [Tutorials](../tutorials/index.md) when you want a worked example you can copy.

## Surface index

| Page | Covers |
| --- | --- |
| [CLI](./cli.md) | The `neume` binary's subcommands and flags |
| [TUI](./tui.md) | The `neume-tui` binary's keybinds, modes, and ex-commands |
| [Language server](./language-server.md) | Compiler-backed diagnostics, completion, navigation, formatting, and protocol extensions |
| [Accessibility status](./accessibility.md) | Severity-ranked repository findings, fixed barriers, evidence gaps, and external acceptance |
| [Grammar](./grammar.md) | Top-level grammar rules, the parser's external scanner, and the lexical conventions |
| [Directives](./directives.md) | The `@bpm`, `@meter`, `@key`, etc. composition-level directives |
| [Declarations](./declarations.md) | The fifteen statement forms (`voice`, `bus`, `section`, `transform`, `let`, `theory`, ...) |
| [Expressions](./expressions.md) | The expression grammar, precedence table, and atomic-literal lexicon |
| [Mini-notation](./mini-notation.md) | The string-literal pattern language: tokens, repeats, brackets, rests, drum aliases |
| [Composition operators](./composition-operators.md) | `>>`, `\|\|`, `\|>` semantics and precedence |
| [Bus targets and routing](./bus-targets.md) | `synth`, `vst3`, `clap`, `midi`, `osc`, `cv`, `device`, plus the projection form |
| [Transform catalogue](./transforms.md) | Every built-in transform with signature, behaviour, and source pointer |
| [Effect families](./effect-families.md) | The seven `Effect` families and their handler bindings |
| [Recipe registries](./recipes.md) | Pitch, rhythm, groove, motif, form, control, space, timbre, interaction registries |
| [Genre registry](./genres.md) | The `genre(name)` lookup, conflict policies, and certified merge algebra |
| [Built-in synth presets](./synth-presets.md) | Every preset shipped with the engine |
| [DSP effects](./dsp-effects.md) | Reverb, delay, compressor, EQ, saturator, limiter, bit-crusher, formant, etc. |
| [Foreign-language bridges](./foreign-languages.md) | Lilypond, ABC, SuperCollider, Csound, Tidal, TidalMini view + bridge specs |
| [File formats](./file-formats.md) | MIDI, MusicXML, Lilypond, Reaper RPP, WAV output formats |
| [Offline stem rendering](./offline-stems.md) | Aligned mixer taps, canonical contribution sets, manifests, and nonlinear recombination limits |
| [Project specification and lock](./project-specification.md) | Declarative `.neume-spec.toml` environments, deterministic `.neume-lock.json` resolution, and provenance |
| [Project file (`.neume-project`)](./project-format.md) | The runtime-state serialisation format |
| [Release artifacts](./release-artifacts.md) | Canonical channels, platform matrices, names, checksums, and prerelease status |
| [Device profiles](./device-profiles.md) | TOML profile schema for external MIDI / CV / DSP devices |
| [Audio profiles](./audio-profiles.md) | Persistent physical stream identities, exact configuration, channel maps, and recovery |
| [Crate map](./crate-map.md) | The current 51 workspace crates, target boundaries, and where to find each implementation |
| [Generative music surfaces](./generative-surfaces.md) | Cycle punctuation, onset sets, roles, density, modal frames, ornament, walks, and search |
| [Generalized structural system](./structural-system.md) | Contexts, diagrams, package contracts, typed transforms, realization, materialization, and provenance |
| [Bundled package activation](./package-activation.md) | The seven fixtures, ten required surfaces, application owner, and executable 70-cell gate |

## Conventions

- Inline `code` is monospaced.
- Mathematical notation uses KaTeX with `\mathsf{}` for syntactic categories (`$\mathsf{Pattern}$`) and `\mathbf{}` for categorical objects (`$\mathbf{Sch}$`).
- Crate names are written `neume-<crate>` (hyphenated, matching the workspace member name); module paths use Rust's `::` syntax (`neume_dsl::schedule`).
- File paths into the workspace are written as `crates/<crate>/src/<file>.rs`. Hyperlinks point at the upstream GitHub URL; in a local checkout, the same path is relative to the workspace root.
- The grammar's BNF-style descriptions follow `name: production` with `|` for choice, `*` for zero-or-more, `+` for one-or-more, `?` for optional. The authoritative grammar is the tree-sitter source at [`crates/neume-grammar/grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js); this section paraphrases it for readability.

When the reference and the source diverge, the source is correct and the reference is a bug. File an issue.
