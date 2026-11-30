# neume-pattern-transform

Once a pattern contains events with pitches and times, you can use a
`PatternTransform` to change those values. For instance, swing shifts
offbeat events, while accent changes velocity. Some transforms work on
a phrase or increase its density. Each receives typed arguments and a
`PatternTransformContext`, which carries the timing and seed information
it needs for repeatable results.

Use `PatternTransformRegistry::apply` to invoke an installed transform
by name. To see the transforms available in the standard CLI assembly,
run the following from the repository root.

```sh
cargo run --locked -p neume-cli -- transforms list
```

These operations work on `Pattern<MidiEvent>`. See `neume-transform`
for typed terms over structures such as a musical diagram, including
operations that retain a lawful focus and a derivation trace. Both
crates live in the source workspace.
[Apply transforms](../../book/src/how-to/apply-transforms.md) ·
[Transform catalogue](../../book/src/reference/transforms.md) ·
[Chained transform examples](tests/chained.rs)

[MIT license](../../LICENSE)
