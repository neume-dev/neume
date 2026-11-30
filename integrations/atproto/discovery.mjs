import { COMPOSITION, REVISION, recordAddress, recordCid } from './score-repo.mjs';

const MAX_ENTRIES = 10_000;
const DID = /^did:[a-z0-9]+:[a-zA-Z0-9._:%-]+$/u;

/** Small read model for a caller's verified, ordered repository feed. */
export class DiscoveryIndex {
  #records = new Map();
  #inactive = new Set();
  #cursor = 0;
  #updates = Promise.resolve();

  get cursor() { return this.#cursor; }

  /** Copy the checkpoint and its read model for local storage. */
  checkpoint() {
    return structuredClone({ cursor: this.#cursor, records: [...this.#records.values()], inactive: [...this.#inactive] });
  }

  /** Rebuild atomically from the feed's complete verified snapshot. */
  backfill(snapshot) {
    return this.#update(() => this.#backfill(snapshot));
  }

  async #backfill({ cursor, records, inactive = [] }) {
    if (!Number.isSafeInteger(cursor) || cursor < this.#cursor ||
        !Array.isArray(records) || records.length > MAX_ENTRIES ||
        !Array.isArray(inactive) || inactive.length > MAX_ENTRIES ||
        !inactive.every((did) => typeof did === 'string' && DID.test(did))) {
      throw new Error('Invalid discovery snapshot');
    }
    const next = new Map();
    for (const row of records) {
      if (next.has(row.uri)) throw new Error('Duplicate discovery record');
      next.set(row.uri, await checkedRow(row));
    }
    this.#records = next;
    this.#inactive = new Set(inactive);
    this.#cursor = cursor;
  }

  /** Consume one checkpointed event. Seed the cursor with backfill first. */
  apply(event) {
    return this.#update(() => this.#apply(event));
  }

  #update(operation) {
    const result = this.#updates.then(operation);
    this.#updates = result.catch(() => {});
    return result;
  }

  async #apply(event) {
    if (!Number.isSafeInteger(event.sequence) || event.sequence < 1) throw new Error('Invalid discovery sequence');
    if (event.sequence <= this.#cursor) return false;
    if (event.sequence !== this.#cursor + 1) throw new Error('Discovery sequence gap. Backfill before resuming');
    switch (event.action) {
      case 'put': {
        const row = await checkedRow(event.row);
        if (!this.#records.has(row.uri) && this.#records.size === MAX_ENTRIES) {
          throw new Error('Discovery index is full. Backfill a smaller scope');
        }
        this.#records.set(row.uri, row);
        break;
      }
      case 'delete':
        recordAddress(event.uri);
        this.#records.delete(event.uri);
        break;
      case 'deactivate':
        if (typeof event.did !== 'string' || !DID.test(event.did)) throw new Error('Invalid deactivated DID');
        if (!this.#inactive.has(event.did) && this.#inactive.size === MAX_ENTRIES) {
          throw new Error('Discovery index is full. Backfill a smaller scope');
        }
        this.#inactive.add(event.did);
        for (const uri of this.#records.keys()) {
          if (recordAddress(uri).repo === event.did) this.#records.delete(uri);
        }
        break;
      case 'advance':
        break;
      default:
        throw new Error('Unknown discovery action');
    }
    this.#cursor = event.sequence;
    return true;
  }

  /** Browse verified current compositions with caller-supplied exclusions. */
  list({ author, tuning, package: packageId, cycleGroups, remixedFrom, blockedDids = [], limit = 50 } = {}) {
    if (!Number.isSafeInteger(limit) || limit < 1 || limit > 100) throw new Error('Discovery limit must be 1–100');
    const blocked = new Set([...this.#inactive, ...blockedDids]);
    const result = [];
    for (const [uri, { value: composition }] of this.#records) {
      if (composition.$type !== COMPOSITION) continue;
      const { repo } = recordAddress(uri, COMPOSITION);
      if (blocked.has(repo) || (author !== undefined && repo !== author)) continue;
      const record = this.#records.get(composition.selected.uri);
      if (!record || record.cid !== composition.selected.cid || record.value.composition !== uri ||
          blocked.has(recordAddress(composition.selected.uri, REVISION).repo)) continue;
      const revision = record.value;
      const { semantic } = revision;
      if (tuning !== undefined && semantic?.tuning !== tuning) continue;
      if (packageId !== undefined && !semantic?.realizations.some((realization) => realization.package === packageId)) continue;
      if (cycleGroups !== undefined) {
        if (!semantic) continue;
        const cycles = semantic.realizations.map(({ structuralCycle }) => structuralCycle).filter(Boolean);
        if (cycles.length === 0) cycles.push(semantic.transportCycle);
        if (!cycles.some(({ groups }) => groups.length === cycleGroups.length &&
            groups.every((group, index) => group === cycleGroups[index]))) continue;
      }
      if (remixedFrom !== undefined && (revision.remixOf?.uri !== remixedFrom.uri ||
          revision.remixOf?.cid !== remixedFrom.cid)) continue;
      result.push({ uri, author: repo, title: composition.title, selected: composition.selected, createdAt: revision.createdAt });
    }
    result.sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt) || left.uri.localeCompare(right.uri));
    return structuredClone(result.slice(0, limit));
  }
}

async function checkedRow(row) {
  const address = recordAddress(row.uri);
  const snapshot = structuredClone(row);
  if (snapshot.value?.$type !== address.collection || await recordCid(snapshot.value) !== snapshot.cid) {
    throw new Error('Discovery record identity differs from its verified CID');
  }
  return snapshot;
}
