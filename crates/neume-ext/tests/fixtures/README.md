# Extension fixtures

`transpose.wat` is a minimal authority-free component implementing the
`neume:ext/transform@1.0` byte ABI. Wasmtime compiles the component text
directly in the test, so no target-specific prebuilt binary or external
component toolchain is required.

Equivalent binary build:

```sh
wasm-tools parse transpose.wat -o transpose.wasm
```

`loop.wat` implements the same `apply` signature with an intentional infinite
loop for fuel-exhaustion coverage.

`generator.wat` implements both exports and advances a one-byte state while
emitting one note at each queried slice.
