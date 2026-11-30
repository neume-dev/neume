# neume-modal

If we write down where a phrase rests, we've fixed a destination.
We still have a choice about how to get there. A `DirectionalFramework`
gives us places to emphasize and characteristic gestures, and a
`MelodicRoute` supplies the order and direction of the moves. Use
`analyze_route` to ask whether those moves follow the framework and
`project_route` to carry them into Neume's structural model.

Try the short Yaman opening from the repository root. The example keeps
the route and realization policy in the score, so you can compare the
notes played with how the phrase is described.

```sh
cargo run --locked -p neume-cli -- play \
  examples/book/directional-yaman/pedagogical-opening.neu \
  --output /tmp/directional-yaman.wav --seconds 8
```

The Rust models and package registrations live in this workspace. The
Yaman tutorial explains which register bands, poles, and cadences the
teaching model chooses and where you can listen to the tradition itself.
[Directional Yaman](../../book/src/tutorials/15-directional-yaman/index.md) ·
[Representing traditions](../../book/src/explanation/representing-traditions.md) ·
[Framework and route API](src/lib.rs)

[MIT license](../../LICENSE)
