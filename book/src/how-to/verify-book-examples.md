# Verify the book's executable examples

Use this guide after editing a tutorial or a canonical program under
`examples/book/`.

## Run the executable-documentation contract

From the workspace root:

```text
cargo test -p neume-dsl --test book_examples
cargo test -p neume-book-tests
```

The first test performs four checks for `.neu` programs:

1. every `.neu` file under `examples/book/` is included by at least one new
   tutorial;
2. every `neume` fence in the staged tutorials contains an mdBook
   include of a canonical file;
3. every canonical file parses and schedules;
4. every canonical file survives unparse and parse again.

The dedicated `neume-book-tests` crate compiles and runs Rust API examples
used by how-to and reference chapters. Those pages include named regions from
`crates/neume-book-tests/tests/snippets.rs`; edit the tested source rather
than copying a second version into Markdown.

## Add a canonical example

Place the complete program beneath its tutorial directory:

```text
examples/book/<tutorial>/<stage>.neu
```

Do not duplicate the program inside Markdown. Include it from the tutorial:

````text
```neume
&#123;&#123;#include ../../../../examples/book/&lt;tutorial&gt;/&lt;stage&gt;.neu&#125;&#125;
```
````

Adjust the relative path for the tutorial's directory depth. Run the focused
test immediately. A missing or incorrect include path fails with the
Markdown filename and include specification.

## Check one file through the CLI

For a quick diagnostic:

```text
cargo run -p neume-cli -- parse examples/book/<tutorial>/<stage>.neu
```

The `parse` command also schedules the program. To inspect its walked AST:

```text
cargo run -p neume-cli -- parse --json examples/book/<tutorial>/<stage>.neu
```

To render an audible artifact:

```text
cargo run -p neume-cli -- play \
  examples/book/<tutorial>/<stage>.neu \
  --output /tmp/neume-book-example.wav
```

## Build the mdBook

Install the same tools the release uses to render the book, equations,
and citations.

```text
cargo install --locked --version 0.5.4 mdbook
cargo install --locked --version 0.10.0 mdbook-katex
cargo install --locked --version 0.5.3 mdbook-bib
```

Then build:

```text
mdbook build book
```

The build expands mdBook `#include` directives. Treat an include warning as a
broken example even if the Rust test happens to find the source through
another page.

## Run the full documentation gate

Before committing:

```text
cargo test -p neume-dsl --test book_examples
cargo test -p neume-book-tests
mdbook test book
mdbook build book
cargo fmt --all -- --check
git diff --check
```

If code changed outside documentation, also run:

```text
cargo check --workspace --all-targets --offline
```

## Diagnose common failures

### Canonical example is not included

Add an mdBook include to the corresponding staged tutorial. The test intentionally
rejects orphan programs because readers must have a learning path to every
canonical artifact.

### Neume fence has inline code

Move the complete program into `examples/book/` and include it. This removes
copy drift between prose and executable source.

### Parse succeeds but scheduling fails

Check registry names, tuning names, bus targets, transform arguments, and numeric
ranges. Parsing only proves the syntax; scheduling resolves the musical
objects.

### Round-trip fails

Reduce the program to the smallest failing source and add a focused
round-trip regression in `crates/neume-dsl/tests/round_trip.rs`. Do not weaken
the book contract.
