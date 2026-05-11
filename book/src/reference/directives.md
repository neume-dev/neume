# Directives

Top-of-file directives that set parser-wide or schedule-wide
context. Grammar production: `directive: '@' name expr`.

`crates/neume-grammar/grammar.js`:

```text
directive_name: choice(
    '@bpm', '@key', '@scale', '@meter', '@swing', '@root',
    '@title', '@composer', '@album', '@ppq', '@bars',
)
```

## Recognised by the schedule

| Directive | Argument | Effect |
|---|---|---|
| `@bpm N` | positive number | Sets `Schedule.bpm`, read by `LiveRuntime` via `RuntimeOptions::initial_bpm` and by file-format exporters. Default `120.0`. |
| `@ppq N` | positive integer | Sets pulses-per-quarter for tick math. Default `480`. |
| `@bars N` | positive integer | Default span for every mini-string and `let`-binding's evaluation. Default `1`. Controls how many bars one mini-string occupies, which in turn controls per-token grid resolution. |

`@bpm` and `@ppq` failures surface as `ScheduleError::BadBpm` and
`ScheduleError::BadPpq` (the latter also covers `@bars`).

## Parsed and walked but currently ignored

The following are accepted by the parser and stored on
`Stmt::Directive`, but the schedule and runtime ignore them today:

| Directive | Intended effect (spec) | Status |
|---|---|---|
| `@key C` | Bind the active key theory (interpretation of pitch atoms). | [Spec](../explanation/implementation-status.md#dsl-surface) |
| `@scale name` | Override the active scale recipe. | Spec |
| `@meter 4/4` | Update the active meter. The transport meter is set imperatively via `Transport::set_meter`; nothing reads the directive. | Spec |
| `@swing amount` | Bind a swing recipe. | Spec |
| `@root name` | Bind the root pitch / key center. | Spec |
| `@title 'str'` | File metadata. | Spec |
| `@composer 'str'` | File metadata. | Spec |
| `@album 'str'` | File metadata. | Spec |

Callers that need this metadata can walk the AST directly and read
`Stmt::Directive { name, value }`.

## Examples

```text
@bpm 92
@ppq 960
@bars 4
@meter 4/4
@title 'Fugue in A minor'
```

`@bars 4` is what enables multi-bar subjects in a fugue: the
mini-string `"a4 c5 e5 a5 g5 f5 e5 d5 c5 d5 e5 f5 g5 a5 g5 f5"`
becomes 16 quarter notes spanning 4 bars (rather than 16
sixteenth-notes squeezed into a single bar).

## Ordering

Directives can appear anywhere in the source, but only the values
in effect when each `Stmt::VoiceDecl` / `Stmt::LetDecl` is
processed are consulted. The schedule walks statements in source
order; a `@bars 8` later in the file does not retroactively
re-evaluate earlier voices.

## Comments

Line comments (`# ...`) are tree-sitter `extras`, which means they
are stripped silently between tokens. However, the layout system
does not insert a newline indicator after a leading-of-file
comment block, so a file that begins with comments before its
first directive will fail to parse. Either lead with at least one
directive (e.g. `@bpm 120`) or move the comments below it.
