import { openRepository, RepositoryError } from "./repository.js";

const source = "voice example = \"c4 e4 g4\"";
const length = 147_577;
const resumeKey = "neume-repository-smoke";
const stages = ["blob-written", "blob-closed", "blob-verified", "manifest-queued"];

function check(condition, detail) {
  if (!condition) throw new Error(detail);
}

async function rejects(operation, code) {
  try {
    await operation;
  } catch (error) {
    check(error instanceof RepositoryError && error.code === code,
      `expected ${code}, got ${error.stack ?? error}`);
    return error.facts;
  }
  throw new Error(`expected ${code} rejection`);
}

function fixture(seed) {
  return new Blob([Uint8Array.from({ length }, (_, index) => (seed + index * 31) & 255)]);
}

function project(text, data) {
  return { source: text, assets: [{ name: "tone", data }] };
}

function request(pending) {
  return new Promise((resolve, reject) => {
    pending.onsuccess = () => resolve(pending.result);
    pending.onerror = () => reject(pending.error);
  });
}

// Fixture-only inspection and damage to the disposable origin's private stores.
async function objectStore(name, store, mode, operation) {
  const database = await request(indexedDB.open(name));
  try {
    const transaction = database.transaction(store, mode);
    const done = new Promise((resolve, reject) => {
      transaction.oncomplete = resolve;
      transaction.onabort = () => reject(transaction.error);
    });
    const [result] = await Promise.all([request(operation(transaction.objectStore(store))), done]);
    return result;
  } finally {
    database.close();
  }
}

async function changeAsset(name, descriptor, original, remove) {
  if (descriptor.backend === "indexeddb") {
    await objectStore(name, "chunks", "readwrite", chunks => {
      const key = [descriptor.object, 1];
      return remove ? chunks.delete(key) : chunks.put(fixture(201).slice(0, 65536), key);
    });
    return;
  }
  const root = await navigator.storage.getDirectory();
  const repositories = await root.getDirectoryHandle("neume-repository-v1");
  const directory = await repositories.getDirectoryHandle(name);
  if (remove) {
    await directory.removeEntry(descriptor.object);
    return;
  }
  const file = await directory.getFileHandle(descriptor.object);
  const writer = await file.createWritable();
  const changed = new Uint8Array(await original.arrayBuffer());
  changed[0] ^= 1;
  await writer.write(changed);
  await writer.close();
}

async function stopAtClosedBlob(name, backend, asset) {
  const worker = new Worker("stage-worker.js", { type: "module" });
  try {
    const result = new Promise((resolve, reject) => {
      worker.onmessage = ({ data }) => data.error ? reject(new Error(data.error)) : resolve(data.digest);
      worker.onerror = event => reject(new Error(event.message));
    });
    worker.postMessage({
      name, backend, project: "score", expected: 1, source: "interrupted", asset,
    });
    return await result;
  } finally {
    worker.terminate();
  }
}

async function bytesMatch(observed, expected) {
  const actual = new Uint8Array(await observed.arrayBuffer());
  const original = new Uint8Array(await expected.arrayBuffer());
  return actual.length === original.length && actual.every((byte, index) => byte === original[index]);
}

