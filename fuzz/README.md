# Neume fuzzing

This isolated `cargo-fuzz` workspace exercises every untrusted parsing
boundary named by the completion backlog.

Install the runner and list the targets:

```console
cargo install cargo-fuzz
cargo fuzz list
```

Run one target until interrupted:

```console
cargo fuzz run native_and_mini
```

The targets are deliberately narrow:

| Target | Boundary |
| --- | --- |
| `native_and_mini` | Neume source and mini-notation |
| `foreign_text` | Native and foreign grammar-backed source |
| `score_importers` | MusicXML, Standard MIDI File, and Scala tuning |
| `panproto_decoders` | Strict structural Panproto value decoders |
| `project_json` | Strict `.neume-project` JSON |
| `extension_manifest` | Untrusted extension manifest TOML |
| `osc_input` | Bounded OSC message and bundle datagrams |

Crashes and timeouts belong in `fuzz/artifacts/<target>/`. Keep minimized
regressions as ordinary tests in the crate that owns the affected parser.
