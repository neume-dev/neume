# Browser repository smoke test

Run this check with Node 22 or later and a Chromium executable.
The runner starts a loopback server and opens Chromium with a disposable
profile.

```sh
node examples/browser-storage/run.mjs /path/to/chromium
```

The same fixtures exercise automatically selected OPFS and the forced
chunked IndexedDB adapter. Each adapter saves a 147,577-byte asset, rejects
a stale writer, and reuses identical SHA-256 content across projects. The
fixtures inject failures at four storage boundaries and terminate a
worker after it closes a private blob. They verify that the previous
manifest stays readable after the interruption.

They also simulate loss and same-length corruption of a current asset,
load the previous valid revision, delete a disposable Cache Storage
entry, and reload the page. The fixture runs entirely inside its local
browser origin. [Repository design and scope](../../docs/architecture/browser-storage.md)
