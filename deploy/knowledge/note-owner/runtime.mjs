import path from 'node:path';
import { createServiceMapper, refuse, boundedString, notePath } from './mapper.mjs';
import { OwnerState, previewActivation, reviewDigest, STATE_LIMITS } from './state.mjs';
import { EnrollmentQueue } from './queue.mjs';
import { inventoryIdentities, inventoryIdentityView } from './inventory.mjs';
import { createMirrorVerifier } from './mirror.mjs';

const noIdentity = { knownIdentity: async () => null, identityOwner: async () => null };
const controllers = new WeakSet();
const safeCode = error => typeof error?.code === 'string' && /^[a-z_]{1,64}$/.test(error.code) ? error.code : 'owner_operation_failed';

/** No database opening, timers, sockets or initialization on import/construction. */
export function createOwnerController({ policy, services, modules, vaultAccess, parseFilePath, headerValidator, vaultRoot }) {
  if (!policy || policy.enabled !== true || Object.keys(policy).some(k => !['enabled', 'authorityId', 'futureArrivals'].includes(k)) || typeof policy.futureArrivals !== 'boolean') refuse('invalid_policy');
  boundedString(vaultRoot);
  if (!path.isAbsolute(vaultRoot) || path.resolve(vaultRoot) !== vaultRoot) refuse('invalid_vault_binding');
  if (controllers.has(services)) refuse('duplicate_local_owner');
  const getLocal = () => services.database.localDatabase;
  let local, raw, state, mapper, queue, inventory, preview, historicalPreview;
  let active = false, closed = false, status = 'stopped', lastError = null, inventoryReview = null, tail = Promise.resolve();
  let generation = 0, boundGeneration = -1;
  let closePromise = null;
  const settingsHolds = new Set();
  let settingsFailed = false;
  let externalFailure = null;
  controllers.add(services);
  function lifecycleAllowsAdmission() {
    // Pinned getter includes !currentSettings().isConfigured and requires its receiver.
    try { return typeof services.appLifecycle?.isSuspended === 'function' && services.appLifecycle.isSuspended() === false; }
    catch { return false; }
  }
  const current = () => active && !closed && boundGeneration === generation && lifecycleAllowsAdmission() && getLocal() === local && local?.localDatabase === raw && local.isReady === true;
  function bind() { if (!lifecycleAllowsAdmission()) refuse('lifecycle_not_ready'); if (externalFailure) refuse(externalFailure); if (settingsHolds.size || settingsFailed) refuse('settings_suspended'); local = getLocal(); raw = local?.localDatabase; if (local?.isReady !== true || !raw || ['id', 'info', 'allDocs', 'get', 'put', 'changes'].some(k => typeof raw[k] !== 'function')) refuse('database_unavailable'); active = true; boundGeneration = generation; }
  function serial(operation, retire = false) {
    const admitted = generation;
    const task = tail.then(async () => { if (closed) refuse('owner_retired'); if (!retire && admitted !== generation) refuse('owner_lifecycle_changed'); return operation(); });
    tail = task.catch(error => { lastError = safeCode(error); if (error?.inventoryReview) inventoryReview = error.inventoryReview; });
    return task;
  }
  function makeMapper(identityState) {
    return createServiceMapper({ fileAccess: modules.databaseFileAccess, localDatabase: local, pathService: services.path, parseFilePath, identityState, isActive: current });
  }
  async function refresh() {
    inventory = null; inventoryReview = null;
    const sourceMapper = makeMapper(noIdentity);
    inventory = await inventoryIdentities({ rawDatabase: raw, mapper: sourceMapper, headerValidator, isActive: current,
      inspectReviewPath: async review => {
        if (!current()) refuse('owner_retired');
        const record = await local.getRaw(review.id, { rev: review.revision, conflicts: true });
        if (!record || record._id !== review.id || record._rev !== review.revision || !['plain', 'newnote', 'notes'].includes(record.type)) refuse('inventory_metadata_unconfirmed');
        let p = null;
        try { p = boundedString(record.path); if (parseFilePath(p) !== p) p = null; } catch { p = null; }
        let excluded = review.reason === 'not_target';
        if (p !== null) excluded ||= !p.endsWith('.md') || await modules.databaseFileAccess.checkIsTargetFile(p) === false;
        if (!current()) refuse('owner_retired');
        return { path: p, excluded };
      } });
    return inventory;
  }
  async function attach(opened) {
    state = opened;
    if (state.snapshot.deployment?.vaultRoot !== vaultRoot || state.snapshot.futureArrivals !== policy.futureArrivals) refuse('deployment_binding_mismatch');
    await refresh();
    mapper = makeMapper(inventoryIdentityView(state, () => { if (!inventory) refuse('inventory_unavailable'); return inventory; }));
    const mirror = createMirrorVerifier({ mapper, fileHandler: modules.fileHandler, vaultAccess, settings: () => services.setting.currentSettings(), parseFilePath, headerValidator, isActive: current });
    queue = new EnrollmentQueue({ rawDatabase: raw, state, mapper, headerValidator, mirror });
    status = 'active'; lastError = null;
  }
  async function drain() {
    active = false; inventory = null; preview = null; historicalPreview = null;
    if (queue) await queue.close();
    if (state) await state.close();
    queue = state = mapper = null;
  }
  async function retireForLifecycle() {
    generation++; active = false;
    await drain(); // Internal drain: never enqueue/await controller.pause from this serial lane.
    status = 'paused'; lastError = 'lifecycle_not_ready';
  }
  const controller = {
    get status() {
      const report = state?.diagnostics ?? { pending: 0, reviews: 0, counts: {}, reasons: {} };
      return { ...report, status, lastError, scope: 'local_enrollment_controller', inventory: inventory?.counts ?? null,
        inventoryReviewCount: inventoryReview ? 1 : 0, settingsHolds: settingsHolds.size, settingsFailed, externalFailure,
        inventorySequence: inventory?.sequence ?? null, locallySettled: false,
        filesystemVerified: false, replicationVerified: false, vaultUniquenessVerified: false,
        // A momentary local inventory is not Rust reconciliation, peer delivery or a global lease.
        readiness: 'requires_current_mirror_and_rust_reconciliation' };
    },
    resume() { return serial(async () => {
      if (!lifecycleAllowsAdmission()) { await retireForLifecycle(); return controller.status; }
      if (settingsHolds.size || settingsFailed || externalFailure) { status = 'paused'; return controller.status; }
      if (queue) return controller.status;
      bind();
      try { await attach(await OwnerState.open(raw, { authorityId: policy.authorityId, enabled: true })); }
      catch (error) {
        if (!lifecycleAllowsAdmission()) { await retireForLifecycle(); return controller.status; }
        await drain();
        status = error?.status === 404 ? 'initialization_required' : 'review_required';
        lastError = error?.status === 404 ? 'owner_state_missing' : safeCode(error);
        if (error?.status !== 404) throw error;
      }
      return controller.status;
    }); },
    preview() { return serial(async () => {
      if (state || queue) refuse('owner_already_initialized');
      bind(); await refresh();
      const activation = await previewActivation(raw, policy.authorityId, policy.futureArrivals);
      if (!current()) refuse('owner_retired');
      if (activation.baseline.sequence !== inventory.sequence) refuse('inventory_changed');
      preview = { activation, deployment: { vaultRoot } };
      return { consentDigest: reviewDigest(preview), baselineSequence: activation.baseline.sequence,
        counts: inventory.counts, authorityId: policy.authorityId, vaultRoot,
        policy: 'newly_arriving_document_ids_after_this_baseline' };
    }); },
    initialize({ consentDigest, historicalApprovals = [], historicalConsentDigest }) { return serial(async () => {
      if (state || queue || !preview || reviewDigest(preview) !== consentDigest) refuse('consent_mismatch');
      if (!current() || (await raw.info()).update_seq !== preview.activation.baseline.sequence) refuse('initialization_snapshot_changed');
      if (!Array.isArray(historicalApprovals) || historicalApprovals.length > STATE_LIMITS.pending) refuse('owner_state_capacity');
      const checking = makeMapper(noIdentity);
      for (const item of historicalApprovals) {
        const actual = await checking.inspectChange({ id: item.id, changes: [{ rev: item.revision }] });
        if (!actual || actual.review || reviewDigest(actual) !== reviewDigest(item)) refuse('historical_approval_mismatch');
      }
      if (!current()) refuse('owner_retired');
      const approved = preview; preview = null;
      try {
        const opened = await OwnerState.activate(raw, { preview: approved.activation, consentDigest: approved.activation.digest,
          historicalApprovals, historicalConsentDigest, deployment: approved.deployment, enabled: true });
        await attach(opened);
      } catch (error) { await drain(); status = 'review_required'; throw error; }
      return controller.status;
    }); },
    previewHistorical({ paths }) { return serial(async () => {
      historicalPreview = null;
      if (!state || !queue || !current()) refuse('owner_not_active');
      if (!Array.isArray(paths) || !paths.length || paths.length > STATE_LIMITS.historicalBatch) refuse('invalid_historical_selection');
      const selectedPaths = paths.map(notePath).sort();
      if (new Set(selectedPaths).size !== selectedPaths.length) refuse('duplicate_historical_selection');
      await refresh();
      const selected = [];
      for (const path of selectedPaths) {
        const id = boundedString(await services.path.path2id(path));
        if (!current()) refuse('owner_retired');
        const head = await mapper.readHead(path);
        if (head.deleted || head.conflicts.length) refuse('changed_or_conflicted');
        const actual = await mapper.inspectChange({ id, changes: [{ rev: head.revision }] });
        if (!actual || actual.review || actual.path !== path) refuse('historical_approval_mismatch');
        selected.push(actual);
      }
      if (!current()) refuse('owner_retired');
      historicalPreview = state.previewHistorical(selected);
      return structuredClone(historicalPreview);
    }); },
    approveHistorical({ consentDigest }) { return serial(async () => {
      if (!state || !queue || !current()) refuse('owner_not_active');
      if (!historicalPreview || consentDigest !== historicalPreview.consentDigest) refuse('historical_consent_mismatch');
      const approved = historicalPreview; historicalPreview = null;
      await refresh();
      for (const item of approved.proposals) {
        const actual = await mapper.inspectChange({ id: item.id, changes: [{ rev: item.revision }] });
        if (!actual || actual.review || reviewDigest(actual) !== reviewDigest(item)) refuse('historical_approval_mismatch');
      }
      if (!current()) refuse('owner_retired');
      await state.enqueueHistorical(approved.proposals, consentDigest, current);
      return controller.status;
    }); },
    tick() { return serial(async () => {
      if (!queue || !current()) refuse('owner_not_active');
      await refresh();
      const recovered = await queue.recoverOne();
      const page = await queue.pumpPage();
      await refresh();
      if ((await raw.info()).update_seq !== inventory.sequence) refuse('inventory_changed');
      const result = await queue.runOne();
      inventory = null; // A mutation or external peer can invalidate the previous snapshot.
      return { recovered, page, result };
    }); },
    review({ offset = 0, limit = 16 } = {}) { return serial(async () => {
      if (!Number.isSafeInteger(offset) || offset < 0 || offset > STATE_LIMITS.reviews || !Number.isSafeInteger(limit) || limit < 1 || limit > 16) refuse('invalid_review_page');
      if (!state && !inventoryReview) refuse('owner_not_active');
      if (state && !current()) refuse('owner_not_active');
      const snapshot = state?.snapshot ?? { pending: [], reviews: [] };
      return { offset, limit, totals: { pending: snapshot.pending.length, reviews: snapshot.reviews.length },
        pending: snapshot.pending.slice(offset, offset + limit).map(row => ({ ...row, digest: reviewDigest(row) })),
        reviews: snapshot.reviews.slice(offset, offset + limit).map(row => ({ ...row, digest: reviewDigest(row) })),
        inventory: inventoryReview ? [structuredClone(inventoryReview)] : [] };
    }); },
    reviewAction(action) { return serial(async () => {
      if (!state || !queue || !current()) refuse('owner_not_active');
      if (action.kind === 'dismiss') await state.dismissPending(action.id, action.digest);
      else if (action.kind === 'clear') await state.clearReview(action.id, action.revision, action.digest);
      else if (action.kind === 'retry') { await refresh(); await queue.reviewRetry(action.id, action.digest, action.proposal, action.consentDigest); }
      else if (action.kind === 'reflect') { await refresh(); return queue.retryMirror(action.id, action.digest); }
      else refuse('unknown_review_action');
      return controller.status;
    }); },
    pause() {
      generation++;
      active = false; // Retire immediately, including reads awaiting the serialized lane.
      queue?.close(); // Close admission/cancel a finite feed; drain still awaits it below.
      return serial(async () => { await drain(); status = 'paused'; return true; }, true);
    },
    holdSettings() {
      if (closed) refuse('owner_retired');
      const token = {};
      settingsHolds.add(token);
      token.ready = controller.pause();
      return Object.freeze(token);
    },
    fail(reason) {
      if (reason !== 'control_listener_failed') refuse('invalid_owner_failure');
      externalFailure = reason;
      return controller.pause();
    },
    async releaseSettings(token, succeeded) {
      if (!settingsHolds.delete(token)) refuse('unknown_settings_hold');
      if (succeeded !== true) settingsFailed = true;
      if (closed || settingsHolds.size || settingsFailed) return;
      // A newer suspension may retire this queued resume; preserve the upstream call result.
      try { await controller.resume(); } catch { /* Bounded diagnostics already retained by serial. */ }
    },
    close() {
      if (closePromise) return closePromise;
      generation++; active = false; closed = true;
      const drainingQueue = queue?.close();
      const pending = tail;
      closePromise = (async () => {
        await pending; await drainingQueue; await drain();
        controllers.delete(services); status = 'closed';
      })();
      return closePromise;
    },
  };
  return controller;
}

/** Register only after daemon initial replication/settings restoration; handlers return true. */
export function bindOwnerLifecycle(controller, lifecycle) {
  const registrations = [];
  const entries = [['onSuspending', 'pause'], ['onResumed', 'resume'], ['onBeforeUnload', 'close'], ['onUnload', 'close']];
  if (entries.some(([event]) => typeof lifecycle?.[event]?.addHandler !== 'function')) refuse('invalid_owner_lifecycle');
  for (const [event, method] of entries) {
    registrations.push(lifecycle[event].addHandler(async () => { await controller[method](); return true; }));
  }
  return () => { for (const unregister of registrations.splice(0)) unregister(); };
}
