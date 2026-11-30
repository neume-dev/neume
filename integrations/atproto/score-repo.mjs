import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { canonicalCid, LexiconSchemaBuilder, lexValue, schemaIndex, validateJson } from './lexicon-validation.mjs';

export const COMPOSITION = 'org.neumelang.score.composition';
export const REVISION = 'org.neumelang.score.revision';
export const MAX_RECORD_BYTES = 256 * 1024;
export const MAX_SOURCE_BYTES = 4 * 1024 * 1024;
const SOURCE_TYPE = 'text/plain';
export const ATTACHMENTS = Object.freeze({
  bundle: Object.freeze({ maxBytes: 16 * 1024 * 1024, mediaType: 'application/octet-stream', filename: 'project.neume-bundle' }),
  audioPreview: Object.freeze({ maxBytes: 6 * 1024 * 1024, mediaType: 'audio/wav', filename: 'preview.wav' }),
  programDocument: Object.freeze({ maxBytes: 16 * 1024 * 1024, mediaType: 'application/json', filename: 'program.json' }),
});
const TID = /^[234567abcdefghij][234567abcdefghijklmnopqrstuvwxyz]{12}$/u;
const DID = /^did:[a-z0-9]+:[a-zA-Z0-9._:%-]+$/u;
const CID = /^bafyrei[a-h][a-z2-7]{50}[aeimquy4]$/u;
const RAW_CID = /^bafkrei[a-h][a-z2-7]{50}[aeimquy4]$/u;
const lexiconRoot = new URL('../../crates/neume-atproto/lexicons/', import.meta.url);
const workspace = fileURLToPath(new URL('../../', import.meta.url));
const run = promisify(execFile);
const lexiconFiles = (await readdir(lexiconRoot)).filter((name) => name.endsWith('.json')).sort();
const documents = await Promise.all(lexiconFiles.map(async (name) =>
  JSON.parse(await readFile(new URL(name, lexiconRoot), 'utf8'))));
const validators = await LexiconSchemaBuilder.buildAll(schemaIndex(documents));

function require(condition, message) {
  if (!condition) throw new Error(message);
}

export function recordAddress(uri, expectedCollection) {
  if (typeof uri !== 'string' || !uri.startsWith('at://') || Buffer.byteLength(uri) > 512) {
    throw new Error('Expected a DID-based record AT URI');
  }
  const [repo, collection, rkey, extra] = uri.slice(5).split('/');
  require(extra === undefined && DID.test(repo) && TID.test(rkey) &&
    [COMPOSITION, REVISION].includes(collection) &&
    (expectedCollection === undefined || collection === expectedCollection),
  'Expected a DID-based Neume record AT URI and a TID key');
  return { repo, collection, rkey };
}

export function revisionReference(reference) {
  require(reference && typeof reference.cid === 'string' && CID.test(reference.cid),
    'Expected an exact revision CID');
  recordAddress(reference.uri, REVISION);
  return { uri: reference.uri, cid: reference.cid };
}

export function validateRecord(record) {
  validateJson(record);
  require(record && [COMPOSITION, REVISION].includes(record.$type), 'Unknown Neume record type');
  require(Buffer.byteLength(JSON.stringify(record)) <= MAX_RECORD_BYTES, 'Record exceeds the preview size limit');
  validators.get(`${record.$type}#main`).check(lexValue(record));
  if (record.$type === COMPOSITION) {
    require(record.title.trim().length > 0, 'Missing composition title');
    revisionReference(record.selected);
  } else {
    recordAddress(record.composition, COMPOSITION);
    require(record.license.trim().length > 0, 'Missing source license');
    require(/^[a-f0-9]{64}$/u.test(record.sourceSha256), 'Invalid source SHA-256');
    require(record.source.$type === 'blob' && record.source.mimeType === SOURCE_TYPE &&
      Number.isSafeInteger(record.source.size) && record.source.size >= 0 &&
      record.source.size <= MAX_SOURCE_BYTES && RAW_CID.test(record.source.ref?.$link),
    'Invalid source blob descriptor');
    require(!Object.hasOwn(record, 'program') || !Object.hasOwn(record, 'programDocument'),
      'Choose one placement for the editable program');
    require(['program', 'programDocument', 'semantic'].some((key) => Object.hasOwn(record, key)),
      'Revision is missing a program or semantic preview');
    for (const [key, limits] of Object.entries(ATTACHMENTS)) {
      if (!Object.hasOwn(record, key)) continue;
      const item = record[key];
      require(item.blob.mimeType === limits.mediaType && item.blob.size > 0 &&
        item.blob.size <= limits.maxBytes && RAW_CID.test(item.blob.ref.$link) &&
        /^[a-f0-9]{64}$/u.test(item.sha256) && item.license.trim().length > 0, 'Invalid attachment descriptor');
      if (key === 'bundle') {
        require(['completeInputsSha256', 'projectContentSha256'].every((field) => /^[a-f0-9]{64}$/u.test(item[field])),
          'Invalid checked bundle witness');
      } else if (key === 'audioPreview') {
        require(item.sourceSha256 === record.sourceSha256, 'The WAV preview belongs to a different source revision');
      }
    }
    for (const key of ['parent', 'remixOf']) {
      if (Object.hasOwn(record, key)) revisionReference(record[key]);
    }
  }
  return record;
}

