# CPAL WASAPI enumerator

## Upstream source

This copy uses CPAL 0.17.3 from commit
`fd3b945bffcaa493fa7cb5ceddf9db1f9330fd30`. The crates.io archive
SHA-256 is `d8942da362c0f0d895d7cac616263f2f9424edc5687364dfd1d25ef7eba506d7`.
[CPAL v0.17.3](https://github.com/RustAudio/cpal/releases/tag/v0.17.3)

## Why Neume uses this copy

A WASAPI enumerator belongs to the COM apartment of the thread
that created it. If an application enumerates its devices on one
thread and later does so on a second thread, caching that enumerator
can leave the second call with a handle whose apartment has closed.

In this copy, `src/host/wasapi/device.rs` creates a fresh enumerator
for each enumeration or default device lookup. The Windows test
repeats the enumeration from two successive threads in one process.
[Upstream report](https://github.com/RustAudio/cpal/issues/1302)
