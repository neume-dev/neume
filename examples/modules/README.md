# Neume source module scaffolds

These files are the maintained source-local extension scaffolds. They use the
ordinary `.neu` import resolver, not an editor-only or example-only loader.

The directories demonstrate two ways to organize reusable material:

- `genres/` groups production-oriented vocabulary such as dub and techno.
- `tradition/` groups carefully scoped musical material whose documentation
  should state sources and modeling limits.

Import a module from a source file whose project declares `examples/modules`
as a module root:

```neume
import 'genres/techno'

voice doubled on techno_kit = techno_pulse
```

A project specification can expose this directory without copying module
content:

```toml
schema_version = 2

[[module_roots]]
id = "repository-examples"
path = "examples/modules"
license = "MIT"
permissions = []
```

Use an `export` declaration when a module needs a deliberate public surface.
Without one, every declared binding is visible. Run the repository LSP and
book test suites to verify that these sources parse, resolve, and remain
available to unopened-file indexing.
