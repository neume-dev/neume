import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { COMPOSITION, REVISION, ScoreRepo, saveRemix } from '../score-repo.mjs';
import { canonicalCid } from '../lexicon-validation.mjs';
import { blueskyCard, tealPlay } from '../music-services.mjs';
import { createdAt, cycleFlower, draft, root, runTool, yaman } from './preview.mjs';

async function startLocalService() {
  if (process.env.NEUME_TEST_PDS_URL) return { url: process.env.NEUME_TEST_PDS_URL, close() {} };
  const { TestNetworkNoAppView } = await import('@atproto/dev-env');
  const network = await TestNetworkNoAppView.create();
  return { url: network.pds.url, close: () => network.close() };
}

async function xrpc(service, name, { params, body, token } = {}) {
  const url = new URL(`/xrpc/${name}`, service);
  if (params) url.search = new URLSearchParams(params);
  const headers = new Headers();
  if (body) headers.set('content-type', 'application/json');
  if (token) headers.set('authorization', `Bearer ${token}`);
  const response = await fetch(url, {
    method: body ? 'POST' : 'GET', headers, body: body ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(15_000), redirect: 'error',
  });
  const value = response.status === 204 ? undefined : await response.json();
  assert(response.ok, `PDS request ${name} failed with ${response.status} ${value?.error ?? ''}`);
  return value;
}

async function makeAttachments(temporary, sourceBytes, revision) {
  const source = join(temporary, 'flower.neu');
  const spec = join(temporary, 'flower.neume-spec.toml');
  const lock = join(temporary, 'flower.neume-lock.json');
  const snapshot = join(temporary, 'flower.neume-project');
  const bundle = join(temporary, 'flower.neume-bundle');
  const base = join(temporary, 'base.json');
  const checked = join(temporary, 'checked.json');
  const wav = join(temporary, 'preview.wav');
  await Promise.all([
    writeFile(source, sourceBytes), writeFile(spec, 'schema_version = 2\n'),
    writeFile(base, JSON.stringify(revision)),
  ]);
  runTool('neume-cli', ['project', 'save', 'flower.neu', '-o', snapshot], { cwd: temporary });
  runTool('neume-cli', ['project', 'lock', spec, '-o', lock]);
  runTool('neume-cli', ['project', 'bundle', 'pack', spec, '--lock', lock, '--project', snapshot, '-o', bundle]);
  await writeFile(checked, runTool('neume-atproto', ['attach-bundle', base, bundle, '--license', 'MIT']));
  const withArtifacts = JSON.parse(runTool('neume-atproto', [
    'render-preview', checked, source, '--seconds', '1', '--output', wav, '--license', 'MIT',
  ]));
  return { revision: withArtifacts, attachments: { bundle: await readFile(bundle), audioPreview: await readFile(wav) } };
}

async function musicPayloads(service, session, published) {
  const { did, accessJwt } = session;
  const url = `https://example.test/score/${published.reference.cid}`;
  const card = await blueskyCard({ revision: published, authorDid: did, url, title: 'Cycle Flower',
    description: 'See the score and its complementary roles', text: 'Listen to Cycle Flower',
    createdAt, associate: true });
  const observation = { listenerDid: did, optedIn: true, recorder: 'neume', mirrored: false,
    playback: { id: 'fixture-listen-1', origin: url, startedAt: createdAt, listenedSeconds: 31 },
    track: { title: 'Cycle Flower', artists: ['Neume'], durationSeconds: 90 } };
  assert.throws(() => tealPlay({ ...observation, optedIn: false }), /opt in/u);
  const list = await xrpc(service, 'com.atproto.repo.listRecords', { params: { repo: did, collection: 'fm.teal.feed.play' } });
  assert.deepEqual(list.records, []);
  const play = tealPlay(observation);
  assert.equal(play.idempotencyKey, tealPlay(observation).idempotencyKey);
  for (const [record, rkey, validate] of [
    [card.record, '3ltest222222d', true],
    [play.record, '3ltest222222e', false],
  ]) {
    const collection = record.$type;
    const result = await xrpc(service, 'com.atproto.repo.createRecord', {
      token: accessJwt, body: { repo: did, collection, rkey, record, validate },
    });
    const receipt = await xrpc(service, 'com.atproto.repo.getRecord', { params: { repo: did, collection, rkey } });
    assert.equal(receipt.uri, `at://${did}/${collection}/${rkey}`);
    assert.equal(receipt.cid, result.cid);
    assert.equal(receipt.cid, await canonicalCid(record));
    assert.deepEqual(receipt.value, record);
  }
}

