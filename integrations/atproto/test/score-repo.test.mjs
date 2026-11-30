import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import test from 'node:test';
import { recordCid, ScoreRepo, verifySource } from '../score-repo.mjs';
import { createdAt, cycleFlower, draft, fixtureComposition, root, yaman } from './preview.mjs';

const cycle = draft(cycleFlower, fixtureComposition);
const sketch = draft(yaman, fixtureComposition);

test('independent AT Protocol codec validates both Neume owner projections', async () => {
  const source = await readFile(resolve(root, cycleFlower));
  verifySource(cycle, source);
  assert.throws(() => verifySource(cycle, Buffer.concat([source, Buffer.from('\n')])), /do not match/u);
  assert.equal(await recordCid(cycle), await recordCid({ ...cycle }));
  const [realization] = cycle.semantic.realizations;
  const entities = new Set(realization.roles.map(({ entity }) => entity));
  assert.deepEqual(new Set(realization.roles.map(({ name }) => name)),
    new Set(['cycle-gong', 'midpoint-marker', 'polos', 'sangsih']));
  assert(realization.outputs.length > 0);
  assert(realization.outputs.every(({ entity }) => entities.has(entity)));

  verifySource(sketch, await readFile(resolve(root, yaman)));
  assert.equal(sketch.semantic.tuning, 'sruti_22');
  assert.equal(sketch.semantic.scale, 'yaman');
  assert.deepEqual(sketch.semantic.transportCycle.groups, [4, 4, 4, 4]);
  assert(sketch.semantic.parameters.includes('gat.cutoff'));
});

test('record identity retains unknown and null fields and rejects inexact numbers', async () => {
  assert.notEqual(await recordCid(cycle), await recordCid({ ...cycle, extension: null }));
  assert.notEqual(await recordCid(cycle), await recordCid({ ...cycle, semantic: { ...cycle.semantic, extension: [] } }));
  await assert.rejects(recordCid({ ...cycle, extra: 0.1 }), /exactly representable/u);
  await assert.rejects(recordCid({ ...cycle, extra: 2 ** 53 }), /exactly representable/u);
  await assert.rejects(recordCid({ ...cycle, parent: null }), /parent/u);
  await assert.rejects(recordCid({ ...cycle, createdAt: '2026-11-29' }), /createdAt/u);
  await assert.rejects(recordCid({ ...cycle, sourceSha256: 'f'.repeat(63) }), /SHA-256/u);
  await assert.rejects(recordCid({ ...cycle, ['__proto__']: { polluted: true } }), /Unsafe/u);
});

test('publication requires loopback, authenticated scope and frozen approval', async () => {
  assert.throws(() => new ScoreRepo('https://pds.example.invalid'), /loopback/u);
  let requests = 0;
  const fetcher = async () => { requests += 1; throw new Error('unexpected request'); };
  const anonymous = new ScoreRepo('http://localhost:4000', { fetcher });
  await assert.rejects(anonymous.prepare({ revision: cycle }), /authenticated/u);
  const did = 'did:plc:aaaaaaaaaaaaaaaaaaaaaaaa';
  const signedIn = new ScoreRepo('http://localhost:4000', { session: { did, accessJwt: 'fixture' }, fetcher });
  const revisionKey = '3ltest2222223';
  const plan = {
    repo: did, swapCommit: await recordCid(cycle), revision: cycle, revisionKey,
    compositionKey: '3ltest2222222', compositionAction: 'create', composition: {
      $type: 'org.neumelang.score.composition', title: 'Cycle Flower', createdAt,
      selected: { uri: `at://${did}/${cycle.$type}/${revisionKey}`, cid: await recordCid(cycle) },
    },
  };
  await assert.rejects(signedIn.publish({ plan, approval: '' }), /approve/u);
  assert.equal(requests, 0);
});
