# neume-jsonrpc

`neume-jsonrpc` provides shared bounded JSON message framing.

> **Status:** Neume is prerelease. Public APIs may change without compatibility
> layers.

## Purpose

Use this crate at protocol edges that exchange JSON values through canonical
`Content-Length` framing.

## Highlights

- One framing implementation shared by the language server and live control.
- Body length rejection before body allocation.
- Finite aggregate header bytes and header row count.
- Duplicate and malformed length rejection.
- Canonical writes followed by an explicit flush.

## Use

Call `read_message` with a buffered input and a caller-selected body limit.
Call `write_message` to emit one complete framed `serde_json::Value`.

## Boundaries

This crate owns framing only. It contains no JSON-RPC methods,
authentication, application commands, language-server state, or musical
values.

## Documentation

See the [crate map](../../book/src/reference/crate-map.md) and the
[framing source](src/lib.rs).
