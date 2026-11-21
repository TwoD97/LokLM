import { createHash } from 'node:crypto';
import { boundedString, notePath, noteRevision, refuse } from './mapper.mjs';

export const STATE_ID = '_local/loklm-note-owner-v1';
export const STATE_LIMITS = Object.freeze({ baseline: 100000, pending: 64, reviews: 256, identities: 100000, bytes: 16 * 1024 * 1024, page: 32, historicalBatch: 16 });
const leases = new WeakSet();
const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const clone = value => structuredClone(value);
export const reviewDigest = value => hash(value);
function keys(value, required, optional = []) {
  if (!value || typeof value !== 'object' || Array.isArray(value) || required.some(k => !Object.hasOwn(value, k)) || Object.keys(value).some(k => !required.includes(k) && !optional.includes(k))) refuse('invalid_owner_state');
}
function seq(value) { if (!Number.isSafeInteger(value) || value < 0) refuse('invalid_sequence'); return value; }
function digest(value) { if (typeof value !== 'string' || !/^[a-f0-9]{64}$/.test(value)) refuse('invalid_digest'); return value; }
function uuid(value) { if (typeof value !== 'string' || !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(value)) refuse('invalid_identity'); return value; }
function rows(value, limit) { if (!Array.isArray(value) || value.length > limit) refuse('owner_state_capacity'); }
function baseRow(row) { keys(row, ['id', 'revision']); boundedString(row.id); noteRevision(row.revision); }
export function proposal(row) {
  keys(row, ['id', 'path', 'revision', 'sha256']); boundedString(row.id); notePath(row.path); noteRevision(row.revision); digest(row.sha256);
  return row;
}
function intent(row) { keys(row, ['identity', 'plannedSha256']); uuid(row.identity); digest(row.plannedSha256); }
function pending(row) {
  keys(row, ['proposal', 'origin', 'status'], ['intent', 'reason', 'transfer', 'mirror']); proposal(row.proposal);
  if (!['historical', 'arrival', 'reviewed'].includes(row.origin) || !['queued', 'intent', 'uncertain', 'blocked', 'transfer', 'mirror'].includes(row.status)) refuse('invalid_owner_state');
  if (row.intent !== undefined) intent(row.intent);
  if (['intent', 'uncertain'].includes(row.status) && !row.intent) refuse('invalid_owner_state');
  if (row.reason !== undefined && (typeof row.reason !== 'string' || !/^[a-z_]{1,64}$/.test(row.reason))) refuse('invalid_owner_state');
  if (row.transfer !== undefined) {
    keys(row.transfer, ['oldId', 'oldPath', 'oldRevision', 'newRevision']); boundedString(row.transfer.oldId); notePath(row.transfer.oldPath); noteRevision(row.transfer.oldRevision); noteRevision(row.transfer.newRevision);
    if (!row.intent) refuse('invalid_owner_state');
  }
  if (row.status === 'transfer' && !row.transfer) refuse('invalid_owner_state');
  if (row.mirror !== undefined) {
    acknowledgement(row.mirror);
    if (!row.intent || row.mirror.id !== row.proposal.id || row.mirror.path !== row.proposal.path || row.mirror.identity !== row.intent.identity || row.mirror.sha256 !== row.intent.plannedSha256) refuse('invalid_owner_state');
  }
  if (row.status === 'mirror' && !row.mirror) refuse('invalid_owner_state');
}
function review(row) {
  keys(row, ['id', 'revision', 'reason', 'disposition'], ['proposal', 'intent']); boundedString(row.id); noteRevision(row.revision);
  if (typeof row.reason !== 'string' || !/^[a-z_]{1,64}$/.test(row.reason) || !['excluded', 'dismissed', 'retried'].includes(row.disposition)) refuse('invalid_owner_state');
  if (row.proposal !== undefined) proposal(row.proposal);
  if (row.intent !== undefined) intent(row.intent);
}
function acknowledgement(row) {
  keys(row, ['id', 'path', 'identity', 'revision', 'sha256']); boundedString(row.id); notePath(row.path); uuid(row.identity); noteRevision(row.revision); digest(row.sha256);
}
export function validateState(state) {
  keys(state, ['_id', 'version', 'authorityId', 'databaseId', 'activationDigest', 'futureArrivals', 'baseline', 'checkpoint', 'pending', 'reviews', 'identities', 'retiredOwners'], ['_rev', 'deployment']);
  if (state._id !== STATE_ID || state.version !== 1 || typeof state.futureArrivals !== 'boolean') refuse('invalid_owner_state');
  if (state._rev !== undefined && !/^0-[1-9][0-9]{0,15}$/.test(state._rev)) refuse('invalid_owner_state');
  uuid(state.authorityId); boundedString(state.databaseId); digest(state.activationDigest);
  if (state.deployment !== undefined) { keys(state.deployment, ['vaultRoot']); boundedString(state.deployment.vaultRoot); }
  keys(state.baseline, ['sequence', 'documents']); seq(state.baseline.sequence); seq(state.checkpoint);
  if (state.activationDigest !== hash({ authorityId: state.authorityId, databaseId: state.databaseId, futureArrivals: state.futureArrivals, baseline: state.baseline })) refuse('activation_state_changed');
  if (state.checkpoint < state.baseline.sequence) refuse('invalid_owner_state');
  rows(state.baseline.documents, STATE_LIMITS.baseline); rows(state.pending, STATE_LIMITS.pending); rows(state.reviews, STATE_LIMITS.reviews); rows(state.identities, STATE_LIMITS.identities);
  rows(state.retiredOwners, STATE_LIMITS.identities); state.retiredOwners.forEach(acknowledgement);
  state.baseline.documents.forEach(baseRow); state.pending.forEach(pending); state.identities.forEach(acknowledgement);
  state.reviews.forEach(review);
  for (const list of [state.baseline.documents, state.pending.map(p => p.proposal), state.identities]) {
    if (new Set(list.map(row => row.id)).size !== list.length) refuse('duplicate_owner_record');
  }
  if (new Set(state.identities.map(row => row.identity)).size !== state.identities.length || new Set(state.identities.map(row => row.path)).size !== state.identities.length) refuse('duplicate_owner_record');
  if (Buffer.byteLength(JSON.stringify(state)) > STATE_LIMITS.bytes) refuse('owner_state_capacity');
  return state;
}

