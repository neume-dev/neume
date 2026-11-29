import { createHash } from 'node:crypto';
import { canonicalCid, LexiconSchemaBuilder, lexValue, schemaIndex } from './lexicon-validation.mjs';
import { recordCid, revisionReference } from './score-repo.mjs';

const TEAL_AUTHORITY = 'did:plc:iwhuynr6mm6xxuh25o4do2tx';
const BLUESKY_AUTHORITY = 'did:plc:4v4y5r3lwsbtmsxhile2ljac';
const TEAL_PLAY = 'fm.teal.feed.play';
const TEAL_DEFS = 'fm.teal.feed.defs';
const EXTERNAL = 'app.bsky.embed.external';
const PLYR_TRACK = 'fm.plyr.track';
const DID = /^did:[a-z0-9]+:[a-zA-Z0-9._:%-]+$/u;
const PLYR_UPLOAD_LIMIT = 100 * 1024 * 1024;
const AUDIO_TYPES = new Map([
  ['audio/wav', 'wav'], ['audio/flac', 'flac'], ['audio/mpeg', 'mp3'], ['audio/ogg', 'ogg'],
]);

/** Observed public schema records. A different CID requires compatibility review. */
export const schemaPins = Object.freeze({
  [TEAL_PLAY]: Object.freeze({ authority: TEAL_AUTHORITY, cid: 'bafyreigqm2p2dftaihocdoxneyk7x6j5iijmahh2c7apug47zrhb6tdd3u' }),
  [TEAL_DEFS]: Object.freeze({ authority: TEAL_AUTHORITY, cid: 'bafyreiabceydo5kbi2mzytxuowvf6fb6g7xzxysx5xyevnapjj3x7yao7e' }),
  [EXTERNAL]: Object.freeze({ authority: BLUESKY_AUTHORITY, cid: 'bafyreiferwstdi6t6dn2bzbsuuy2cj5axvgkt4suvjk6zojtzvajogjj4u' }),
  [PLYR_TRACK]: Object.freeze({ authority: 'did:plc:vs3hnzq2daqbszxlysywzy54', cid: 'bafyreihiyz625p5bdihwhczpy3eownmzug2ac5ktcxqd3kxlz74ulhheq4' }),
  'app.rocksky.scrobble': Object.freeze({ authority: 'did:plc:vegqomyce4ssoqs7zwqvgqty', cid: 'bafyreidnjs24vmraxuwg43bjxfu5wpdbst5wwb5nt2osasx44cr5qmux2i' }),
  'ch.indiemusi.alpha.recording': Object.freeze({ authority: 'did:plc:lcmrbur2pydmpelfcs7fjbdx', cid: 'bafyreiaxyygcxerjzcluzkamipiszxj76g24sjoecthzx4dyp24r4ulyxu' }),
});

function require(condition, message) {
  if (!condition) throw new Error(message);
}

/** Check the authority URI, expected CID, and actual record content. */
export async function pinnedLexicon(id, envelope) {
  require(Object.hasOwn(schemaPins, id), 'Unknown music service Lexicon');
  const pin = schemaPins[id];
  const value = envelope?.value;
  require(envelope?.uri === `at://${pin.authority}/com.atproto.lexicon.schema/${id}` &&
    envelope?.cid === pin.cid && value?.id === id && value?.lexicon === 1 &&
    value?.$type === 'com.atproto.lexicon.schema', 'Music service Lexicon identity differs from its pin');
  const cid = await canonicalCid(value);
  require(cid === pin.cid, 'Music service Lexicon content differs from its pin');
  const { $type: _, ...schema } = value;
  return schema;
}

function text(value, maximumBytes, name) {
  require(typeof value === 'string' && value.trim().length > 0 &&
    Buffer.byteLength(value) <= maximumBytes && !/\p{Cc}/u.test(value), `Invalid ${name}`);
  return value;
}

function https(value) {
  const uri = new URL(value);
  require(uri.protocol === 'https:' && !uri.username && !uri.password && !uri.search && !uri.hash &&
    uri.hostname !== 'localhost' && Buffer.byteLength(uri.href) <= 2048,
  'Expected a public HTTPS link with no credentials or query');
  return uri.href;
}

function timestamp(value) {
  const millis = Date.parse(value);
  require(typeof value === 'string' && Number.isFinite(millis) &&
    /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{3})?Z$/u.test(value), 'Expected a UTC timestamp');
  const normalized = new Date(millis).toISOString();
  require(value === normalized || value === normalized.replace('.000Z', 'Z'), 'Invalid UTC timestamp');
  return normalized;
}

async function checkRevision(result) {
  const reference = revisionReference(result?.reference);
  require(await recordCid(result.record) === reference.cid, 'The revision content does not match its reference');
  return reference;
}

/** Build a reviewable Bluesky card. A caller posts it under a separately approved account. */
export async function blueskyCard({ revision, authorDid, url, title, description, text: caption, createdAt, associate = false }) {
  require(typeof authorDid === 'string' && DID.test(authorDid), 'Expected the approved Bluesky author DID');
  const reference = await checkRevision(revision);
  const external = {
    uri: https(url), title: text(title, 256, 'card title'),
    description: text(description, 1024, 'card description'),
    ...(associate ? { associatedRefs: [reference] } : {}),
  };
  text(caption, 3000, 'post text');
  require(Array.from(new Intl.Segmenter().segment(caption)).length <= 300, 'Post text exceeds 300 graphemes');
  return {
    accountAction: 'post-bluesky-card', authorDid, reference,
    record: { $type: 'app.bsky.feed.post', text: caption, createdAt: timestamp(createdAt),
      embed: { $type: EXTERNAL, external } },
  };
}

