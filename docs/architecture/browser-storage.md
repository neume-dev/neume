# Browser project storage

IndexedDB owns the current revision pointer, immutable revision
manifests, and the blob catalog. A project references a blob by the
SHA-256 of its bytes. The catalog resolves that address to a closed
OPFS file or a bounded set of IndexedDB chunks. This gives both adapters
the same manifest format and read contract.

## Commit a revision

1. Snapshot the source and the immutable `Blob` inputs. Hash each
   asset. When the digest already exists, verify its size and bytes.
2. Stage new assets at private random addresses. Close the OPFS writer
   or commit the IndexedDB chunk transaction. Read the result back
   and verify its byte count and SHA-256 before publication.
3. Open one strict-durability IndexedDB write transaction for the head,
   revision, and catalog. Compare the expected revision with the
   current head. Add new digest entries and the immutable revision,
   then advance the head in that same transaction.
4. Report success after IndexedDB's completion event. A conflict
   reports the expected and actual revision. A concurrent writer can
   select an already published digest by reusing its immutable entry.

Private storage addresses let independent writers stage the same
digest without touching one another's files. An interrupted write or
losing comparison can leave private objects eligible for later
reclamation. A reader follows a head snapshot through immutable
revision and catalog records, then verifies every asset. It returns the
verified bytes or identifies the affected project, revision, asset,
digest and expected length. Earlier revisions remain available for
recovery. [IndexedDB transaction lifecycle](https://w3c.github.io/IndexedDB/#transaction-lifetime), [OPFS writable files](https://fs.spec.whatwg.org/#api-filesystemfilehandle), [Web Cryptography digest](https://w3c.github.io/webcrypto/#SubtleCrypto-method-digest)

## Verified scope

The Chromium 158 fixture runs both blob adapters, including a mixed
catalog. It checks competing writers, identical-content reuse,
transaction rollback, worker termination after private close, lost and
corrupt blobs, Cache Storage deletion, and a real page reload. The
prototype caps each asset at 4 MiB, stores fallback data in 64 KiB
chunks, and accepts up to eight assets per revision. [Run the browser fixture](../../examples/browser-storage/README.md)

Production follow-up includes the application repository port,
migration and rollback, orphan reclamation, quota and eviction tests,
persistent-storage UI, and offline application shell and backup
recovery. The fixture exercises browser persistence with a hosted
loopback page. [Browser repository acceptance](https://github.com/neume-dev/neume/issues/16)