function historicalReview(state, proposed) {
  rows(proposed, STATE_LIMITS.historicalBatch);
  if (!proposed.length) refuse('historical_batch_empty');
  proposed.forEach(proposal);
  if (new Set(proposed.map(p => p.id)).size !== proposed.length || new Set(proposed.map(p => p.path)).size !== proposed.length) refuse('duplicate_historical_selection');
  const baseline = new Set(state.baseline.documents.map(row => row.id));
  for (const item of proposed) {
    if (!baseline.has(item.id)) refuse('not_historical');
    if (state.pending.some(row => row.proposal.id === item.id) || state.identities.some(row => row.id === item.id)
        || state.reviews.some(row => row.id === item.id) || state.retiredOwners.some(row => row.id === item.id)) refuse('historical_note_already_managed');
  }
  if (state.pending.length + proposed.length > STATE_LIMITS.pending) refuse('owner_state_capacity');
  const review = { version: 1, purpose: 'enroll_selected_historical_notes', authorityId: state.authorityId,
    databaseId: state.databaseId, activationDigest: state.activationDigest,
    deployment: clone(state.deployment ?? null), proposals: clone(proposed) };
  return { ...review, consentDigest: hash(review) };
}

/** One bounded allDocs view: no paginated moving baseline, no note contents. */
export async function previewActivation(raw, authorityId, futureArrivals) {
  uuid(authorityId);
  if (typeof futureArrivals !== 'boolean') refuse('invalid_policy');
  const databaseId = boundedString(await raw.id());
  const result = await raw.allDocs({ include_docs: false, update_seq: true, limit: STATE_LIMITS.baseline + 1 });
  if (!result || !Number.isSafeInteger(result.total_rows) || result.total_rows < 0 || result.total_rows > STATE_LIMITS.baseline || !Array.isArray(result.rows) || result.rows.length !== result.total_rows) refuse('baseline_incomplete');
  const sequence = seq(result.update_seq);
  const documents = result.rows.map(row => {
    const item = { id: boundedString(row.id), revision: noteRevision(row.value?.rev) };
    if (row.error || row.value?.deleted || row.key !== row.id) refuse('baseline_incomplete');
    return item;
  });
  if (new Set(documents.map(d => d.id)).size !== documents.length) refuse('baseline_incomplete');
  if (await raw.id() !== databaseId) refuse('database_changed');
  const preview = { authorityId, databaseId, futureArrivals, baseline: { sequence, documents } };
  if (Buffer.byteLength(JSON.stringify(preview)) > STATE_LIMITS.bytes) refuse('owner_state_capacity');
  return Object.freeze({ ...preview, digest: hash(preview) });
}