export async function recordCid(record) {
  return canonicalCid(validateRecord(record));
}

export function verifySource(record, bytes) {
  validateRecord(record);
  require(record.$type === REVISION && bytes instanceof Uint8Array && bytes.length <= MAX_SOURCE_BYTES,
    'Expected a revision and bounded source bytes');
  new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  require(matchesBlob(record.source, record.sourceSha256, bytes), 'Source bytes do not match this revision');
}

function matchesBlob(descriptor, sha256, bytes) {
  const digest = createHash('sha256').update(bytes).digest();
  const rawCidBytes = Buffer.concat([Buffer.from([1, 0x55, 0x12, 32]), digest]);
  return sha256 === digest.toString('hex') && descriptor.size === bytes.length &&
    descriptor.ref.$link === base32(rawCidBytes);
}

function verifyAttachment(record, name, bytes) {
  require(Object.hasOwn(ATTACHMENTS, name) && Object.hasOwn(record, name), 'The revision does not contain this attachment');
  const descriptor = record[name];
  require(bytes instanceof Uint8Array && bytes.length <= ATTACHMENTS[name].maxBytes &&
    matchesBlob(descriptor.blob, descriptor.sha256, bytes), 'Attachment bytes do not match this revision');
  if (name === 'programDocument') {
    const decoded = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    const program = JSON.parse(decoded);
    validateJson(program, 0, 96);
    validators.get('org.neumelang.program.defs#program').check(lexValue(program));
  }
}

function verifySelectedAttachments(record, bytes) {
  for (const [name, payload] of Object.entries(bytes)) verifyAttachment(record, name, payload);
  for (const name of Object.keys(ATTACHMENTS)) {
    require(!Object.hasOwn(record, name) || Object.hasOwn(bytes, name), `Select the reviewed ${name} file`);
  }
}

/** Check that editable JSON and the exact source encode the same program. */
export async function verifyEditableProgram(record, source, attachments = {}) {
  if (!record.program && !attachments.programDocument) return;
  const recordBytes = JSON.stringify(record);
  const sourceBytes = Buffer.from(source);
  const documentBytes = attachments.programDocument && Buffer.from(attachments.programDocument);
  const temporary = await mkdtemp(join(tmpdir(), 'neume-verify-program-'));
  try {
    const recordPath = join(temporary, 'revision.json');
    const sourcePath = join(temporary, 'score.neu');
    const documentPath = join(temporary, 'program.json');
    await writeFile(recordPath, recordBytes);
    await writeFile(sourcePath, sourceBytes);
    if (documentBytes) {
      await writeFile(documentPath, documentBytes);
    }
    const args = documentBytes ?
      ['verify-program-document', recordPath, documentPath, sourcePath] :
      ['verify', recordPath, sourcePath];
    const verifier = process.env.NEUME_ATPROTO_BIN;
    if (verifier) await run(verifier, args, { cwd: workspace });
    else await run('cargo', ['run', '--quiet', '--locked', '-p', 'neume-atproto', '--', ...args], { cwd: workspace });
  } finally {
    await rm(temporary, { recursive: true, force: true });
  }
}

