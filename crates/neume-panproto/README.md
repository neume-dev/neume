# neume-panproto

If you store a musical diagram and read it back, you need its context
and entity identities as well as the data on each node. `neume-panproto`
defines the Panproto schemas and codecs for those identities, contexts,
diagrams, regions, analyses, transform terms, realization evidence,
and package contracts. For instance, `encode_analysis` and
`decode_analysis` keep the overlay and its provenance together.
Missing, extra, and ill-typed fields are decoding errors.

The round-trip tests are a good starting point for seeing the native
values next to their wire representations.

```sh
cargo test --locked -p neume-panproto --test structural_roundtrip
```

This crate is a workspace dependency. Its codecs use the same Panproto
revision as the rest of Neume. Inspect the current manifests when
linking another schema consumer into that build. Schema encoding and
verification happen off the audio callback.
[Why Panproto?](../../book/src/explanation/why-panproto.md) ·
[Structural value families](../../book/src/reference/structural-system.md)

[MIT license](../../LICENSE)
