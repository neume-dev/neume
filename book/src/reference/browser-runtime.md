# Browser runtime

Suppose you want a browser to render a Neume score and keep it editable
when you reload the page. The portable compiler can parse and schedule
the score in WebAssembly. The renderer consumes batches of scheduled
events, and the storage example shows how to retain the project revision
that produced them.

## Render a schedule

The Chromium fixture validates *prepared render batches* before passing
events to the audio callback. It compares the stereo output from the
AudioWorklet with a second instance of the same WebAssembly renderer,
including silence up to the first scheduled note. The fixture exercises
subtractive, FM, wavetable, sample, tonal drum, and General MIDI drum
paths. It uses an offline audio context. Measure live callback deadlines
on the browser and device you intend to use.
[AudioWorklet example](https://github.com/neume-lang/neume/tree/main/examples/audio-worklet) ·
[Render batch contract](../explanation/scheduling-and-rt-safety.md#browser-render-batches)

## Store a project revision

The storage fixture records a manifest that names the score and its
assets by digest. Once the data is present, an atomic manifest update
makes the revision visible to the reader. The fixture exercises the
Origin Private File System (OPFS) and a chunked IndexedDB fallback. In
Chromium it checks stale writers, interrupted writes, corrupted assets,
and reload from a previous valid revision.
[Storage example](https://github.com/neume-lang/neume/tree/main/examples/browser-storage) ·
[Repository format](https://github.com/neume-lang/neume/blob/main/docs/architecture/browser-storage.md)

## Applications

Author and perform scores with the native CLI or TUI. The browser runtime
and its fixtures are interfaces for developers building a browser host.
[Feature availability](roadmap-boundaries.md) ·
[Portable semantic boundary](../explanation/architecture.md#portable-semantic-boundary)
