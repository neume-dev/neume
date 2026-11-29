# Neume

Neume is a language and a set of tools for composing and performing music.
A `.neu` file can describe a pattern, a piece arranged along a timeline,
or clips that you launch in a performance. The same source can feed MIDI,
notation, an audio render, or a live session.

## Start with a sound

I’ll use the built-in synth for the first step. Render one short pattern
to a WAV so you can hear what your source says before you configure audio
hardware. Then we can add a voice, route it, and choose whether to arrange
it on a timeline or launch it as a clip. [Your first sound](tutorials/01-first-sound.md) · [Your first track](tutorials/02-first-track.md)

## Choose a path

| If you want to… | Read |
| --- | --- |
| Write and hear a piece | [Tutorials](tutorials/index.md) |
| Solve one task, such as routing MIDI or rendering stems | [How-to guides](how-to/index.md) |
| Find a command, syntax form, or wire format | [Reference](reference/index.md) |
| Follow a capability back to the ideas it needs | [Feature map](reference/feature-map.md) |
| Understand how scheduling, realization, or translation works | [Explanation](explanation/index.md) |

A *realization* gives musical structure one concrete form. For example, a
harmonic frame can constrain several possible voicings. A package supplies
the relevant rules, the solver chooses a voicing, and the scheduler puts
its events in time. Once you can tell these operations apart, you can
change a rule while keeping the same authored frame. [The realization boundary](explanation/realization-boundary.md)

## Read the state of a feature

Neume is prerelease software. Its language, APIs, schemas, project formats,
and package boundaries can change between versions. Hardware, plugin,
and external-tool workflows have their own requirements and evidence.
[Feature availability and acceptance](reference/roadmap-boundaries.md)

Mathematical pages use $\Gamma \vdash e : \tau$ for a typing judgment
and $\llbracket e \rrbracket\,\rho$ for an expression’s meaning in an
environment. Rust crate names use hyphens, as in `neume-core`. Module
paths use Rust's `::` notation.

Neume is available under the [MIT License](https://github.com/neume-dev/neume/blob/main/LICENSE).
[Contributing](https://github.com/neume-dev/neume/blob/main/CONTRIBUTING.md)
