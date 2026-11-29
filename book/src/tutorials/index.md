# Tutorials

We'll start with a kick drum and a loop. Once you have both working,
choose a piece to build. You can render the first two lessons to WAV
without configuring an audio device. The TUI performance lessons use a
persistent audio profile.

## Path

| Time | Tutorial | What you build |
| --- | --- | --- |
| 5 min | [Your first sound](./01-first-sound.md) | A single kick drum playing through the built-in synth |
| 20 min | [Your first track](./02-first-track.md) | A four-voice loop with drum kit and a one-bar bass line |
| 3 hr | [Building Microhouse in D Dorian](./03-microhouse/index.md) | A 128-bar rominimal piece, with full mix, in seven chapters |
| 30 min | [Translate by semantic capability](./04-language-views.md) | Select score, pattern, transform, tuning, and harmony routes; handle ambiguity and binary SMF |
| 20 min | [A live-coding tour of the TUI](./05-tui-tour.md) | The composition / improv modes, the inspectors, scene launching |
| 90 min | [Compose a Yaman sketch in teental](./06-hindustani/index.md) | A recurring Yaman motif developed from an alap-like opening into a measured gat sketch |
| 2 hr | [Javanese gamelan: compose toward the gong](./07-javanese-gamelan/index.md) | A layered electronic gongan with colotomic punctuation, elaboration, and bounded irama |
| 2 hr | [Balinese kotekan: compose complementary motion](./08-balinese-kotekan/index.md) | Two- and four-role interlocks developed around a slower core and cadential boundaries |
| 90 min | [Compose around son clave](./09-son-clave/index.md) | An eight-cycle canto-to-montuno miniature with bass, guajeo, percussion, and call-response |
| 90 min | [Compose with Aksak usul as a hierarchy](./10-ottoman-aksak/index.md) | An eight-cycle Rast/Aksak miniature with named usul, darb detail, and melodic dialogue |
| 90 min | [Compose a melodic study in Maqam Rast](./11-maqam-rast/index.md) | A lower-jins theme, ghammaz-directed question and answer, and composed qafla |
| 60 min | [Compose a fugue and shape its MIDI events](./12-fugue-midi-effects/index.md) | A three-voice A-minor fugue and an audible comparison of pitch, velocity, timing, and note-insertion transforms |
| 75 min | [Compose with ordered series and pitch-class sets](./13-serial/index.md) | A post-tonal row workshop, relational analysis, and contrapuntal MIDI listening study |
| 75 min | [Compose a spectral process with exact ratios](./14-spectral/index.md) | A continuously morphing harmonic-to-inharmonic sound object, exact WAV render, and documented 12-EDO approximation |
| 85 min | [Compose a directional Yaman listening study](./15-directional-yaman/index.md) | Pole-led phrase movements, register-aware direction, structural diagnostics, and an exact 22-EDO audio target |
| 95 min | [Compose *Bronze Flower*, a cyclic interlocking ensemble](./16-cyclic-interlocking/index.md) | Pointed cycle hierarchy, a density arc, complementary roles, global realization, and metallic paired synthesis |
| 95 min | [Compose *Afterglow*, a globally voiced jazz-keyboard study](./17-tonal-jazz-keyboard/index.md) | A typed harmonic form, global drop-2 keyboard search, chord-relative walking bass, swung ensemble target, and critical listening |
| 95 min | [Compose *Evening Canticle* with checked SATB voice leading](./18-satb-counterpoint/index.md) | An original four-part study with authored lines, open alto decisions, named hard rules, global realization, provenance, and a synthetic-choir target |
| 45 min | [Build one continuous glide and realize it three ways](./19-continuous-pitch/index.md) | One target-independent gesture realized through the built-in synth, ordinary MIDI, and MPE |

After your first track, try microhouse if you want to take one piece
through arrangement, a mix, and performance. If you want to explore a
musical model, pick a focused study. Each tradition chapter links to
listening and reading beyond the electronic example.

I would pair a study with a second one when you want to compare how
Neume represents two related ideas. The fugue changes already scheduled
MIDI events. The serial study transforms a row before scheduling
assigns pitches to MIDI events. *Afterglow* asks one global search to
voice a keyboard part over a whole form. In *Evening Canticle*, you put
the soprano and bass in place and ask a search to complete the missing
alto notes under four-part rules.

## Executable activation paths

We run the long structural examples through the same application
interfaces you'll use in the tutorial.

| Tutorial | Public path | Focused executable contract |
| --- | --- | --- |
| Maqam Rast | registered modal frame, tuning, ornament, parse, schedule | `neume-dsl` activation examples |
| Javanese gongan | scoped modal evidence, cyclic structure, coordinated transition, schedule | `javanese_pathet_tutorial`, `javanese_transition_tutorial` |
| ordered serial | package import, typed transform, realization, schedule, inspection | `serial_dsl_tutorial` |
| ratio spectral | exact carrier, retuning transform, capability target, inspection | `spectral_dsl_tutorial` |
| directional Yaman | framework, route, target transform, realization, inspection | `directional_modal_dsl_tutorial` |
| cyclic interlocking | pointed cycle, hierarchy, roles, global realization, inspection | `cyclic_interlocking_dsl_tutorial` |
| SATB counterpoint | frames, anchors, global search, correspondence, materialization | `satb_counterpoint_tutorial` |
| continuous pitch | target-independent curve, synth, MIDI, MPE | `pitch_gesture_tutorial` |

The six bundled structural package rows also participate in the complete
70-cell application gate. See
[Bundled package activation](../reference/package-activation.md) for the exact
fixture inventory and
[Why activation is a ten-stage claim](../explanation/activation-contract.md)
for the boundary rationale.

## Setup

The examples below assume a source checkout.

```text
git clone https://github.com/neume-dev/neume
cd neume
cargo build --release --locked -p neume-cli -p neume-tui
```

The first build compiles Panproto and the tree-sitter parsers. Once it
finishes, you can run the binaries from `target/release/`.

The CLI lives at `cargo run --release -p neume-cli --` and the TUI at `cargo run --release -p neume-tui --`. Most commands accept `--help`.

Every program in the staged tutorials is included from
`examples/book/` and verified by:

```text
cargo test -p neume-dsl --test book_examples
```

Rust package tutorials include their displayed code from
`crates/neume-book-tests/tests/snippets.rs`. Compile and run those examples
with:

```text
cargo test -p neume-book-tests
```

## See also

- [How-to: install and set up](../how-to/install.md) for installation troubleshooting.
- [Reference: CLI](../reference/cli.md) for the full command surface.
- [Reference: TUI](../reference/tui.md) for the full keybind list.
- [Explanation: representing musical traditions](../explanation/representing-traditions.md)
  for the modeling principles used by the sourced tutorials.
