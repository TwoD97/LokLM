import { EnrollmentError, enrollBytes, sha256 } from '../note-identity/identity.mjs';
import { boundedString, noteRevision, refuse } from './mapper.mjs';
import { STATE_LIMITS } from './state.mjs';

const PROBE_ID = '00000000-0000-4000-8000-000000000000';
export const INVENTORY_BYTES = 64 * 1024 * 1024;

/** Read-only, bounded current-view inventory; no generated probe bytes are ever stored. */
export async function inventoryIdentities({ rawDatabase: raw, mapper, headerValidator, isActive, inspectReviewPath }) {
  function active() { if (isActive() !== true) refuse('owner_retired'); }
  active();
  const databaseId = boundedString(await raw.id());
  const snapshot = await raw.allDocs({ include_docs: false, update_seq: true, limit: STATE_LIMITS.baseline + 1 });
  if (!snapshot || !Number.isSafeInteger(snapshot.update_seq) || snapshot.update_seq < 0 || !Array.isArray(snapshot.rows) || snapshot.rows.length !== snapshot.total_rows || snapshot.rows.length > STATE_LIMITS.baseline) refuse('inventory_incomplete');
  const ids = new Set(), identities = new Map(), paths = new Map();
  let bytes = 0, missing = 0, excluded = 0;
  for (const row of snapshot.rows) {
    active();
    const id = boundedString(row.id), revision = noteRevision(row.value?.rev);
    if (ids.has(id) || row.key !== id || row.error || row.value?.deleted) refuse('inventory_incomplete');
    ids.add(id);
    const proposal = await mapper.inspectChange({ id, changes: [{ rev: revision }] });
    if (!proposal) { excluded++; continue; } // Known non-note upstream records only.
    if (proposal.review) {
      const detail = inspectReviewPath ? await inspectReviewPath(proposal.review) : { path: null, excluded: proposal.review.reason === 'not_target' };
      if (detail.excluded === true) { excluded++; continue; }
      const error = new EnrollmentError('inventory_note_requires_review');
      error.inventoryReview = { id, revision, path: detail.path, reason: proposal.review.reason };
      throw error;
    }
    const source = await mapper.readRevision(proposal.path, revision);
    bytes += source.bytes.length;
    if (bytes > INVENTORY_BYTES) refuse('inventory_capacity');
    if (source.deleted || source.conflicts.length || sha256(source.bytes) !== proposal.sha256) refuse('inventory_changed');
    let inspection;
    try { inspection = enrollBytes(source.bytes, PROBE_ID, null, headerValidator); }
    catch (cause) {
      const error = new EnrollmentError('inventory_note_requires_review');
      error.inventoryReview = { id, revision, path: proposal.path, reason: /^[a-z_]{1,64}$/.test(cause?.code ?? '') ? cause.code : 'unsupported_note_identity' };
      throw error;
    }
    if (inspection.changed) { missing++; continue; }
    const receipt = Object.freeze({ ...proposal, identity: inspection.identity });
    if (identities.has(receipt.identity) || paths.has(receipt.path)) {
      const error = new EnrollmentError('duplicate_vault_identity');
      error.inventoryReview = { id, revision, path: receipt.path, reason: 'duplicate_vault_identity' };
      throw error;
    }
    identities.set(receipt.identity, receipt); paths.set(receipt.path, receipt);
  }
  active();
  const latest = await raw.info();
  if (latest.update_seq !== snapshot.update_seq || await raw.id() !== databaseId) refuse('inventory_changed');
  active();
  return Object.freeze({ databaseId, sequence: snapshot.update_seq,
    counts: Object.freeze({ documents: ids.size, identities: identities.size, missing, excluded, bytes }),
    knownIdentity: path => paths.get(path)?.identity ?? null,
    identityOwner: identity => identities.get(identity)?.path ?? null });
}

/** Durable ownership wins during positive-tombstone rename transfer. */
export function inventoryIdentityView(state, currentInventory) {
  return {
    async knownIdentity(path) { return await state.knownIdentity(path) ?? currentInventory().knownIdentity(path); },
    async identityOwner(identity) { return await state.identityOwner(identity) ?? currentInventory().identityOwner(identity); },
  };
}
