import { recordCid, revisionReference, verifyEditableProgram, verifySource } from './score-repo.mjs';

function escape(value) {
  return String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;').replaceAll("'", '&#39;');
}

/** Produce a script-free page paired with the verified score.neu download. */
export async function revisionPage(result, title) {
  const reference = revisionReference(result.reference);
  verifySource(result.record, result.source);
  if (await recordCid(result.record) !== reference.cid) throw new Error('Revision page identity differs from its CID');
  await verifyEditableProgram(result.record, result.source, result.attachments);
  const semantic = result.record.semantic;
  const program = result.record.program || result.attachments?.programDocument ?
    '<p><a href="program.json" download>Download the editable program JSON</a></p>' : '';
  const media = result.attachments?.audioPreview ? '<p><a href="preview.wav">Play the checked audio preview</a></p>' : '';
  const bundle = result.attachments?.bundle ? '<p><a href="project.neume-bundle" download>Download the checked project bundle</a></p>' : '';
  const segments = (semantic?.realizations ?? []).map((segment) => {
    const roles = new Map(segment.roles.map((role) => [role.entity, role.name ?? role.role]));
    const rows = segment.outputs.map((origin) => `<tr><td>${escape(origin.kind)} ${origin.index}</td>` +
      `<td>${escape(origin.startTick ?? '—')}</td><td>${escape(roles.get(origin.entity) ?? origin.entity)}</td>` +
      `<td><code>${escape(origin.correspondence)}</code></td></tr>`).join('');
    return `<section><h2>${escape(segment.binding)} · ${segment.position + 1}</h2>` +
      `<p>${escape(segment.package)} · ${escape(segment.operation)}</p>` +
      (segment.structuralCycle ? `<p>Cycle ${escape(segment.structuralCycle.groups.join(' + '))}. ` +
        (segment.densitySectionCycles ? `Section lengths ${escape(segment.densitySectionCycles.join(', '))} cycles.` : '') + '</p>' : '') +
      `<details><summary>Output origins (${segment.outputs.length})</summary><table>` +
      '<thead><tr><th>Output</th><th>Tick in segment</th><th>Role</th><th>Correspondence</th></tr></thead>' +
      `<tbody>${rows}</tbody></table></details></section>`;
  }).join('');
  return '<!doctype html>\n<html lang="en"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width, initial-scale=1">' +
    '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; base-uri \'none\'">' +
    `<title>${escape(title)}</title></head><body><main><h1>${escape(title)}</h1>` +
    '<p><a href="score.neu" download>Download the exact score</a></p>' + program + media + bundle +
    `<dl><dt>Revision URI</dt><dd><code>${escape(reference.uri)}</code></dd>` +
    `<dt>Revision CID</dt><dd><code>${escape(reference.cid)}</code></dd>` +
    `<dt>Source SHA-256</dt><dd><code>${escape(result.record.sourceSha256)}</code></dd>` +
    `<dt>Source license</dt><dd>${escape(result.record.license)}</dd>` +
    (semantic ? `<dt>Tuning</dt><dd>${escape(semantic.tuning ?? '12-EDO')}</dd>` +
      `<dt>Transport cycle</dt><dd>${escape(semantic.transportCycle.groups.join(' + '))}</dd>` +
      `<dt>Named parameters</dt><dd>${escape(semantic.parameters.join(', ') || 'None')}</dd>` : '') +
    '</dl>' +
    `${segments}</main></body></html>\n`;
}
