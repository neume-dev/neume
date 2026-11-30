import { open, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { ATTACHMENTS, MAX_RECORD_BYTES, MAX_SOURCE_BYTES, ScoreRepo, saveRemix } from './score-repo.mjs';
import { revisionPage } from './revision-page.mjs';

const [operation, ...argv] = process.argv.slice(2);
const { values } = parseArgs({ args: argv, options: {
  service: { type: 'string' }, record: { type: 'string' }, source: { type: 'string' },
  title: { type: 'string' }, 'revision-key': { type: 'string' }, approval: { type: 'string' },
  reference: { type: 'string' }, composition: { type: 'string' }, output: { type: 'string' },
  bundle: { type: 'string' }, 'audio-preview': { type: 'string' }, 'program-document': { type: 'string' },
  'bundle-approval': { type: 'string' }, 'audio-preview-approval': { type: 'string' },
  'program-document-approval': { type: 'string' },
  'include-bundle': { type: 'boolean' }, 'include-audio-preview': { type: 'boolean' },
  'include-program-document': { type: 'boolean' },
}, allowPositionals: false });

function expected(name) {
  const value = values[name];
  if (!value) throw new Error(`Pass --${name}`);
  return value;
}

async function readBounded(filename, maximum) {
  const file = await open(resolve(filename), 'r');
  try {
    const buffer = Buffer.alloc(maximum + 1);
    let total = 0;
    while (total < buffer.length) {
      const { bytesRead } = await file.read(buffer, total, buffer.length - total, null);
      if (bytesRead === 0) break;
      total += bytesRead;
    }
    if (total > maximum) throw new Error('Input exceeds the file size limit');
    return buffer.subarray(0, total);
  } finally {
    await file.close();
  }
}

async function readJson(name) {
  const bytes = await readBounded(expected(name), MAX_RECORD_BYTES * 4);
  return JSON.parse(bytes.toString('utf8'));
}

let result;
if (operation === 'prepare' || operation === 'publish') {
  const writer = new ScoreRepo(expected('service'), { session: {
    did: process.env.NEUME_TEST_PDS_DID, accessJwt: process.env.NEUME_TEST_PDS_TOKEN,
  } });
  const source = await readBounded(expected('source'), MAX_SOURCE_BYTES);
  const attachments = {};
  if (values.bundle) attachments.bundle = await readBounded(values.bundle, ATTACHMENTS.bundle.maxBytes);
  if (values['audio-preview']) attachments.audioPreview = await readBounded(values['audio-preview'], ATTACHMENTS.audioPreview.maxBytes);
  if (values['program-document']) attachments.programDocument = await readBounded(values['program-document'], ATTACHMENTS.programDocument.maxBytes);
  if (operation === 'prepare') {
    result = await writer.prepare({ revision: await readJson('record'), source,
      revisionKey: expected('revision-key'), title: expected('title'), attachments });
  } else {
    const { plan } = await readJson('record');
    const attachmentApprovals = {
      bundle: values['bundle-approval'], audioPreview: values['audio-preview-approval'],
      programDocument: values['program-document-approval'],
    };
    result = await writer.publish({ plan, source, approval: expected('approval'), attachments, attachmentApprovals });
  }
} else if (operation === 'inspect' || operation === 'remix') {
  const reader = new ScoreRepo(expected('service'));
  const include = [];
  if (values['include-bundle']) include.push('bundle');
  if (values['include-audio-preview']) include.push('audioPreview');
  if (values['include-program-document']) include.push('programDocument');
  const selected = values.composition ? await reader.selected(values.composition, { include }) :
    await reader.download(await readJson('reference'), { include });
  if (operation === 'remix') {
    const destination = expected('output');
    await saveRemix(destination, selected);
    if (values.title || selected.composition) {
      const page = await revisionPage(selected, values.title ?? selected.composition.title);
      await writeFile(resolve(destination, 'index.html'), page, { flag: 'wx' });
    }
  }
  result = { reference: selected.reference, record: selected.record };
} else {
  throw new Error('Choose prepare, publish, inspect, or remix');
}
console.log(JSON.stringify(result));
