// Browser repository feasibility probe. IndexedDB publishes immutable objects.

const CHUNK_BYTES = 64 * 1024;
const MAX_BLOB_BYTES = 4 * 1024 * 1024;
const MAX_ASSETS = 8;
const DIRECTORY = "neume-repository-v1";

export class RepositoryError extends Error {
  constructor(code, facts, cause) {
    super(code, { cause });
    this.name = "RepositoryError";
    this.code = code;
    this.facts = facts;
  }
}

function request(pending) {
  return new Promise((resolve, reject) => {
    pending.onsuccess = () => resolve(pending.result);
    pending.onerror = () => reject(pending.error);
  });
}

function openDatabase(name) {
  const pending = indexedDB.open(name, 1);
  pending.onupgradeneeded = () => {
    const database = pending.result;
    for (const store of ["heads", "revisions", "blobs", "chunks"]) {
      database.createObjectStore(store);
    }
  };
  return request(pending);
}

function lookup(database, store, key) {
  return request(database.transaction(store).objectStore(store).get(key));
}

function writeTransaction(database, stores, enqueue) {
  return new Promise((resolve, reject) => {
    const transaction = database.transaction(stores, "readwrite", { durability: "strict" });
    let failure;
    const abort = error => {
      failure = error;
      transaction.abort();
    };
    transaction.oncomplete = () => resolve();
    transaction.onabort = () => reject(failure ?? transaction.error);
    try {
      enqueue(transaction, abort);
    } catch (error) {
      abort(error);
    }
  });
}

function validId(identifier) {
  return typeof identifier === "string" && /^[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}$/.test(identifier);
}

function snapshot(project, expect, state) {
  if (!validId(project)
      || !(expect === null || Number.isSafeInteger(expect) && expect > 0 && expect < Number.MAX_SAFE_INTEGER)
      || typeof state?.source !== "string" || state.source.length > 1024 * 1024
      || !Array.isArray(state.assets) || state.assets.length > MAX_ASSETS) {
    throw new RepositoryError("invalid-project", { project });
  }
  const names = new Set();
  const assets = state.assets.map(asset => {
    const { name, data } = asset ?? {};
    if (typeof name !== "string" || name.length === 0 || name.length > 160 || names.has(name)
        || !(data instanceof Blob) || data.size > MAX_BLOB_BYTES) {
      throw new RepositoryError("invalid-asset", { project, name, maxAssetBytes: MAX_BLOB_BYTES });
    }
    names.add(name);
    return { name, data };
  });
  return { source: state.source, assets };
}

async function digest(bytes) {
  const result = await crypto.subtle.digest("SHA-256", bytes);
  return Array.from(new Uint8Array(result), byte => byte.toString(16).padStart(2, "0")).join("");
}

async function openDirectory(name) {
  if (typeof navigator.storage?.getDirectory !== "function") {
    throw new DOMException("Origin private file system unavailable", "NotSupportedError");
  }
  const root = await navigator.storage.getDirectory();
  const repositories = await root.getDirectoryHandle(DIRECTORY, { create: true });
  return repositories.getDirectoryHandle(name, { create: true });
}

async function writeFile(directory, object, data, checkpoint) {
  const file = await directory.getFileHandle(object, { create: true });
  const writer = await file.createWritable();
  try {
    await writer.write(data);
    checkpoint("blob-written");
    await writer.close();
  } catch (error) {
    await writer.abort().catch(() => {});
    throw error;
  }
}

function writeChunks(database, object, data, checkpoint) {
  return writeTransaction(database, ["chunks"], transaction => {
    const chunks = transaction.objectStore("chunks");
    for (let offset = 0; offset < data.size; offset += CHUNK_BYTES) {
      chunks.add(data.slice(offset, offset + CHUNK_BYTES), [object, offset / CHUNK_BYTES]);
    }
    checkpoint("blob-written");
  });
}

async function readChunks(database, { object, bytes }, facts) {
  const chunks = database.transaction("chunks").objectStore("chunks");
  const count = Math.ceil(bytes / CHUNK_BYTES);
  const parts = await Promise.all(Array.from({ length: count }, (_, index) =>
    request(chunks.get([object, index]))));
  for (const [index, part] of parts.entries()) {
    const chunkFacts = { ...facts, chunk: index };
    if (part === undefined) throw new RepositoryError("missing-blob", chunkFacts);
    if (!(part instanceof Blob) || part.size !== Math.min(CHUNK_BYTES, bytes - index * CHUNK_BYTES)) {
      throw new RepositoryError("corrupt-blob", chunkFacts);
    }
  }
  return new Blob(parts);
}

// Publication never awaits outside IDB request callbacks while the transaction is active.
function publish(database, project, expected, manifest, candidates, checkpoint) {
  return writeTransaction(database, ["heads", "revisions", "blobs"], (transaction, abort) => {
    const heads = transaction.objectStore("heads");
    const revisions = transaction.objectStore("revisions");
    const blobs = transaction.objectStore("blobs");
    const head = heads.get(project);
    head.onsuccess = () => {
      const actual = head.result ?? null;
      if (actual !== expected) {
        abort(new RepositoryError("conflict", { project, expected, actual }));
        return;
      }
      const finish = () => {
        try {
          revisions.add(manifest, [project, manifest.revision]);
          heads.put(manifest.revision, project);
          checkpoint("manifest-queued");
        } catch (error) {
          abort(error);
        }
      };
      let pending = candidates.size;
      if (pending === 0) finish();
      for (const [hash, candidate] of candidates) {
        const previous = blobs.get(hash);
        previous.onsuccess = () => {
          try {
            if (previous.result === undefined) blobs.add(candidate, hash);
            else if (previous.result?.bytes !== candidate.bytes) {
              throw new RepositoryError("corrupt-blob", { project, digest: hash });
            }
          } catch (error) {
            abort(error);
            return;
          }
          pending -= 1;
          if (pending === 0) finish();
        };
      }
    };
  });
}

