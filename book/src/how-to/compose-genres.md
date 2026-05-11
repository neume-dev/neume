# Compose two named genres

A genre pins (or leaves unconstrained) a Features bundle on each of nine axes (pitch, rhythm, form, motif, interaction, timbre, space, control, groove), plus parameter bindings and idiom preferences. `neume_genres` ships 20 named genres and a colimit-pushout operator.

## 1. List

```bash
neume genres list
neume genres show ambient
neume genres show techno
```

`ambient` pins `form`, `interaction`, `groove`. `techno` pins `rhythm`, `interaction`, `groove`. They share `interaction` and `groove`.

## 2. Compose

```bash
neume genres compose ambient techno
```

The CLI walks the transitive `refines` closure (here both leaves: `[ambient, techno]`), then folds left-to-right under right-takes-precedence. Result: `ambient`'s `form`, `techno`'s `rhythm`, and on the shared axes the right-hand value.

Default result name is `"ambient + techno"`. Override:

```bash
neume genres compose ambient techno --name ambient_techno_studio
```

## 3. Conflict policy

Default is `take_right`. Others: `take_left`, `mean_numeric`, `min_numeric`, `max_numeric`, `error`.

```bash
neume genres compose carnatic hindustani --policy take_left
```

`error` exits non-zero with a typed message on disagreeing scalars; the others are total.

## 4. More than two

```bash
neume genres compose carnatic ambient_techno voice_leading_focus
```

Chain is flattened depth-first through every `refines` parent and deduplicated in encounter order. Diamonds compose; cycles error at the offending node.

## 5. From Rust

```rust
use neume_genres::{compose_genres, list_genres};

for name in list_genres() {
    println!("{name}");
}

let composed = compose_genres(
    &["ambient", "techno"],
    Some("ambient_techno_studio"),
    None,
)?;
println!("{}", composed.name);
```

The result is fully flattened: `refines` is empty, axis-Features fields hold the merged values.

## See also

- [Module system](../explanation/module-system.md)
- [Modules chapter](../explanation/semantics/05-modules.md)
