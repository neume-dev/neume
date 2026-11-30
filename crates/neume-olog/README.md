# neume-olog

An *ontology log*, or olog, names concepts and the relations among them.
`Olog` stores such a presentation as a labelled directed multigraph over
a Panproto schema. Use it to ask which concepts participate in a relation,
which paths connect two concepts, or what remains after slicing and
renaming the presentation. You can also reverse, intersect, or compose
presentations and render one as Graphviz DOT with `to_dot`.

To list the concepts in the workspace architecture presentation, run the
following from a checkout.

```sh
cargo run --locked -p neume-cli -- olog concepts --architecture
```

You can inspect the presentations derived from a theory, registry, or
revision in the same way. The graph describes a finite presentation.
Its nodes and edges leave identities, composites, and equations implicit,
so use a checked category when you need to reason over those laws. The
CLI includes this library; the Rust API is in the workspace.
[Generate an olog](../../book/src/how-to/generate-olog.md) ·
[Olog projection](../../book/src/explanation/olog-projection.md) ·
[Architecture query examples](tests/architecture_instances.rs)

[MIT license](../../LICENSE)
