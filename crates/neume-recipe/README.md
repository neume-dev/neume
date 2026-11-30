# neume-recipe

A *recipe* selects an implementation for one part of a musical theory,
such as a pitch space, stroke cycle, or groove. A set of recipe names
can therefore describe a theory before its parts are resolved. Use
`resolve_pitch_gis` if you need the pitch instance selected by the
metadata or `resolve_space_group` for the genre instance.

To see the names you can use for pitch, run the following from a
checkout.

```sh
cargo run --locked -p neume-cli -- recipes --axis pitch list
```

A recipe lens checks that you can read and update a metadata view
while retaining the part you weren't editing. The evidence is for a
declared finite carrier. An update can be undefined, for instance
when the inverse fibers needed for that update have unequal sizes.
The tests give concrete `get` and `put` examples and check their laws.
Other tests show bridge identity, bridge composition, and where a
bridge only has a partial domain.
[Finite lens examples](tests/state_lens.rs) ·
[Recipe registries](../../book/src/reference/recipes.md) ·
[Recipe sections and realization lifts](../../book/src/explanation/recipe-section-merge.md)

The CLI and theory declarations use this workspace crate to connect
named metadata to a concrete instance.

[MIT license](../../LICENSE)