function base32(bytes) {
  const alphabet = 'abcdefghijklmnopqrstuvwxyz234567';
  let result = 'b';
  let pending = 0;
  let count = 0;
  for (const byte of bytes) {
    pending = (pending << 8) | byte;
    count += 8;
    while (count >= 5) {
      count -= 5;
      result += alphabet[(pending >> count) & 31];
    }
  }
  if (count !== 0) result += alphabet[(pending << (5 - count)) & 31];
  return result;
}

function sameReference(first, second) {
  return first?.uri === second?.uri && first?.cid === second?.cid;
}

async function readBounded(response, limit) {
  require(response.body, 'The PDS returned an empty response');
  const reader = response.body.getReader();
  const chunks = [];
  let length = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) return Buffer.concat(chunks, length);
      length += value.byteLength;
      require(length <= limit, 'The PDS response exceeds the byte limit');
      chunks.push(value);
    }
  } finally {
    try { await reader.cancel(); } catch { /* Keep the original response error. */ }
    reader.releaseLock();
  }
}

class PdsError extends Error {
  constructor(status, name) {
    super(`PDS request failed (${status}${name ? ` ${name}` : ''})`);
    this.status = status;
    this.code = name;
  }
}

/** Use an explicit loopback PDS for the experimental schema. */
export class ScoreRepo {
  #origin;
  #fetch;
  #session;

