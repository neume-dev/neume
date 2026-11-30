import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import test from 'node:test';

import { canonicalCid } from '../lexicon-validation.mjs';
import { revisionPage } from '../revision-page.mjs';
import { recordCid, ScoreRepo, validateRecord } from '../score-repo.mjs';
import { cycleFlower, draft, fixtureComposition, root } from './preview.mjs';

test('an editable score passes independent Lexicon validation and DAG-CBOR identity', async () => {
  const revision = draft(cycleFlower, fixtureComposition, { editable: true });
  assert.equal(revision.semantic, undefined);
  assert.ok(revision.program.statements.length > 1);
  assert.equal(await recordCid(revision), await canonicalCid(revision));

  const incomplete = structuredClone(revision);
  delete incomplete.program.statements;
  assert.throws(() => validateRecord(incomplete), /statements/u);

  const malformed = structuredClone(revision);
  delete malformed.program.statements[0].node.$type;
  assert.throws(() => validateRecord(malformed), /type|union/u);

  const source = await readFile(resolve(root, cycleFlower));
  const cid = await recordCid(revision);
  const reference = { uri: `at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/${revision.$type}/3ltest2222223`, cid };
  const html = await revisionPage({ reference, record: revision, source }, 'Cycle Flower');
  assert.match(html, /Download the editable program JSON/u);
  assert.doesNotMatch(html, /12-EDO/u);

  const inconsistent = { ...revision, program: { statements: [] } };
  validateRecord(inconsistent);
  const repo = new ScoreRepo('http://localhost:4000', {
    session: { did: 'did:plc:aaaaaaaaaaaaaaaaaaaaaaaa', accessJwt: 'fixture' },
    fetcher: async () => assert.fail('reject before making a PDS request'),
  });
  await assert.rejects(repo.prepare({
    revision: inconsistent, source, title: 'Cycle Flower', revisionKey: '3ltest2222223',
  }), /program differs from the exact revision source/u);
});
