# neume Python bindings

`neume-py` is the thin PyO3 surface over neume's existing Rust APIs. It
marshals Python values at the boundary; pattern transformations, parsing,
scheduling, transform dispatch, and file writing remain in their owning Rust
crates.

## Build and test

From the repository root:

```sh
python -m venv .venv
. .venv/bin/activate
python -m pip install maturin pytest numpy
maturin develop -m crates/neume-py/Cargo.toml
python -m pytest crates/neume-py/tests
```

Build the stable-ABI wheel with:

```sh
maturin build --release -m crates/neume-py/Cargo.toml
```

The wheel uses PyO3's `abi3-py310` ABI and therefore targets CPython 3.10 and
newer. Maturin enables the crate's `extension-module` feature; ordinary Rust
tests leave that feature off so they link to the active Python interpreter.

## Example

```python
from pathlib import Path
import neume

program = neume.parse(Path("song.neu").read_text())
scheduled = neume.schedule(program)
lead = scheduled.voices["lead"]

octave_up = lead.transpose(12)
twice = octave_up * (2, octave_up.duration_ticks)
neume.export(twice, "lead.mid", "midi")
neume.render(scheduled, "arrangement.mid")
```

`Pattern` is immutable. `|`, `>>`, and `* (times, period_ticks)` forward to
Rust's `Pattern::merge`, `Pattern::shift`, and `Pattern::repeat`. Iteration
yields immutable `Event` namedtuples. `Pattern.events()` returns a NumPy
structured array with fields `start_tick`, `duration_ticks`, `pitch`,
`velocity`, and `channel`.

`Schedule.automations` reflects the shipping Rust API: its values are
read-only `AutomationPlan` records, not note patterns. `apply_transform` accepts
ordinary Python scalars, lists, and tuples and dispatches through
`neume_pattern_transform::default_registry`; its optional context keywords only select the
existing Rust transform context.

For a CLI byte-for-byte golden cross-check, set `NEUME_CLI` to the built
`neume` executable before running pytest. The test suite skips only that
cross-process comparison when the executable is unavailable.