  constructor(service, { session, fetcher = fetch } = {}) {
    const url = new URL(service);
    require(['http:', 'https:'].includes(url.protocol) &&
      ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname) && url.pathname === '/' &&
      !url.username && !url.password && !url.search && !url.hash,
    'The experimental score collections use an explicit loopback PDS origin');
    require(session === undefined || (DID.test(session.did) && typeof session.accessJwt === 'string' &&
      session.accessJwt.length > 0 && !/\s/u.test(session.accessJwt)), 'Invalid test PDS session');
    this.#origin = url.origin;
    this.#fetch = fetcher;
    this.#session = session ? { did: session.did, accessJwt: session.accessJwt } : undefined;
  }

  async #request(method, endpoint, { params, body, mediaType, limit = MAX_RECORD_BYTES * 2 } = {}) {
    const url = new URL(`/xrpc/${endpoint}`, this.#origin);
    if (params) url.search = new URLSearchParams(params).toString();
    const headers = new Headers();
    if (method === 'POST') {
      require(this.#session, 'Publishing requires an authenticated test account');
      headers.set('authorization', `Bearer ${this.#session.accessJwt}`);
      headers.set('content-type', mediaType ?? 'application/json');
    }
    const response = await this.#fetch(url, {
      method, headers, redirect: 'error', signal: AbortSignal.timeout(15_000),
      body: body === undefined || mediaType ? body : JSON.stringify(body),
    });
    const bytes = await readBounded(response, response.ok ? limit : 32 * 1024);
    if (!response.ok) {
      let code;
      try { code = JSON.parse(bytes).error; } catch { /* An intermediary may send text. */ }
      throw new PdsError(response.status, typeof code === 'string' && /^[a-zA-Z0-9_]+$/u.test(code) ? code : undefined);
    }
    return bytes;
  }

  async getRecord(uri, cid) {
    const params = recordAddress(uri);
    if (cid !== undefined) require(CID.test(cid), 'Expected the exact record CID');
    const bytes = await this.#request('GET', 'com.atproto.repo.getRecord', { params });
    const result = JSON.parse(bytes);
    require(result.uri === uri && (cid === undefined || result.cid === cid) &&
      await recordCid(result.value) === result.cid && result.value.$type === params.collection,
    'The record URI, collection, or CID differs from the requested reference');
    return result;
  }

  async #optionalRecord(uri) {
    try {
      return await this.getRecord(uri);
    } catch (error) {
      if (error instanceof PdsError && error.code === 'RecordNotFound') return undefined;
      throw error;
    }
  }

  async latestCommit(did) {
    require(typeof did === 'string' && DID.test(did), 'Expected a repository DID');
    const bytes = await this.#request('GET', 'com.atproto.sync.getLatestCommit', { params: { did } });
    const { cid } = JSON.parse(bytes);
    require(typeof cid === 'string' && CID.test(cid), 'The PDS returned an invalid commit CID');
    return cid;
  }

  /** Verify the exact selected record and then retrieve and check the source. */
  async download(reference, { include = [] } = {}) {
    const { uri, cid } = revisionReference(reference);
    const record = await this.getRecord(uri, cid);
    const { repo: did } = recordAddress(uri, REVISION);
    const source = await this.#request('GET', 'com.atproto.sync.getBlob', {
      params: { did, cid: record.value.source.ref.$link }, limit: MAX_SOURCE_BYTES,
    });
    verifySource(record.value, source);
    const attachments = {};
    for (const name of new Set(include)) {
      require(Object.hasOwn(ATTACHMENTS, name) && Object.hasOwn(record.value, name), 'The revision does not contain this attachment');
      const bytes = await this.#request('GET', 'com.atproto.sync.getBlob', {
        params: { did, cid: record.value[name].blob.ref.$link }, limit: ATTACHMENTS[name].maxBytes,
      });
      verifyAttachment(record.value, name, bytes);
      attachments[name] = bytes;
    }
    await verifyEditableProgram(record.value, source, attachments);
    return { record: record.value, source, reference: { uri, cid }, attachments };
  }

  async #upload(bytes, expected) {
    const upload = JSON.parse(await this.#request('POST', 'com.atproto.repo.uploadBlob', {
      body: bytes, mediaType: expected.mimeType,
    }));
    require(upload.blob?.ref?.$link === expected.ref.$link && upload.blob?.size === expected.size &&
      upload.blob?.mimeType === expected.mimeType && upload.blob?.$type === 'blob',
    'The PDS returned a different blob descriptor');
  }

  /** Follow a composition pointer after verifying both records. */
  async selected(uri, options) {
    recordAddress(uri, COMPOSITION);
    const { value: composition } = await this.getRecord(uri);
    const revision = await this.download(composition.selected, options);
    require(revision.record.composition === uri, 'The selected revision belongs to another composition');
    return { composition, ...revision };
  }

  /** Freeze the complete write set and a receipt for explicit approval. */
  async prepare({ revision: draft, source, revisionKey, title, attachments = {} }) {
    require(this.#session, 'Publishing requires an authenticated test account');
    const revision = structuredClone(draft);
    verifySource(revision, source);
    verifySelectedAttachments(revision, attachments);
    await verifyEditableProgram(revision, source, attachments);
    require(TID.test(revisionKey), 'Expected a TID for the immutable revision');
    const { repo, rkey: compositionKey } = recordAddress(revision.composition, COMPOSITION);
    require(repo === this.#session.did, 'The session owns a different repository');
    const swapCommit = await this.latestCommit(repo);
    const current = await this.#optionalRecord(revision.composition);
    const uri = `at://${repo}/${REVISION}/${revisionKey}`;
    const selected = { uri, cid: await recordCid(revision) };
    const existing = await this.#optionalRecord(uri);
    if (existing) {
      require(existing.cid === selected.cid && sameReference(selected, current?.value.selected),
        'This immutable revision key is already in use');
      return { alreadyPublished: true, selected, composition: current.value };
    }
    require(sameReference(revision.parent, current?.value.selected),
      'The parent differs from the currently selected revision');
    if (revision.parent) {
      const parent = await this.getRecord(revision.parent.uri, revision.parent.cid);
      require(parent.value.composition === revision.composition, 'The parent belongs to another composition');
    }
    if (revision.remixOf) await this.getRecord(revision.remixOf.uri, revision.remixOf.cid);
    const composition = validateRecord({
      ...(current?.value ?? { $type: COMPOSITION, createdAt: revision.createdAt }), title, selected,
    });
    const plan = {
      repo, swapCommit, revisionKey, compositionKey,
      compositionAction: current ? 'update' : 'create',
      revision, composition,
    };
    return { plan, confirmation: await planConfirmation(plan) };
  }

  /** Apply an approved plan atomically. A stale plan needs a fresh preview. */
  async publish({ plan: approvedPlan, approval, source: approvedSource, attachments: approvedAttachments = {}, attachmentApprovals = {} }) {
    const plan = structuredClone(approvedPlan);
    require(this.#session && plan.repo === this.#session.did, 'The session owns a different repository');
    const source = approvedSource instanceof Uint8Array ? Buffer.from(approvedSource) : approvedSource;
    const attachments = Object.fromEntries(
      Object.entries(approvedAttachments).map(([name, bytes]) =>
        [name, bytes instanceof Uint8Array ? Buffer.from(bytes) : bytes]),
    );
    const receipts = { ...attachmentApprovals };
    require(approval === await planConfirmation(plan), 'Review and approve the exact publication plan');
    verifySource(plan.revision, source);
    verifySelectedAttachments(plan.revision, attachments);
    await verifyEditableProgram(plan.revision, source, attachments);
    for (const name of Object.keys(attachments)) {
      require(receipts[name] === plan.revision[name].sha256, `Approve the exact ${name} attachment`);
    }
    const current = await this.#optionalRecord(plan.revision.composition);
    const selected = plan.composition.selected;
    const existing = await this.#optionalRecord(selected.uri);
    if (existing) {
      require(existing.cid === selected.cid && sameReference(selected, current?.value.selected) &&
        current.cid === await recordCid(plan.composition), 'This immutable revision key is already in use');
      return selected;
    }
    require(sameReference(plan.revision.parent, current?.value.selected) &&
      await this.latestCommit(plan.repo) === plan.swapCommit,
    'The repository changed. Prepare and approve a new publication plan');

    await this.#upload(source, plan.revision.source);
    for (const [name, bytes] of Object.entries(attachments)) {
      await this.#upload(bytes, plan.revision[name].blob);
    }
    await this.#request('POST', 'com.atproto.repo.applyWrites', { body: {
      repo: plan.repo, swapCommit: plan.swapCommit,
      writes: [
        { $type: 'com.atproto.repo.applyWrites#create', collection: REVISION, rkey: plan.revisionKey, value: plan.revision },
        { $type: `com.atproto.repo.applyWrites#${plan.compositionAction}`, collection: COMPOSITION,
          rkey: plan.compositionKey, value: plan.composition },
      ],
    } });
    await this.getRecord(selected.uri, selected.cid);
    await this.getRecord(plan.revision.composition, await recordCid(plan.composition));
    return selected;
  }
}