/** Prepare one opt-in Teal recording from an actual playback observation. */
export function tealPlay({ listenerDid, optedIn, recorder, mirrored, playback, track }) {
  require(optedIn === true && recorder === 'neume' && mirrored === false,
    'Choose Neume as the sole recorder and opt in to public listening history');
  require(typeof listenerDid === 'string' && DID.test(listenerDid),
    'Expected the authorized listener DID');
  require(typeof playback?.id === 'string' && playback.id.length > 0 && playback.id.length <= 128 &&
    Number.isSafeInteger(playback.listenedSeconds) && Number.isSafeInteger(track?.durationSeconds) &&
    track.durationSeconds >= 1 && playback.listenedSeconds <= track.durationSeconds &&
    playback.listenedSeconds >= Math.min(30, Math.ceil(track.durationSeconds / 2)),
  'Playback does not meet the listening threshold');
  require(Array.isArray(track.artists) && track.artists.length > 0 && track.artists.length <= 16,
    'A play needs the selected artist credit');
  const record = {
    $type: TEAL_PLAY, trackName: text(track.title, 256, 'track title'),
    artists: track.artists.map((name) => ({ artistName: text(name, 256, 'artist name') })),
    duration: track.durationSeconds, playedTime: timestamp(playback.startedAt),
    originUri: https(playback.origin),
  };
  const idempotencyKey = createHash('sha256').update(JSON.stringify([
    TEAL_PLAY, listenerDid, playback.id,
  ])).digest('hex');
  return { accountAction: 'write-teal-listen', listenerDid, idempotencyKey, record };
}

/** Preview a public plyr.fm multipart upload bound to exact render bytes. */
export async function plyrUpload({ revision, artistDid, url, title, artist, render, audio, distributeOriginal }) {
  require(typeof artistDid === 'string' && DID.test(artistDid), 'Expected the approved plyr.fm artist DID');
  const reference = await checkRevision(revision);
  require(distributeOriginal === true, 'Approve public playback and original audio download');
  const type = render?.mediaType;
  require(audio instanceof Uint8Array && audio.length > 0 && audio.length <= PLYR_UPLOAD_LIMIT &&
    AUDIO_TYPES.has(type) && typeof render.sha256 === 'string' &&
    createHash('sha256').update(audio).digest('hex') === render.sha256 &&
    render.sourceSha256 === revision.record.sourceSha256,
  'The selected audio differs from the render witness or exceeds the upload limit');
  const fields = {
    title: text(title, 256, 'track title'),
    description: `${text(artist, 256, 'artist credit')}\nScore revision ${https(url)}`,
    publishing: JSON.stringify({ access: { listening: 'public', visibility: 'public', downloads: 'open' }, attach_rights: false }),
  };
  const plan = { accountAction: 'upload-plyr-track', artistDid, reference, fields,
    witness: { sha256: render.sha256, mediaType: type, size: audio.length },
    method: 'POST', path: '/tracks/' };
  return { plan, confirmation: uploadConfirmation(plan) };
}

function uploadConfirmation({ accountAction, artistDid, reference, fields, witness, method, path }) {
  require(accountAction === 'upload-plyr-track' && typeof artistDid === 'string' && DID.test(artistDid) &&
    method === 'POST' && path === '/tracks/' && AUDIO_TYPES.has(witness.mediaType) &&
    typeof witness.sha256 === 'string' && /^[a-f0-9]{64}$/u.test(witness.sha256) &&
    Number.isSafeInteger(witness.size) && witness.size > 0 && witness.size <= PLYR_UPLOAD_LIMIT,
  'Invalid track upload plan');
  const exactReference = revisionReference(reference);
  return createHash('sha256').update(JSON.stringify([
    accountAction, artistDid, exactReference, fields, witness, method, path,
  ])).digest('hex');
}

/** Make the upload body after approval of the reviewed account, bytes and public access. */
export function plyrUploadBody(plan, audio, approval) {
  require(approval === uploadConfirmation(plan) && audio instanceof Uint8Array &&
    audio.length === plan.witness.size && createHash('sha256').update(audio).digest('hex') === plan.witness.sha256,
  'Approve the exact upload plan and bytes before preparing this upload');
  const form = new FormData();
  for (const [name, value] of Object.entries(plan.fields)) form.set(name, value);
  const type = plan.witness.mediaType;
  form.set('file', new Blob([audio], { type }), `render.${AUDIO_TYPES.get(type)}`);
  return form;
}

/** Validate a service payload against the observed public definitions. */
export async function validateServicePayload(payload, envelopes) {
  const kind = payload?.$type;
  if (kind === TEAL_PLAY) {
    const definitions = await Promise.all([TEAL_PLAY, TEAL_DEFS].map((id) => pinnedLexicon(id, envelopes[id])));
    const validator = await LexiconSchemaBuilder.build(schemaIndex(definitions), `${TEAL_PLAY}#main`);
    validator.check(lexValue(payload));
  } else if (kind === EXTERNAL) {
    const definition = await pinnedLexicon(EXTERNAL, envelopes[EXTERNAL]);
    const strongRef = { lexicon: 1, id: 'com.atproto.repo.strongRef', defs: { main: {
      type: 'object', required: ['cid', 'uri'], properties: {
        cid: { type: 'string', format: 'cid' }, uri: { type: 'string', format: 'at-uri' },
      },
    } } };
    const validator = await LexiconSchemaBuilder.build(schemaIndex([definition, strongRef]), `${EXTERNAL}#external`);
    validator.check(lexValue(payload.external));
  } else {
    throw new Error('Unsupported music service payload');
  }
}
