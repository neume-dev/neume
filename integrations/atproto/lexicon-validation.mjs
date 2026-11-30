import { cidForLex } from '@atproto/lex-cbor';
import { LexiconIterableIndexer, LexiconSchemaBuilder, lexiconDocumentSchema } from '@atproto/lex-document';
import { jsonToLex } from '@atproto/lex-json';

export function validateJson(value, depth = 0, maxDepth = 32) {
  if (depth > maxDepth) throw new Error('Record nesting exceeds the preview limit');
  if (typeof value === 'number') {
    if (!Number.isSafeInteger(value)) throw new Error('Record numbers must be exactly representable integers');
  } else if (Array.isArray(value)) {
    for (const item of value) validateJson(item, depth + 1, maxDepth);
  } else if (value && typeof value === 'object') {
    if (Object.getPrototypeOf(value) !== Object.prototype && Object.getPrototypeOf(value) !== null) {
      throw new Error('Expected a plain JSON object');
    }
    for (const [key, item] of Object.entries(value)) {
      if (['__proto__', 'prototype', 'constructor'].includes(key)) throw new Error('Unsafe JSON object key');
      validateJson(item, depth + 1, maxDepth);
    }
  } else if (value !== null && typeof value !== 'string' && typeof value !== 'boolean') {
    throw new Error('Expected an AT Protocol JSON value');
  }
}

export function lexValue(value) {
  return jsonToLex(value, { strict: true });
}

export async function canonicalCid(value) {
  validateJson(value);
  return (await cidForLex(lexValue(value))).toString();
}

// Lexicon defaults an external reference without a fragment to #main.
// The pinned schema builder expects the full reference spelling.
function withMain(ref) {
  return ref.includes('#') ? ref : `${ref}#main`;
}

function normalizeReferences(value) {
  if (Array.isArray(value)) return value.map(normalizeReferences);
  if (value === null || typeof value !== 'object') return value;
  const entries = Object.entries(value).map(([key, field]) => {
    if (key === 'ref' && typeof field === 'string') return [key, withMain(field)];
    if (key === 'refs' && Array.isArray(field)) return [key, field.map(withMain)];
    return [key, normalizeReferences(field)];
  });
  return Object.fromEntries(entries);
}

export function schemaIndex(documents) {
  return new LexiconIterableIndexer(documents.map((document) => {
    validateJson(document);
    lexiconDocumentSchema.check(document);
    return normalizeReferences(document);
  }));
}

export { LexiconSchemaBuilder };