async function verifyBackend(mode, backend) {
  const name = `neume-smoke-${crypto.randomUUID()}`;
  const repo = await openRepository(name, mode);
  let second;
  try {
    check(repo.backend === backend, `unexpected ${mode} adapter ${repo.backend}`);
    check(await repo.load("score") === null, "empty repository exposed a project");
    const base = fixture(17);
    const initial = await repo.commit("score", null, project(source, base));
    const baseDigest = initial.assets[0].digest;
    const baseline = await repo.load("score");
    check(initial.revision === 1 && baseline.source === source
      && await bytesMatch(baseline.assets[0].data, base), "first revision differs from its input");

    for (const [index, stage] of stages.entries()) {
      const facts = await rejects(
        repo.commit("score", 1, project("must remain unpublished", fixture(60 + index)), { failAt: stage }),
        "injected-failure",
      );
      check(facts.stage === stage, "injected failure stopped at the wrong stage");
      const reopened = await openRepository(name, backend);
      try {
        const retained = await reopened.load("score");
        check(retained.revision === 1 && retained.source === source
          && await bytesMatch(retained.assets[0].data, base), `head moved after ${stage}`);
        await rejects(reopened.loadRevision("score", 2), "missing-revision");
      } finally {
        reopened.close();
      }
    }

    const unpublishedDigest = await stopAtClosedBlob(name, backend, fixture(80));
    check(/^[a-f0-9]{64}$/.test(unpublishedDigest), "worker never finished a private blob");
    check(await objectStore(name, "blobs", "readonly", store => store.get(unpublishedDigest)) === undefined,
      "a terminated worker published a private blob");
    check((await repo.load("score")).revision === 1, "a terminated worker advanced the head");

    // Two independent connections race against the same expected revision.
    second = await openRepository(name, backend);
    const input = [fixture(90), fixture(91)];
    const race = await Promise.allSettled([
      repo.commit("score", 1, project("left", input[0])),
      second.commit("score", 1, project("right", input[1])),
    ]);
    const winner = race.findIndex(result => result.status === "fulfilled");
    check(winner >= 0 && race[1 - winner].status === "rejected", "CAS did not choose one writer");
    const conflict = race[1 - winner].reason;
    check(conflict.code === "conflict" && conflict.facts.actual === 2, "incorrect CAS conflict facts");
    const current = await repo.load("score");
    check(current.revision === 2 && await bytesMatch(current.assets[0].data, input[winner]),
      "head does not point to the CAS winner");

    const descriptor = await objectStore(name, "blobs", "readonly", store => store.get(baseDigest));
    const mirror = await second.commit("mirror", null, {
      source, assets: [{ name: "left", data: base }, { name: "right", data: base }],
    });
    const dedup = await objectStore(name, "blobs", "readonly", store => store.get(baseDigest));
    check(mirror.assets.every(asset => asset.digest === baseDigest) && descriptor.object === dedup.object,
      "identical content failed to reuse the immutable catalog entry");

    // Hold both writers after they have staged a private file or chunk set.
    // One canonical object must be selected when both publish the same digest.
    const sameBytes = fixture(183);
    const { promise: bothStaged, resolve: release } = Promise.withResolvers();
    let staged = 0;
    const barrier = {
      afterBlobClosed() {
        staged += 1;
        if (staged === 2) release();
        return bothStaged;
      },
    };
    const concurrent = await Promise.all([
      repo.commit("different-left", null, project("left", sameBytes), barrier),
      second.commit("different-right", null, project("right", sameBytes), barrier),
    ]);
    check(concurrent[0].assets[0].digest === concurrent[1].assets[0].digest
      && await bytesMatch((await repo.load("different-left")).assets[0].data, sameBytes)
      && await bytesMatch((await repo.load("different-right")).assets[0].data, sameBytes),
    "concurrent catalogs did not publish one immutable content address");

    if (backend === "opfs") {
      const fallback = await openRepository(name, "indexeddb");
      try {
        await fallback.commit("fallback-write", null, project("indexeddb", fixture(184)));
        check((await fallback.load("mirror")).assets[0].digest === baseDigest
          && await bytesMatch((await repo.load("fallback-write")).assets[0].data, fixture(184)),
        "a repository could not read both blob backends");
      } finally {
        fallback.close();
      }
    }

    const cache = await caches.open(name);
    await cache.put("/storage-fixture", new Response("disposable cache"));
    await caches.delete(name);
    check((await repo.load("mirror")).revision === 1, "cache deletion removed durable storage");

    const ref = current.assets[0];
    const target = await objectStore(name, "blobs", "readonly", store => store.get(ref.digest));
    await changeAsset(name, target, input[winner], false);
    const corrupt = await rejects(repo.load("score"), "corrupt-blob");
    check(corrupt.digest === ref.digest && corrupt.revision === 2 && corrupt.backend === backend,
      "corruption facts do not identify the affected revision and asset");
    await changeAsset(name, target, input[winner], true);
    const missing = await rejects(repo.load("score"), "missing-blob");
    check(missing.digest === ref.digest && missing.expectedBytes === length,
      "missing asset facts do not identify expected content");
    const previous = await repo.loadRevision("score", 1);
    check(await bytesMatch(previous.assets[0].data, base), "damage also hid the earlier good revision");
    return {
      name, backend, injectedStages: stages.length, bytes: length, workerTerminated: true,
      compareAndSwap: true, concurrentDeduplication: true, cacheDeletion: true,
      damagedBlobRecovery: true,
    };
  } finally {
    second?.close();
    repo.close();
  }
}

const output = document.querySelector("#result");
let report;
try {
  const saved = sessionStorage.getItem(resumeKey);
  if (saved === null) {
    const cases = [await verifyBackend("auto", "opfs"), await verifyBackend("indexeddb", "indexeddb")];
    sessionStorage.setItem(resumeKey, JSON.stringify(cases));
    location.reload();
  } else {
    sessionStorage.removeItem(resumeKey);
    const cases = JSON.parse(saved);
    for (const { name, backend } of cases) {
      const reopened = await openRepository(name, backend);
      try {
        const mirror = await reopened.load("mirror");
        check(mirror.source === source && await bytesMatch(mirror.assets[0].data, fixture(17)),
          "saved project did not survive a page reload");
      } finally {
        reopened.close();
      }
    }
    report = { ok: true, cases, reloaded: true };
  }
} catch (error) {
  report = { ok: false, error: error.stack ?? String(error) };
}
if (report !== undefined) {
  output.textContent = JSON.stringify(report, null, 2);
  await fetch("result", { method: "POST", body: JSON.stringify(report) });
}