test('publish, race, verify artifacts and remix on a disposable PDS', async () => {
  const service = await startLocalService();
  const temporary = await mkdtemp(join(tmpdir(), 'neume-atproto-'));
  try {
    const reader = new ScoreRepo(service.url);
    const { did, accessJwt } = await xrpc(service.url, 'com.atproto.server.createAccount', { body: {
      handle: 'composer.test', email: 'composer@example.test', password: randomUUID(),
    } });
    const writer = new ScoreRepo(service.url, { session: { did, accessJwt } });
    const composition = `at://${did}/${COMPOSITION}/3ltest2222222`;
    const firstRevision = draft(cycleFlower, composition);
    const firstSource = await readFile(resolve(root, cycleFlower));
    const first = await writer.prepare({
      revision: firstRevision, source: firstSource, revisionKey: '3ltest2222223', title: 'Cycle Flower',
    });
    const invalidToken = new ScoreRepo(service.url, { session: { did, accessJwt: 'bad-test-token' } });
    await assert.rejects(invalidToken.publish({ plan: first.plan, approval: first.confirmation, source: firstSource }), /PDS request failed/u);
    await assert.rejects(reader.getRecord(composition), /RecordNotFound/u);
    const interrupted = new ScoreRepo(service.url, { session: { did, accessJwt }, fetcher: async (url, options) => {
      const response = await fetch(url, options);
      if (url.pathname.endsWith('com.atproto.repo.applyWrites') && response.ok) {
        await response.arrayBuffer();
        throw new Error('response interrupted after commit');
      }
      return response;
    } });
    await assert.rejects(interrupted.publish({ plan: first.plan, approval: first.confirmation, source: firstSource }), /interrupted/u);
    const selected = await writer.publish({ plan: first.plan, approval: first.confirmation, source: firstSource });
    assert.deepEqual(await writer.publish({ plan: first.plan, approval: first.confirmation, source: firstSource }), selected);
    const independentlyRead = await xrpc(service.url, 'com.atproto.repo.getRecord', { params: {
      repo: did, collection: REVISION, rkey: '3ltest2222223',
    } });
    assert.equal(independentlyRead.cid, selected.cid);
    assert.deepEqual((await reader.selected(composition)).source, firstSource);

    const parentPath = join(temporary, 'parent.json');
    await writeFile(parentPath, JSON.stringify(selected));
    const secondRevision = draft(yaman, composition, { parentPath });
    const secondSource = await readFile(resolve(root, yaman));
    const second = await writer.prepare({
      revision: secondRevision, source: secondSource, revisionKey: '3ltest2222224', title: 'Yaman in Teental',
    });
    const stale = await writer.prepare({
      revision: secondRevision, source: secondSource, revisionKey: '3ltest2222225', title: 'Another selection',
    });
    const results = await Promise.allSettled([second, stale].map(({ plan, confirmation }) =>
      writer.publish({ plan, approval: confirmation, source: secondSource })));
    const successes = results.filter((item) => item.status === 'fulfilled');
    assert.equal(successes.length, 1);
    const failure = results.find((item) => item.status === 'rejected');
    assert.match(failure.reason.message, /changed|InvalidSwap/u);
    const latest = successes[0].value;
    assert.deepEqual((await reader.selected(composition)).reference, latest);
    assert.deepEqual((await reader.download(selected)).source, firstSource);
    await assert.rejects(reader.download({ uri: selected.uri, cid: latest.cid }), /differs/u);
    const destination = join(temporary, 'remix');
    await saveRemix(destination, await reader.download(selected));
    assert.deepEqual(await readFile(join(destination, 'score.neu')), firstSource);
    assert.deepEqual(JSON.parse(await readFile(join(destination, 'origin.json'), 'utf8')), selected);
    assert.deepEqual(JSON.parse(await readFile(join(destination, 'revision.json'), 'utf8')), firstRevision);
    const remix = draft(cycleFlower, `at://${did}/${COMPOSITION}/3ltest2222226`, { remixPath: join(destination, 'origin.json') });
    const artifactDraft = await makeAttachments(temporary, firstSource, remix);
    const newWork = await writer.prepare({ ...artifactDraft, source: firstSource,
      revisionKey: '3ltest2222227', title: 'My Cycle Flower remix' });
    const approved = { plan: newWork.plan, approval: newWork.confirmation, source: firstSource,
      attachments: artifactDraft.attachments };
    await assert.rejects(writer.publish(approved), /Approve the exact bundle/u);
    await assert.rejects(writer.publish({ ...approved, attachmentApprovals: { bundle: artifactDraft.revision.bundle.sha256 } }), /Approve the exact audioPreview/u);
    const next = await writer.publish({ ...approved, attachmentApprovals: {
      bundle: artifactDraft.revision.bundle.sha256,
      audioPreview: artifactDraft.revision.audioPreview.sha256,
    } });
    const sourceOnly = await reader.download(next);
    assert.deepEqual(sourceOnly.attachments, {});
    assert.deepEqual(sourceOnly.record.remixOf, selected);
    const withArtifacts = await reader.download(next, { include: ['bundle', 'audioPreview'] });
    assert.deepEqual(withArtifacts.attachments, artifactDraft.attachments);
    const fullDestination = join(temporary, 'with-artifacts');
    await saveRemix(fullDestination, withArtifacts);
    const downloadedRecord = join(fullDestination, 'revision.json');
    runTool('neume-atproto', ['verify-attachment', downloadedRecord, join(fullDestination, 'project.neume-bundle'), '--kind', 'bundle']);
    runTool('neume-atproto', ['verify-attachment', downloadedRecord, join(fullDestination, 'preview.wav'), '--kind', 'audio-preview']);
    await musicPayloads(service.url, { did, accessJwt }, sourceOnly);
    await xrpc(service.url, 'com.atproto.repo.deleteRecord', { token: accessJwt,
      body: { repo: did, collection: REVISION, rkey: '3ltest2222223', swapRecord: selected.cid } });
    await assert.rejects(reader.download(selected), /RecordNotFound/u);
    const fresh = { ...remix, composition: `at://${did}/${COMPOSITION}/3ltest222222b` };
    await assert.rejects(writer.prepare({ revision: fresh, source: firstSource,
      revisionKey: '3ltest222222c', title: 'Deleted remix origin' }), /RecordNotFound/u);
  } finally {
    await service.close();
    await rm(temporary, { recursive: true, force: true });
  }
});

