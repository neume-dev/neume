import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import test from 'node:test';
import { DiscoveryIndex } from '../discovery.mjs';
import { revisionPage } from '../revision-page.mjs';
import { COMPOSITION, REVISION, recordCid } from '../score-repo.mjs';
import { createdAt, cycleFlower, draft, fixtureComposition, root } from './preview.mjs';

const did = 'did:plc:aaaaaaaaaaaaaaaaaaaaaaaa';
const cycle = draft(cycleFlower, fixtureComposition);
const reference = { uri: `at://${did}/${REVISION}/3ltest2222223`, cid: await recordCid(cycle) };
const composition = { $type: COMPOSITION, title: 'Cycle Flower', createdAt, selected: reference };
const revisionRow = { ...reference, value: cycle };
const compositionRow = { uri: fixtureComposition, cid: await recordCid(composition), value: composition };

test('discovery verifies selection and handles a gap, checkpoint, deletion and deactivation', async () => {
  const index = new DiscoveryIndex();
  await index.backfill({ cursor: 7, records: [revisionRow, compositionRow] });
  assert.equal(index.list({ cycleGroups: [8, 8] }).length, 1);
  assert.equal(index.list({ cycleGroups: [4] }).length, 0);
  assert.equal(index.list({ blockedDids: [did] }).length, 0);
  assert.equal(index.list({ package: 'org.neume.structure.cyclic_interlocking@1.0.0' }).length, 1);
  await assert.rejects(index.apply({ sequence: 9, action: 'delete', uri: reference.uri }), /gap/u);
  assert.equal(index.cursor, 7);
  await assert.rejects(index.apply({ sequence: 8, action: 'put', row: { ...revisionRow, cid: compositionRow.cid } }), /identity/u);
  assert.equal(index.cursor, 7);
  const replay = new DiscoveryIndex();
  await replay.backfill(index.checkpoint());
  assert.deepEqual(replay.list(), index.list());
  await Promise.all([
    index.apply({ sequence: 8, action: 'advance' }),
    index.apply({ sequence: 9, action: 'delete', uri: reference.uri }),
  ]);
  assert.equal(index.list().length, 0);
  assert.equal(await index.apply({ sequence: 9, action: 'advance' }), false);
  await index.backfill({ cursor: 10, records: [revisionRow, compositionRow] });
  assert.equal(index.list().length, 1);
  await index.apply({ sequence: 11, action: 'deactivate', did });
  assert.equal(index.list().length, 0);
});

test('the revision page verifies source and escapes untrusted metadata', async () => {
  const source = await readFile(resolve(root, cycleFlower));
  const page = await revisionPage({ record: cycle, reference, source }, '<script>alert(1)</script>');
  assert(page.includes('&lt;script&gt;alert(1)&lt;/script&gt;'));
  assert(!page.includes('<script>'));
  assert(page.includes('8 + 8'));
  assert(page.includes('3, 6, 3'));
  assert(page.includes('polos'));
  await assert.rejects(revisionPage({ record: cycle, reference, source: Buffer.from('other') }, 'Wrong'), /do not match/u);
});
