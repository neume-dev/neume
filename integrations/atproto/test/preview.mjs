import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

export const cycleFlower = 'examples/book/cyclic-interlocking/cycle-flower.neu';
export const yaman = 'examples/book/hindustani/04-yaman-in-teental.neu';
export const root = fileURLToPath(new URL('../../../', import.meta.url));
export const fixtureComposition = 'at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222';
export const createdAt = '2026-11-29T12:00:00.000Z';

export function runTool(tool, args, { cwd = root } = {}) {
  const override = process.env[tool === 'neume-atproto' ? 'NEUME_ATPROTO_BIN' : 'NEUME_CLI_BIN'];
  return execFileSync(override ?? 'cargo', [...(override ? [] : ['run', '--quiet', '--locked', '--manifest-path', join(root, 'Cargo.toml'), '-p', tool, '--']), ...args],
    { cwd, encoding: 'utf8' });
}

export function draft(source, composition, { parentPath, remixPath, editable, programDocument } = {}) {
  return JSON.parse(runTool('neume-atproto', [
    editable || programDocument ? 'preview-program' : 'preview',
    source, '--composition', composition, '--license', 'MIT', '--created-at', createdAt,
    ...(parentPath ? ['--parent', parentPath] : []),
    ...(remixPath ? ['--remix-of', remixPath] : []),
    ...(programDocument ? ['--program-document', programDocument] : []),
  ]));
}