export async function openRepository(name, mode = "auto") {
  if (!validId(name) || !["auto", "opfs", "indexeddb"].includes(mode)) {
    throw new RepositoryError("invalid-repository", { name, mode });
  }
  let directory;
  const files = () => directory ??= openDirectory(name);
  let backend = "indexeddb";
  if (mode !== "indexeddb") {
    try {
      await files();
      if (typeof globalThis.FileSystemFileHandle?.prototype.createWritable !== "function") {
        throw new DOMException("Writable streams unavailable", "NotSupportedError");
      }
      backend = "opfs";
    } catch (error) {
      if (mode === "opfs" || !["NotAllowedError", "NotSupportedError", "SecurityError"].includes(error.name)) {
        throw error;
      }
    }
  }
  const database = await openDatabase(name);

  async function verifiedBlob(ref, descriptor, context) {
    const facts = {
      ...context, digest: ref.digest, expectedBytes: ref.bytes, backend: descriptor?.backend,
    };
    if (descriptor === undefined) throw new RepositoryError("missing-blob", facts);
    if (ref.bytes !== descriptor?.bytes || !Number.isSafeInteger(ref.bytes)
        || ref.bytes < 0 || ref.bytes > MAX_BLOB_BYTES
        || !validId(descriptor.object) || !["opfs", "indexeddb"].includes(descriptor.backend)) {
      throw new RepositoryError("corrupt-blob", facts);
    }
    try {
      let data;
      if (descriptor.backend === "opfs") {
        const folder = await files();
        const file = await folder.getFileHandle(descriptor.object);
        data = await file.getFile();
      } else {
        data = await readChunks(database, descriptor, facts);
      }
      if (data.size !== ref.bytes) throw new RepositoryError("corrupt-blob", {
        ...facts, observedBytes: data.size,
      });
      const bytes = await data.arrayBuffer();
      if (bytes.byteLength !== ref.bytes || await digest(bytes) !== ref.digest) {
        throw new RepositoryError("corrupt-blob", { ...facts, observedBytes: bytes.byteLength });
      }
      return new Blob([bytes]);
    } catch (error) {
      if (error instanceof RepositoryError) throw error;
      const code = error.name === "NotFoundError" ? "missing-blob" : "blob-unavailable";
      throw new RepositoryError(code, facts, error);
    }
  }

  async function loadRevision(project, revision) {
    const manifest = await lookup(database, "revisions", [project, revision]);
    if (manifest === undefined) throw new RepositoryError("missing-revision", { project, revision });
    const assets = await Promise.all(manifest.assets.map(async ref => {
      const descriptor = await lookup(database, "blobs", ref.digest);
      const data = await verifiedBlob(ref, descriptor, { project, revision, asset: ref.name });
      return { ...ref, data };
    }));
    return { ...manifest, assets };
  }

  return {
    backend,
    close: () => database.close(),
    async load(project) {
      const revision = await lookup(database, "heads", project);
      return revision === undefined ? null : loadRevision(project, revision);
    },
    loadRevision,
    async commit(project, expected, input, { failAt, afterBlobClosed } = {}) {
      const state = snapshot(project, expected, input);
      const revision = (expected ?? 0) + 1;
      const checkpoint = stage => {
        if (stage === failAt) throw new RepositoryError("injected-failure", { project, stage });
      };
      const candidates = new Map();
      const assets = [];
      for (const { name, data } of state.assets) {
        const ref = { name, digest: await digest(await data.arrayBuffer()), bytes: data.size };
        assets.push(ref);
        if (candidates.has(ref.digest)) continue;
        const context = { project, revision, asset: name };
        let descriptor = await lookup(database, "blobs", ref.digest);
        if (descriptor === undefined) {
          descriptor = { backend, object: crypto.randomUUID(), bytes: data.size };
          try {
            if (backend === "opfs") {
              await writeFile(await files(), descriptor.object, data, checkpoint);
            } else {
              await writeChunks(database, descriptor.object, data, checkpoint);
            }
          } catch (error) {
            if (error instanceof RepositoryError) throw error;
            throw new RepositoryError("blob-write-failed", { ...context, digest: ref.digest, backend }, error);
          }
          checkpoint("blob-closed");
          await afterBlobClosed?.(ref.digest);
        }
        await verifiedBlob(ref, descriptor, context);
        candidates.set(ref.digest, descriptor);
        checkpoint("blob-verified");
      }
      const manifest = { source: state.source, assets, revision };
      try {
        await publish(database, project, expected, manifest, candidates, checkpoint);
      } catch (error) {
        if (error instanceof RepositoryError) throw error;
        throw new RepositoryError("manifest-write-failed", { project, revision }, error);
      }
      return manifest;
    },
  };
}
