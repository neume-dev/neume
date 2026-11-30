import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import test from 'node:test';
import { blueskyCard, pinnedLexicon, plyrUpload, plyrUploadBody, tealPlay } from '../music-services.mjs';
import { REVISION, recordCid } from '../score-repo.mjs';
import { createdAt, cycleFlower, draft, fixtureComposition } from './preview.mjs';

const owner = 'did:plc:aaaaaaaaaaaaaaaaaaaaaaaa';
const score = draft(cycleFlower, fixtureComposition);
const reference = { uri: `at://${owner}/${REVISION}/3ltest2222223`, cid: await recordCid(score) };
const revision = { record: score, reference };
const url = 'https://example.test/scores/flower/rev1';

test('Bluesky can carry the page and approved strong reference independently', async () => {
  const draft = { revision, authorDid: owner, url, title: 'Cycle Flower', description: 'Follow a role through the cycle', text: 'Listen to Cycle Flower', createdAt };
  const baseline = await blueskyCard(draft);
  assert.equal(baseline.record.embed.external.uri, url);
  assert.equal(baseline.record.embed.external.associatedRefs, undefined);
  const distinct = await blueskyCard({ ...draft, associate: true });
  assert.deepEqual(distinct.record.embed.external.associatedRefs, [reference]);
  await assert.rejects(blueskyCard({ ...draft, url: `${url}?private=token` }), /no credentials or query/u);
  await assert.rejects(blueskyCard({ ...draft, revision: { ...revision, record: { ...score, extra: 1 } } }), /does not match/u);
  await assert.rejects(pinnedLexicon('app.bsky.embed.external', {}), /identity differs/u);
});

test('Teal receives an opted-in actual play once, with duration in seconds and its true origin', () => {
  const observation = { listenerDid: owner, optedIn: true, recorder: 'neume', mirrored: false,
    playback: { id: 'session-1-play-1', origin: url, startedAt: createdAt, listenedSeconds: 31 },
    track: { title: 'Cycle Flower', artists: ['Neume'], durationSeconds: 100 } };
  const first = tealPlay(observation);
  assert.equal(first.record.duration, 100);
  assert.equal(first.record.originUri, url);
  assert.deepEqual(first.record.artists, [{ artistName: 'Neume' }]);
  assert.equal(first.idempotencyKey, tealPlay(observation).idempotencyKey);
  assert.throws(() => tealPlay({ ...observation, optedIn: false }), /opt in/u);
  assert.throws(() => tealPlay({ ...observation, mirrored: true }), /sole recorder/u);
  assert.throws(() => tealPlay({ ...observation, playback: { ...observation.playback, listenedSeconds: 0 } }), /threshold/u);
});

test('plyr.fm upload uses only the reviewed render and explicit visibility', async () => {
  const audio = Buffer.from('fixture-audio');
  const render = { sha256: createHash('sha256').update(audio).digest('hex'),
    sourceSha256: score.sourceSha256, mediaType: 'audio/wav' };
  const input = { revision, artistDid: owner, title: 'Cycle Flower', artist: 'Neume', url, render, audio };
  await assert.rejects(plyrUpload(input), /public playback/u);
  const { plan, confirmation } = await plyrUpload({ ...input, distributeOriginal: true });
  const form = plyrUploadBody(plan, audio, confirmation);
  assert.deepEqual(Buffer.from(await form.get('file').arrayBuffer()), audio);
  assert.equal(JSON.parse(form.get('publishing')).access.downloads, 'open');
  assert.throws(() => plyrUploadBody({ ...plan, fields: { ...plan.fields, title: 'Changed' } }, audio, confirmation), /exact upload/u);
  assert.throws(() => plyrUploadBody(plan, Buffer.from('tampered'), confirmation), /exact upload/u);
});
