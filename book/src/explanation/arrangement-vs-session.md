# Arrangement vs session

The DSL distinguishes two ways of organising voices in time. The
distinction maps directly onto Ableton's two views:

| Statement | View | Looping | Time-bound |
|---|---|---|---|
| `section 'name' bars N..M voices [..]` | Arrangement | No (clips play once) | Yes (fire at `N * BAR`, end after the section's range) |
| `loop 'name' voices [..]` | Session | Yes (clips self-requeue every `loop_ticks`) | No (launched manually; no inherent end) |

Both can appear in the same file. The runtime treats them as
sibling concepts, not alternates.

## Sections (arrangement)

A `section` declaration ties a set of voices to a bar range. The
runtime fires every voice with a clip in that section at
`start_bar * BAR` ticks. Clips placed by sections have
`loop_ticks = None`: the launcher fires them once and never
requeues.

```text
@bpm 92
@bars 4

voice subj on organ = "..."

section 'intro' bars 0..4  voices [subj]
section 'A'     bars 4..20 voices all
section 'coda'  bars 20..24 voices all
```

`neume play` detects the arrangement (`session.arrangement` is
non-empty), pre-queues every section at its `start_bar`, and the
piece plays through. After the last section's events finish, the
transport keeps ticking silently. Use `--loop` to schedule a
second pass.

## Loops (session)

A `loop` declaration names a launchable cell. Each `loop` in the
source becomes one entry in `Session::scenes`. Clips placed by
loops have `loop_ticks = Some(pattern.duration_ticks())`: when
the launcher fires the scene, every clip self-requeues at
`fire_at + loop_ticks` indefinitely.

```text
@bpm 124

voice kick  on drums = "bd ~ bd ~"
voice snare on drums = "~ sd ~ sd"
voice hat   on drums = "hh*8"

loop 'A' voices [kick, snare, hat]
loop 'B' voices all
```

`neume play` launches the first scene by default. Use
`--scene NAME` to pick a different one. Use `--no-loop` to play
the launched scene exactly once.

## Audition mode

A file that declares neither sections nor loops, only voices, is
audition mode:

```text
voice kick on drums = "bd ~ bd ~"
voice hat  on drums = "hh*8"
```

`from_program` synthesises a single scene named `'default'`
containing every voice with `loop_ticks = Some(...)`. `neume play`
launches it. This is the zero-setup audition path.

## Mixing both

A file can declare both:

```text
voice melody on piano = "..."
voice drone  on pad   = "..."

section 'intro' bars 0..8 voices [melody]
section 'A'     bars 8..24 voices all
section 'coda'  bars 24..28 voices [drone]

loop 'jam' voices [melody, drone]
```

`neume play` schedules the arrangement (the runtime pre-queues
the intro, A, and coda at bars 0, 8, and 24). The `'jam'` loop
remains in `Session::scenes` and can be launched separately from
the TUI or via `neume play --scene jam` (which overrides the
arrangement detection).

## How the modes are detected

`from_program` walks the source statements:

1. Every `SectionDecl` becomes a scene + an `ArrangementSection`
   entry. The clip's `loop_ticks` is `None`.
2. Every `LoopDecl` becomes a scene with looping clips.
3. If the source had neither sections nor loops, a synthetic
   scene named `'default'` is added with every voice's clip set
   to looping.

`LiveRuntime::start` consults `options.auto_start_arrangement`
(default `true`). When the session has an arrangement and the flag
is set, the runtime pre-queues every section's clips at their
`start_bar * BAR` into the `Launcher` before handing it to the
audio thread.

## CLI flag matrix

| File shape | Default | `--loop` | `--no-loop` | `--scene NAME` |
|---|---|---|---|---|
| `section` only | arrangement plays once | arrangement wraps once | (no effect; sections are always one-shot) | launches the named scene; arrangement is skipped |
| `loop` only | first loop launched and loops | (no effect) | first loop launched once | launches the named loop |
| `voice` only (audition) | synthetic `'default'` loops | (no effect) | `'default'` plays once | (use `default` to be explicit) |
| `section` + `loop` mixed | arrangement plays once; loops idle | arrangement wraps once | (no effect on arrangement) | launches the named scene instead of the arrangement |

`--loop` and `--no-loop` are mutually exclusive; the CLI rejects
both at once.

## Why this split

Looping by default would make `bars N..M` cosmetic: a composer who
writes `section 'coda' bars 28..32` expects the piece to end at
bar 32, not restart there. Conversely, requiring an explicit
`loop` declaration in every file would break the simplest audition
case (`voice kick = "bd ~"`).

The DSL keeps both modes available; `from_program` picks the
right default per source statement; `--loop` / `--no-loop` give
the user the override.
