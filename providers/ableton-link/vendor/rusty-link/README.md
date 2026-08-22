# Neume rusty_link fork

This directory is a minimal source fork of `rusty_link` 0.4.9 and its pinned
Ableton Link source. It remains inside Neume's separate GPL-2.0-or-later
provider workspace and never enters the default MIT workspace graph.

The fork makes two narrow changes:

- it exposes the Link Audio functions already present in Ableton's official
  `abl_link` wrapper through safe Rust ownership and lifetime types;
- it adds a C and C++ accessor for `LinkAudioSink`'s existing persistent
  channel ID so callers never recover identity from a mutable display name.

The included Link and ASIO files are limited to the headers and build inputs
required by the static `abl_link` library. Their upstream license notices are
retained in `LICENSE`, `link/LICENSE.md`, and `link/GNU-GPL-v2.0.md`.

Neume may delete this fork after an upstream `rusty_link` release provides an
equivalent safe surface. Until then, provider tests and the license-boundary
script verify that this package remains local to the GPL provider.
