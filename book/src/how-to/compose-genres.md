## Compose two named genres

A *genre* is a point in joint axis-feature-space: a typed record that pins (or leaves unconstrained) a Features bundle on each of the nine orthogonal axes (pitch, rhythm, form, motif, interaction, timbre, space, control, groove), plus parameter bindings and idiom preferences. `neume_genres` ships 20 named genres and a colimit-pushout operator that composes them into derived genres without you writing any new Features by hand.

### 1. List what's registered

```bash
neume genres list
```

You'll see all 20 names (`western_12tet`, `carnatic`, `hindustani`, `balinese_kebyar`, `ambient`, `techno`, `drone`, `spectral`, `voice_leading_focus`, ...). Each carries its own description; print one with `neume genres show <name>`:

```bash
neume genres show ambient
neume genres show techno
```

Notice that `ambient` pins three axes (`form`, `interaction`, `groove`) and `techno` pins different three (`rhythm`, `interaction`, `groove`). The two share the `interaction` and `groove` axes and disagree on those.

### 2. Compose them

```bash
neume genres compose ambient techno
```

The CLI walks the transitive `refines` closure of every input (here both `ambient` and `techno` are leaves, so the closure is `[ambient, techno]`), then pushes the chain out left-to-right under the right-takes-precedence rule. The resulting genre inherits `ambient`'s `form` (`sectional_ambient`), `techno`'s `rhythm` (`western_44`), and on the two shared axes (`interaction`, `groove`) takes the right-hand side's value (the genre that came later on the command line).

The output JSON sets `"name": "ambient + techno"` by default. Override that with `--name`:

```bash
neume genres compose ambient techno --name ambient_techno_studio
```

### 3. Use a different conflict policy

When two genres disagree on a scalar value (a parameter binding, a numeric field inside an axis-Features struct), the default policy is `take_right`. The other built-ins are:

- `take_left` — keep the leftmost side
- `mean_numeric` — arithmetic mean of two numbers
- `min_numeric` / `max_numeric` — narrower / wider of two numbers
- `error` — refuse to auto-resolve

```bash
neume genres compose carnatic hindustani --policy take_left
```

When the policy refuses (the `error` case on disagreeing scalars), the CLI exits with a non-zero status and a typed error message; otherwise composition is total.

### 4. Compose more than two

`compose` accepts any number of names. The chain is flattened depth-first through every `refines` parent and deduplicated in encounter order, so diamond-shaped inheritance composes correctly while a true cycle errors at the offending node.

```bash
neume genres compose carnatic ambient_techno voice_leading_focus
```

### 5. Drive composition from Rust

```rust
use neume_genres::{compose_genres, list_genres};

for name in list_genres() {
    println!("{name}");
}

let composed = compose_genres(
    &["ambient", "techno"],
    Some("ambient_techno_studio"),
    None,           // default conflict policy
)?;
println!("composed: {}", composed.name);
```

The result is a fully-flattened `Genre` whose `refines` field is empty (composition consumes the chain) and whose axis-Features fields hold the merged values directly.

### Where to next

- The [module system explanation](../explanation/module-system.md) page covers why tradition vocabulary is brought in via `import` rather than via the core grammar.
- The denotational [modules chapter](../explanation/semantics/05-modules.md) describes the pushout-as-import semantics formally.