/** Existing raw owner's _local get/put only. Never forced and never another database. */
export class OwnerState {
  #raw; #state; #tail = Promise.resolve(); #faulted = false; #closed = false;
  constructor(raw, state) { this.#raw = raw; this.#state = validateState(state); }
  static async activate(raw, { preview, consentDigest, historicalApprovals = [], historicalConsentDigest, enabled, deployment }) {
    if (enabled !== true) refuse('enrollment_disabled');
    if (!preview || consentDigest !== preview.digest || hash({ authorityId: preview.authorityId, databaseId: preview.databaseId, futureArrivals: preview.futureArrivals, baseline: preview.baseline }) !== preview.digest) refuse('consent_mismatch');
    rows(historicalApprovals, STATE_LIMITS.pending);
    if (historicalApprovals.length && historicalConsentDigest !== hash(historicalApprovals)) refuse('historical_consent_mismatch');
    const baseline = new Map(preview.baseline.documents.map(row => [row.id, row.revision]));
    historicalApprovals.forEach(row => { proposal(row); if (baseline.get(row.id) !== row.revision) refuse('historical_approval_mismatch'); });
    if (leases.has(raw)) refuse('duplicate_local_owner');
    if (await raw.id() !== preview.databaseId) refuse('database_changed');
    try { await raw.get(STATE_ID); refuse('owner_state_exists'); }
    catch (error) { if (error?.status !== 404) throw error; }
    const state = validateState({ _id: STATE_ID, version: 1, authorityId: preview.authorityId, databaseId: preview.databaseId, activationDigest: preview.digest, futureArrivals: preview.futureArrivals, baseline: clone(preview.baseline), checkpoint: preview.baseline.sequence, pending: historicalApprovals.map(p => ({ proposal: clone(p), origin: 'historical', status: 'queued' })), reviews: [], identities: [], retiredOwners: [] });
    if (deployment !== undefined) { state.deployment = clone(deployment); validateState(state); }
    const result = await raw.put(clone(state));
    if (result?.ok !== true || result.id !== STATE_ID) refuse('owner_state_write_unconfirmed', true);
    state._rev = result.rev;
    validateState(state);
    return OwnerState.open(raw, { authorityId: state.authorityId, enabled: true });
  }
  static async open(raw, { authorityId, enabled }) {
    if (enabled !== true) refuse('enrollment_disabled');
    uuid(authorityId);
    if (leases.has(raw)) refuse('duplicate_local_owner');
    // Reserve before the first await, preventing two opens on the same owned handle.
    leases.add(raw);
    try {
      const databaseId = boundedString(await raw.id());
      const state = validateState(await raw.get(STATE_ID));
      if (!state._rev) refuse('invalid_owner_state');
      if (state.authorityId !== authorityId || state.databaseId !== databaseId) refuse('owner_binding_mismatch');
      return new OwnerState(raw, clone(state));
    } catch (error) { leases.delete(raw); throw error; }
  }
  get snapshot() { return clone(this.#state); }
  previewHistorical(proposed) {
    if (this.#closed || this.#faulted) refuse('owner_state_retired');
    return historicalReview(this.#state, proposed);
  }
  async enqueueHistorical(proposed, consentDigest, isCurrent) {
    if (typeof isCurrent !== 'function') refuse('invalid_owner_services');
    const selected = clone(proposed);
    return this.#mutate(state => {
      // Recheck after #mutate's awaited physical database identity read, directly
      // before the atomic state write. Dispatched writes still require draining.
      if (isCurrent() !== true) refuse('owner_retired');
      const review = historicalReview(state, selected);
      if (review.consentDigest !== consentDigest) refuse('historical_consent_mismatch');
      state.pending.push(...selected.map(p => ({ proposal: clone(p), origin: 'historical', status: 'queued' })));
    });
  }
  get diagnostics() {
    const counts = {};
    for (const row of this.#state.pending) counts[row.status] = (counts[row.status] ?? 0) + 1;
    const reasons = {};
    for (const row of [...this.#state.pending, ...this.#state.reviews]) if (row.reason) reasons[row.reason] = (reasons[row.reason] ?? 0) + 1;
    return { scope: 'database_enrollment_only', filesystemVerified: false, replicationVerified: false, vaultUniquenessVerified: false, checkpoint: this.#state.checkpoint, pending: this.#state.pending.length, reviews: this.#state.reviews.length, counts, reasons, faulted: this.#faulted, closed: this.#closed, pendingCapacity: STATE_LIMITS.pending, reviewCapacity: STATE_LIMITS.reviews };
  }
  async #mutate(change) {
    const task = this.#tail.then(async () => {
      if (this.#closed || this.#faulted) refuse('owner_state_retired');
      if (await this.#raw.id() !== this.#state.databaseId) { this.#faulted = true; refuse('database_changed'); }
      const next = clone(this.#state);
      const output = change(next);
      validateState(next);
      let result;
      try { result = await this.#raw.put(next); }
      catch { this.#faulted = true; refuse('owner_state_write_unconfirmed', true); }
      if (result?.ok !== true || result.id !== STATE_ID || typeof result.rev !== 'string') { this.#faulted = true; refuse('owner_state_write_unconfirmed', true); }
      next._rev = result.rev;
      try { validateState(next); } catch { this.#faulted = true; refuse('owner_state_write_unconfirmed', true); }
      this.#state = next;
      return output;
    });
    this.#tail = task.catch(() => {});
    return task;
  }
  async persistPage({ from, through, arrivals, reviews = [] }) {
    seq(from); seq(through); rows(arrivals, STATE_LIMITS.page); arrivals.forEach(proposal);
    rows(reviews, STATE_LIMITS.page); reviews.forEach(review);
    return this.#mutate(state => {
      if (state.checkpoint !== from || through < from) refuse('checkpoint_changed');
      const historical = new Set(state.baseline.documents.map(row => row.id));
      for (const p of arrivals) {
        if (historical.has(p.id) || !state.futureArrivals) refuse('arrival_not_authorized');
        if (state.identities.some(row => row.id === p.id)) continue;
        const old = state.pending.find(row => row.proposal.id === p.id);
        if (old) {
          // Never change an intent/uncertain/approved request beneath recovery or consent.
          if (old.proposal.revision !== p.revision || old.proposal.sha256 !== p.sha256) {
            if (old.origin !== 'arrival' || old.status !== 'queued') refuse('pending_revision_changed');
            old.proposal = clone(p);
          }
        } else state.pending.push({ proposal: clone(p), origin: 'arrival', status: 'queued' });
      }
      for (const item of reviews) if (!state.reviews.some(old => old.id === item.id && old.revision === item.revision && old.reason === item.reason)) state.reviews.push(clone(item));
      // Queue and checkpoint become durable in the same _local MVCC write.
      state.checkpoint = through;
    });
  }
  async recordIntent(id, planned) {
    intent(planned);
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row || row.status !== 'queued') refuse('intent_not_admitted');
      row.intent = clone(planned); row.status = 'intent';
    });
  }
  async block(id, reason, uncertain = false) {
    if (typeof reason !== 'string' || !/^[a-z_]{1,64}$/.test(reason)) refuse('invalid_diagnostic');
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row) refuse('unknown_pending');
      if (uncertain && !row.intent) refuse('missing_intent');
      row.status = uncertain ? 'uncertain' : 'blocked'; row.reason = reason;
    });
  }
  async acknowledge(id, result) {
    acknowledgement(result);
    if (result.id !== id) refuse('wrong_document');
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row?.intent || !['intent', 'uncertain', 'mirror'].includes(row.status) || row.proposal.path !== result.path || row.intent.identity !== result.identity || row.intent.plannedSha256 !== result.sha256 || (row.mirror && hash(row.mirror) !== hash(result))) refuse('acknowledgement_mismatch');
      const old = state.identities.find(i => i.id === id);
      if (old && (old.identity !== result.identity || old.path !== result.path)) refuse('identity_changed');
      if (!old) state.identities.push(clone(result));
      state.pending = state.pending.filter(p => p.proposal.id !== id);
    });
  }
  async markMirror(id, result) {
    acknowledgement(result);
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row?.intent || !['intent', 'uncertain'].includes(row.status) || result.id !== id || result.path !== row.proposal.path || result.identity !== row.intent.identity || result.sha256 !== row.intent.plannedSha256) refuse('acknowledgement_mismatch');
      row.status = 'mirror'; row.mirror = clone(result); delete row.reason;
    });
  }
  async mirrorUnconfirmed(id) {
    const current = this.#state.pending.find(p => p.proposal.id === id);
    if (current && ['mirror', 'transfer'].includes(current.status) && current.reason === 'mirror_unconfirmed') return;
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row || !['mirror', 'transfer'].includes(row.status)) refuse('missing_mirror_intent');
      row.reason = 'mirror_unconfirmed';
    });
  }
  async beginTransfer(id, result, oldOwner, oldRevision) {
    acknowledgement(result); acknowledgement(oldOwner); noteRevision(oldRevision);
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      const index = state.identities.findIndex(i => i.id === oldOwner.id);
      if (!row?.intent || row.status !== 'intent' || result.id !== id || row.proposal.path !== result.path || row.intent.identity !== result.identity || row.intent.plannedSha256 !== result.sha256 || index < 0 || hash(state.identities[index]) !== hash(oldOwner) || oldOwner.identity !== result.identity || oldOwner.path === result.path) refuse('transfer_mismatch');
      row.status = 'transfer';
      row.transfer = { oldId: oldOwner.id, oldPath: oldOwner.path, oldRevision, newRevision: result.revision };
      state.retiredOwners = state.retiredOwners.filter(old => old.id !== result.id && old.id !== oldOwner.id);
      state.retiredOwners.push({ ...clone(oldOwner), revision: oldRevision });
      state.identities[index] = clone(result);
    });
  }
  async confirmTransfer(id) {
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (row?.status !== 'transfer' || !row.transfer) refuse('transfer_mismatch');
      state.pending = state.pending.filter(p => p.proposal.id !== id);
    });
  }
  async dismissPending(id, expectedDigest) {
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row || !['blocked', 'uncertain', 'intent', 'transfer', 'mirror'].includes(row.status) || hash(row) !== expectedDigest) refuse('review_changed');
      const record = { id, revision: row.proposal.revision, reason: 'operator_dismissed', disposition: 'dismissed', proposal: clone(row.proposal) };
      if (row.intent) record.intent = clone(row.intent);
      state.reviews.push(record); state.pending = state.pending.filter(p => p.proposal.id !== id);
    });
  }
  async retryPending(id, expectedDigest, freshProposal, consentDigest) {
    proposal(freshProposal);
    if (freshProposal.id !== id || hash(freshProposal) !== consentDigest) refuse('retry_consent_mismatch');
    return this.#mutate(state => {
      const row = state.pending.find(p => p.proposal.id === id);
      if (!row || !['blocked', 'uncertain', 'intent'].includes(row.status) || row.transfer || hash(row) !== expectedDigest) refuse('review_changed');
      const record = { id, revision: row.proposal.revision, reason: 'operator_retried', disposition: 'retried', proposal: clone(row.proposal) };
      if (row.intent) record.intent = clone(row.intent);
      state.reviews.push(record);
      Object.keys(row).forEach(key => delete row[key]);
      Object.assign(row, { proposal: clone(freshProposal), origin: 'reviewed', status: 'queued' });
    });
  }
  async clearReview(id, revision, expectedDigest) {
    return this.#mutate(state => {
      const index = state.reviews.findIndex(row => row.id === id && row.revision === revision && hash(row) === expectedDigest);
      if (index < 0) refuse('review_changed');
      state.reviews.splice(index, 1);
    });
  }
  async knownIdentity(path) { if (this.#closed || this.#faulted) refuse('owner_state_retired'); notePath(path); return this.#state.identities.find(row => row.path === path)?.identity ?? null; }
  async identityOwner(identity) { if (this.#closed || this.#faulted) refuse('owner_state_retired'); uuid(identity); return this.#state.identities.find(row => row.identity === identity)?.path ?? null; }
  async close() { this.#closed = true; await this.#tail; leases.delete(this.#raw); }
}