test('collaborators exchange editable program revisions and a typed blob on the PDS', async () => {
  const service = await startLocalService();
  const temporary = await mkdtemp(join(tmpdir(), 'neume-program-'));
  try {
    async function account(handle) {
      const session = await xrpc(service.url, 'com.atproto.server.createAccount', {
        body: { handle, email: `${handle}@example.test`, password: randomUUID() },
      });
      return { did: session.did, repo: new ScoreRepo(service.url, { session }) };
    }

    const author = await account('program-author.test');
    const collaborator = await account('program-editor.test');
    const originalSource = await readFile(resolve(root, cycleFlower));
    const revision = draft(cycleFlower, `at://${author.did}/${COMPOSITION}/3ltest2222222`, { editable: true });
    const selected = await author.repo.prepare({
      revision, source: originalSource, revisionKey: '3ltest2222223', title: 'Cycle Flower',
    });
    const original = await author.repo.publish({
      plan: selected.plan, approval: selected.confirmation, source: originalSource,
    });
    const received = await collaborator.repo.download(original);
    assert.deepEqual(received.record.program, revision.program);
    const imported = join(temporary, 'import');
    await saveRemix(imported, received);
    const importedProgram = join(imported, 'program.json');
    const importedOrigin = join(imported, 'origin.json');
    runTool('neume-atproto', ['verify', join(imported, 'revision.json'), join(imported, 'score.neu')]);
    const program = JSON.parse(await readFile(importedProgram, 'utf8'));
    const tempo = program.statements[0].node.value.node;
    assert.equal(tempo.value, '96');
    tempo.value = '104';
    const editedProgram = join(temporary, 'edited-program.json');
    await writeFile(editedProgram, JSON.stringify(program));
    const edited = runTool('neume-atproto', ['decode-program', editedProgram]);
    assert.match(edited, /^@bpm 104$/mu);
    const editedPath = join(temporary, 'reprise.neu');
    await writeFile(editedPath, edited);

    const programDocument = join(temporary, 'published-program.json');
    const remix = draft(editedPath, `at://${collaborator.did}/${COMPOSITION}/3ltest2222224`, {
      programDocument, remixPath: importedOrigin,
    });
    const attachments = { programDocument: await readFile(programDocument) };
    const source = await readFile(editedPath);
    const next = await collaborator.repo.prepare({
      revision: remix, source, attachments, revisionKey: '3ltest2222225', title: 'Cycle Flower Reprise',
    });
    const write = { plan: next.plan, approval: next.confirmation, source, attachments };
    await assert.rejects(collaborator.repo.publish(write), /Approve the exact programDocument/u);
    const published = await collaborator.repo.publish({
      ...write, attachmentApprovals: { programDocument: remix.programDocument.sha256 },
    });

    const returned = await author.repo.download(published, { include: ['programDocument'] });
    assert.deepEqual(returned.record.remixOf, original);
    assert.deepEqual(returned.source, source);
    assert.deepEqual(returned.attachments.programDocument, attachments.programDocument);
    const destination = join(temporary, 'reprise');
    await saveRemix(destination, returned);
    runTool('neume-atproto', [
      'verify-program-document', join(destination, 'revision.json'),
      join(destination, 'program.json'), join(destination, 'score.neu'),
    ]);
  } finally {
    await service.close();
    await rm(temporary, { recursive: true, force: true });
  }
});
