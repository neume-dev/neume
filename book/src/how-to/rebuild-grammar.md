# Rebuild the tree-sitter grammar

The neume grammar at [`crates/neume-grammar/grammar.js`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/grammar.js) is hand-written JavaScript. The compiled C parser (`parser.c`) is checked into the repository so the crate builds without the tree-sitter CLI; if you edit the grammar, you regenerate the C.

## Install the tree-sitter CLI

```text
cargo install tree-sitter-cli
```

Or follow the [tree-sitter installation guide](https://tree-sitter.github.io/tree-sitter/creating-parsers).

## Edit `grammar.js`

The grammar's top-level structure: `_statement` is the closed choice over fifteen-plus statement forms; each form has its own rule. Operator precedence is in the `PREC` const at the top of the file.

When adding a new statement form:

1. Add a rule (e.g. `my_new_decl: $ => seq(...)`).
2. Add the rule to `_statement`'s choice.
3. Update `node-types.json` (regenerated below).
4. Add a corresponding `Stmt::MyNew { ... }` variant in [`crates/neume-dsl/src/ast.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/ast.rs).
5. Update the walker at [`crates/neume-dsl/src/walk.rs`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-dsl/src/walk.rs) to handle the new node kind.

## Regenerate

From the workspace root:

```text
cd crates/neume-grammar
tree-sitter generate
```

This regenerates `src/grammar.json`, `src/node-types.json`, `src/parser.c`, and `src/tree_sitter/parser.h`. Commit all four files; the next `cargo build` consumes the regenerated C.

## Update the syntax-highlights query

If your new form needs editor highlighting, update [`crates/neume-grammar/queries/highlights.scm`](https://github.com/aaronstevenwhite/neume/blob/main/crates/neume-grammar/queries/highlights.scm). The query language is documented in the tree-sitter manual; in short, an entry like

```scheme
(my_new_decl
  name: (identifier) @function)
```

binds the `name` field of a `my_new_decl` node to the `function` highlight role.

## Verify

```text
cargo test -p neume-grammar
cargo test -p neume-dsl
```

The grammar's tests check the canonical examples parse; the DSL tests verify the walker handles every node kind the grammar can emit.

## See also

- [Reference: grammar](../reference/grammar.md)
- [Reference: declarations](../reference/declarations.md)
- Implementation: [`crates/neume-grammar/`](https://github.com/aaronstevenwhite/neume/tree/main/crates/neume-grammar).
