# Rebuild the tree-sitter grammar

A normal build uses a checked-in C parser. When you edit a rule,
regenerate that parser from `grammar.js` and check that the DSL can
read the resulting nodes. For instance, adding a statement means
giving Tree-sitter a form to recognize and giving the walker a case
that turns it into a statement.

## Install the tree-sitter CLI

```console
cargo install tree-sitter-cli --locked
```

[Tree-sitter parser creation guide](https://tree-sitter.github.io/tree-sitter/creating-parsers/1-getting-started.html)

## Edit `grammar.js`

Add a named rule to `grammar.js` and include it in the choice in
`_statement`. If your form adds a new AST node, give it a `Stmt`
variant in `neume-dsl/src/ast.rs` and handle it in `walk.rs`. If you
changed operator precedence, check the `PREC` table at the top of the
file. [Grammar source](https://github.com/neume-lang/neume/blob/main/crates/neume-grammar/grammar.js)

## Regenerate

From the workspace root, run the generator in the grammar crate.

```console
(cd crates/neume-grammar && tree-sitter generate)
git diff -- crates/neume-grammar/src
```

Read the changed node shapes in `node-types.json` before changing the
walker. Include the generated files with the change to `grammar.js`
so Cargo builds the parser for the rules you edited.

## Update the syntax-highlights query

If a new field carries a name you want to highlight, match the field
in `queries/highlights.scm`. This example captures the declaration's
identifier as a function name.

```scheme
(my_new_decl
  name: (identifier) @function)
```

## Verify

```console
cargo test --locked -p neume-grammar
cargo test --locked -p neume-dsl
```

Add a small example of the new form and check the resulting AST.
The first test suite can pass even if the walker drops a field
from the new node. The DSL assertion should name the fields you need
to preserve. [Grammar reference](../reference/grammar.md)