async function planConfirmation(plan) {
  const { repo, swapCommit, revisionKey, compositionKey, compositionAction, revision, composition } = plan;
  require(typeof repo === 'string' && DID.test(repo) && CID.test(swapCommit) && TID.test(revisionKey) &&
    TID.test(compositionKey) && ['create', 'update'].includes(compositionAction), 'Invalid write set');
  const revisionCid = await recordCid(revision);
  const compositionCid = await recordCid(composition);
  require(revision.$type === REVISION && composition.$type === COMPOSITION &&
    `at://${repo}/${COMPOSITION}/${compositionKey}` === revision.composition &&
    `at://${repo}/${REVISION}/${revisionKey}` === composition.selected.uri &&
    revisionCid === composition.selected.cid, 'The write set refers to a different revision');
  return createHash('sha256').update(JSON.stringify([
    repo, swapCommit, revisionKey, compositionKey, compositionAction, revisionCid, compositionCid,
  ])).digest('hex');
}

/** Save a checked import in a new directory. Preserve the exact remix reference. */
export async function saveRemix(directory, result) {
  const reference = revisionReference(result.reference);
  verifySource(result.record, result.source);
  const attachments = Object.entries(result.attachments ?? {});
  for (const [name, bytes] of attachments) verifyAttachment(result.record, name, bytes);
  await verifyEditableProgram(result.record, result.source, result.attachments);
  require(await recordCid(result.record) === reference.cid, 'Remix reference differs from the verified record');
  await mkdir(directory);
  try {
    await writeFile(join(directory, 'score.neu'), result.source, { flag: 'wx' });
    if (result.record.program) {
      await writeFile(join(directory, 'program.json'), `${JSON.stringify(result.record.program, null, 2)}\n`, { flag: 'wx' });
    }
    for (const [name, bytes] of attachments) {
      await writeFile(join(directory, ATTACHMENTS[name].filename), bytes, { flag: 'wx' });
    }
    await writeFile(join(directory, 'revision.json'), `${JSON.stringify(result.record, null, 2)}\n`, { flag: 'wx' });
    await writeFile(join(directory, 'origin.json'), `${JSON.stringify(reference, null, 2)}\n`, { flag: 'wx' });
  } catch (error) {
    await rm(directory, { recursive: true, force: true });
    throw error;
  }
}
