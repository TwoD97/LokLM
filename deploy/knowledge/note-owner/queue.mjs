import { randomUUID } from 'node:crypto';
import { enrollBytes, enrollNote, sha256 } from '../note-identity/identity.mjs';
import { noteRevision, boundedString, refuse } from './mapper.mjs';
import { STATE_LIMITS, reviewDigest } from './state.mjs';

const runners = new WeakSet();
/** Explicitly pumped finite changes pages; lifecycle scheduling belongs to the future CLI patch. */
export class EnrollmentQueue {
  #raw; #state; #mapper; #validator; #uuid; #mirror; #recoveryIndex = 0; #closed = false; #tail = Promise.resolve(); #feed = null;
  constructor({ rawDatabase, state, mapper, headerValidator, uuid = randomUUID, mirror = null }) {
    if (typeof headerValidator !== 'function' || typeof rawDatabase?.changes !== 'function' || typeof mapper?.inspectChange !== 'function' || runners.has(state)) refuse('invalid_queue_owner');
    runners.add(state);
    this.#raw = rawDatabase; this.#state = state; this.#mapper = mapper; this.#validator = headerValidator; this.#uuid = uuid;
    if (mirror !== null && typeof mirror !== 'function') refuse('invalid_mirror');
    this.#mirror = mirror;
  }
  #serial(operation) {
    const task = this.#tail.then(async () => { if (this.#closed) refuse('queue_retired'); return operation(); });
    this.#tail = task.catch(() => {});
    return task;
  }
  pumpPage() {
    return this.#serial(async () => {
      const state = this.#state.snapshot;
      const feed = this.#raw.changes({ since: state.checkpoint, limit: STATE_LIMITS.page, live: false, style: 'main_only', include_docs: false, return_docs: true });
      if (!feed || typeof feed.then !== 'function' || typeof feed.cancel !== 'function') refuse('invalid_changes_feed');
      this.#feed = feed;
      let page;
      try { page = await feed; } finally { this.#feed = null; }
      if (this.#closed) refuse('queue_retired');
      if (!page || !Array.isArray(page.results) || page.results.length > STATE_LIMITS.page || !Number.isSafeInteger(page.last_seq) || page.last_seq < state.checkpoint) refuse('invalid_changes_page');
      const baseline = new Set(state.baseline.documents.map(row => row.id));
      const known = new Set(state.identities.map(row => row.id));
      const dismissed = new Set(state.reviews.filter(row => row.disposition === 'dismissed').map(row => row.id));
      const retired = new Set(state.retiredOwners.map(row => row.id));
      const pending = new Map(state.pending.map(row => [row.proposal.id, row]));
      const arrivals = [];
      const reviews = [];
      let sequence = state.checkpoint;
      for (const change of page.results) {
        if (!Number.isSafeInteger(change.seq) || change.seq <= sequence || change.seq > page.last_seq) refuse('invalid_changes_sequence');
        sequence = change.seq;
        const id = boundedString(change.id);
        if (!Array.isArray(change.changes) || change.changes.length !== 1) refuse('ambiguous_change');
        noteRevision(change.changes[0]?.rev);
        if (retired.has(id) && change.deleted !== true) {
          reviews.push({ id, revision: change.changes[0].rev, reason: 'retired_owner_changed', disposition: 'excluded' });
          continue;
        }
        const work = pending.get(id);
        if (work && (work.status !== 'queued' || work.origin !== 'arrival')) {
          const expected = work.mirror?.revision ?? work.transfer?.newRevision ?? work.proposal.revision;
          if (change.changes[0].rev !== expected || change.deleted === true) reviews.push({ id, revision: change.changes[0].rev, reason: 'pending_document_changed', disposition: 'excluded' });
          // Existing durable work/review owns this document; never replace an intent.
          continue;
        }
        if (baseline.has(id) || known.has(id) || dismissed.has(id) || !state.futureArrivals) continue;
        const arrival = await this.#mapper.inspectChange(change);
        if (this.#closed) refuse('queue_retired');
        if (arrival?.review) reviews.push(arrival.review);
        else if (arrival) arrivals.push(arrival);
      }
      // No checkpoint is acknowledged when inspection, capacity or state CAS fails.
      await this.#state.persistPage({ from: state.checkpoint, through: page.last_seq, arrivals, reviews });
      return { inspected: page.results.length, queued: arrivals.length, reviewed: reviews.length, checkpoint: page.last_seq };
    });
  }
  runOne() {
    return this.#serial(async () => {
      const work = this.#state.snapshot.pending.find(row => row.status === 'queued');
      if (!work) return { outcome: 'idle' };
      const p = work.proposal;
      let planned;
      try {
        const source = await this.#mapper.readRevision(p.path, p.revision);
        const head = await this.#mapper.readHead(p.path);
        if (source.deleted || source.conflicts.length || head.deleted || head.conflicts.length || head.revision !== p.revision || sha256(source.bytes) !== p.sha256) refuse('proposal_changed');
        const transformed = enrollBytes(source.bytes, this.#uuid(), await this.#mapper.knownIdentity(p.path), this.#validator);
        planned = { identity: transformed.identity, plannedSha256: sha256(transformed.bytes) };
      } catch {
        await this.#state.block(p.id, 'proposal_not_admitted');
        return { outcome: 'blocked' };
      }
      if (this.#closed) refuse('queue_retired');
      await this.#state.recordIntent(p.id, planned);
      // After intent durability, retirement leaves an intent for read-only recovery, not resend.
      if (this.#closed) refuse('queue_retired');
      const previousOwner = this.#state.snapshot.identities.find(row => row.identity === planned.identity && row.path !== p.path);
      if (previousOwner) return this.#transfer(p, planned, previousOwner);
      let result;
      try {
        result = await enrollNote({ path: p.path, expectedRevision: p.revision, expectedSha256: p.sha256 }, this.#mapper, { enabled: true, uuid: () => planned.identity, headerValidator: this.#validator });
      } catch (error) {
        await this.#state.block(p.id, error?.writeMayHaveSucceeded === true ? 'write_or_readback_unconfirmed' : 'enrollment_not_completed', error?.writeMayHaveSucceeded === true);
        return { outcome: error?.writeMayHaveSucceeded === true ? 'uncertain' : 'blocked' };
      }
      // A failed acknowledgement is deliberately not caught/retried; durable intent survives.
      const receipt = { id: p.id, path: p.path, identity: result.identity, revision: result.revision, sha256: result.enrolledSha256 };
      if (!await this.#finish(receipt, true)) return { outcome: 'mirror_pending' };
      return { outcome: result.outcome };
    });
  }
  recoverOne() {
    return this.#serial(async () => {
      const candidates = this.#state.snapshot.pending.filter(row => ['mirror', 'transfer', 'intent', 'uncertain'].includes(row.status));
      const work = candidates.length ? candidates[this.#recoveryIndex++ % candidates.length] : null;
      if (!work) return { outcome: 'idle' };
      if (work.status === 'mirror') return { outcome: await this.#confirmMirror(work.mirror, false) ? 'mirror_confirmed' : 'mirror_pending' };
      if (work.status === 'transfer') return this.#verifyTransfer(work);
      const p = work.proposal;
      let acknowledgement;
      try {
        const head = await this.#mapper.readHead(p.path);
        if (head.deleted || head.conflicts.length) refuse('recovery_conflicted');
        const source = await this.#mapper.readRevision(p.path, head.revision);
        if (source.deleted || source.conflicts.length || sha256(source.bytes) !== work.intent.plannedSha256) refuse('recovery_not_matching');
        const inspected = enrollBytes(source.bytes, work.intent.identity, work.intent.identity, this.#validator);
        if (inspected.changed || inspected.identity !== work.intent.identity) refuse('recovery_not_matching');
        const latest = await this.#mapper.readHead(p.path);
        if (latest.revision !== head.revision || latest.deleted || latest.conflicts.length) refuse('recovery_changed');
        acknowledgement = { id: p.id, path: p.path, identity: inspected.identity, revision: head.revision, sha256: work.intent.plannedSha256 };
      } catch {
        await this.#state.block(p.id, 'recovery_requires_review');
        return { outcome: 'blocked' };
      }
      if (!await this.#finish(acknowledgement, false)) return { outcome: 'mirror_pending' };
      return { outcome: 'recovered_matching_current_revision' };
    });
  }
  async #transfer(p, planned, previousOwner) {
    try {
      const oldHead = await this.#mapper.readHead(previousOwner.path);
      if (!oldHead.deleted || oldHead.conflicts.length) refuse('old_owner_not_tombstoned');
      const head = await this.#mapper.readHead(p.path);
      const source = await this.#mapper.readRevision(p.path, p.revision);
      if (head.revision !== p.revision || head.deleted || head.conflicts.length || source.deleted || source.conflicts.length || sha256(source.bytes) !== planned.plannedSha256) refuse('transfer_changed');
      const unchanged = enrollBytes(source.bytes, planned.identity, planned.identity, this.#validator);
      if (unchanged.changed) refuse('transfer_not_enrolled');
      await this.#state.beginTransfer(p.id, { id: p.id, path: p.path, identity: planned.identity, revision: p.revision, sha256: planned.plannedSha256 }, previousOwner, oldHead.revision);
    } catch {
      await this.#state.block(p.id, 'rename_transfer_requires_review');
      return { outcome: 'blocked' };
    }
    return this.#verifyTransfer(this.#state.snapshot.pending.find(row => row.proposal.id === p.id), true);
  }
  async #verifyTransfer(work, reflect = false) {
    try {
      const old = await this.#mapper.readHead(work.transfer.oldPath);
      const current = await this.#mapper.readHead(work.proposal.path);
      const source = await this.#mapper.readRevision(work.proposal.path, current.revision);
      if (!old.deleted || old.conflicts.length || old.revision !== work.transfer.oldRevision || current.deleted || current.conflicts.length || current.revision !== work.transfer.newRevision || source.deleted || source.conflicts.length || sha256(source.bytes) !== work.intent.plannedSha256) refuse('transfer_changed');
      enrollBytes(source.bytes, work.intent.identity, work.intent.identity, this.#validator);
      // Confirm both heads again after reconstruction; no note write is ever made here.
      const oldAgain = await this.#mapper.readHead(work.transfer.oldPath);
      const newAgain = await this.#mapper.readHead(work.proposal.path);
      if (!oldAgain.deleted || oldAgain.conflicts.length || oldAgain.revision !== old.revision || newAgain.deleted || newAgain.conflicts.length || newAgain.revision !== current.revision) refuse('transfer_changed');
    } catch {
      await this.#state.block(work.proposal.id, 'rename_resurrection_or_conflict');
      return { outcome: 'blocked' };
    }
    if (this.#mirror) {
      try {
        if (await this.#mirror({ id: work.proposal.id, path: work.proposal.path, identity: work.intent.identity, revision: work.transfer.newRevision, sha256: work.intent.plannedSha256 }, { reflect }) !== true) refuse('mirror_unconfirmed');
        if (this.#closed) refuse('queue_retired');
      } catch { await this.#state.mirrorUnconfirmed(work.proposal.id); return { outcome: 'mirror_pending' }; }
      try {
        const old = await this.#mapper.readHead(work.transfer.oldPath);
        const current = await this.#mapper.readHead(work.proposal.path);
        if (!old.deleted || old.conflicts.length || old.revision !== work.transfer.oldRevision || current.deleted || current.conflicts.length || current.revision !== work.transfer.newRevision || this.#closed) refuse('transfer_changed');
      } catch { await this.#state.block(work.proposal.id, 'rename_resurrection_or_conflict'); return { outcome: 'blocked' }; }
    }
    await this.#state.confirmTransfer(work.proposal.id);
    return { outcome: 'identity_transferred_without_note_write' };
  }
  async #finish(receipt, reflect) {
    if (!this.#mirror) { await this.#state.acknowledge(receipt.id, receipt); return true; }
    await this.#state.markMirror(receipt.id, receipt);
    return this.#confirmMirror(receipt, reflect);
  }
  async #confirmMirror(receipt, reflect) {
    if (!this.#mirror) refuse('mirror_verifier_required');
    try {
      if (this.#closed || await this.#mirror(receipt, { reflect }) !== true) refuse('mirror_unconfirmed');
      if (this.#closed) refuse('queue_retired');
    } catch { await this.#state.mirrorUnconfirmed(receipt.id); return false; }
    await this.#state.acknowledge(receipt.id, receipt);
    return true;
  }
  retryMirror(id, expectedWorkDigest) {
    return this.#serial(async () => {
      const work = this.#state.snapshot.pending.find(row => row.proposal.id === id);
      if (!work || reviewDigest(work) !== expectedWorkDigest || !['mirror', 'transfer'].includes(work.status)) refuse('review_changed');
      if (work.status === 'transfer') return this.#verifyTransfer(work, true);
      return { outcome: await this.#confirmMirror(work.mirror, true) ? 'mirror_confirmed' : 'mirror_pending' };
    });
  }
  reviewRetry(id, expectedWorkDigest, proposal, consentDigest) {
    return this.#serial(async () => {
      const source = await this.#mapper.readRevision(proposal.path, proposal.revision);
      const head = await this.#mapper.readHead(proposal.path);
      if (source.deleted || source.conflicts.length || head.deleted || head.conflicts.length || head.revision !== proposal.revision || sha256(source.bytes) !== proposal.sha256) refuse('reviewed_proposal_changed');
      await this.#state.retryPending(id, expectedWorkDigest, proposal, consentDigest);
      return { outcome: 'explicit_retry_queued' };
    });
  }
  async close() {
    this.#closed = true;
    this.#feed?.cancel();
    await this.#tail;
    runners.delete(this.#state);
  }
}
