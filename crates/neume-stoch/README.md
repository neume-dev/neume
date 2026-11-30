# neume-stoch

If two voices draw from a single random stream, adding a draw
to one voice can shift the results in the other. Use `SeedPath`
to give each part a derived stream. Start with a root seed and
derive a `child` using a `SeedLabel` for the part or operation
you want to repeat. Draw from that path or pass its RNG to a
stochastic operation.

`Mass` checks exact probability mass. The crate also contains
weighted transitions, stochastic kernels, walks, and modular
sieves. An application supplies the musical interpretation of
their states and transitions. The workspace uses these
primitives to make a variation reproducible from its seed.
[Seed derivation code and examples](src/seed.rs) ·
[Generative surfaces](../../book/src/reference/generative-surfaces.md)

[MIT license](../../LICENSE)
