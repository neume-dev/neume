# How the book groups concepts

A feature's *prerequisites* are the concepts you need to understand or
use it. For instance, to read an exported MIDI file's timing, we'll want
the pattern's tick resolution. A dependency points from the export to
tick resolution. That gives us a reading order through the graph.

## From dependencies to pages

A reading order alone would give every concept its own page. A *clique*
lets us group concepts when each pair has a concrete reason to be taught
together. I use two kinds of edges for that check. A direct prerequisite
connects two concepts. A workflow can also connect concepts that share
an interface or a checked example. For instance, a Python notebook can
cover a pattern's iteration, transformation, and export because they
operate on the same scheduled events. That workflow says nothing about
an order between iteration and transformation.

The [feature map](../reference/feature-map.md) is generated from the
directed prerequisite graph. Each node names a source witness, an exact
reference heading, and an availability status. Each context names an
independent reason to teach its members together. A canonical page's
concept set must be a clique in the undirected graph built from those
contexts and direct prerequisite edges. A concept can belong to several
contexts. Longer tutorials revisit ideas from several reference pages
as their running examples grow.

## Maintain the map

Start from the feature's owner in the Rust implementation, CLI grammar,
Python bindings, test fixture, or checked release contract. Add the
concept and its immediate prerequisites in `book/feature-graph.toml`.
Choose the smallest page that gives it a usable explanation, then give
the node the page's actual heading. Add a context with its own source
witness if you need a new co-teaching relation.

```console
python3 scripts/check-doc-coverage.py --write
python3 scripts/check-doc-coverage.py
mdbook build book
```

The check verifies concept membership, acyclic prerequisites, source
paths and optional source phrases, reference headings, and page cliques.
It also reconciles the workspace crate inventory, the CLI command tree,
the TUI command registry, and the Python module functions and classes with
their sources. The Rust book tests cover
executable examples and additional inventories such as the structural
schemas and pattern-transform registry.
