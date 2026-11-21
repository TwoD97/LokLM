import { refuse } from './mapper.mjs';

const LIMIT = 65536;
function fields(request, required, optional = []) {
  if (!request || typeof request !== 'object' || Array.isArray(request) || required.some(key => !Object.hasOwn(request, key)) || Object.keys(request).some(key => !required.includes(key) && !optional.includes(key))) refuse('invalid_control_request');
}
/** Pure request dispatcher. Caller MUST authenticate the local channel before invoking it. */
export async function dispatchOwnerControl(controller, encoded) {
  if (typeof encoded !== 'string' || Buffer.byteLength(encoded) > LIMIT) refuse('control_request_too_large');
  let request;
  try { request = JSON.parse(encoded); } catch { refuse('invalid_control_request'); }
  const simple = { status: () => controller.status, preview: () => controller.preview() };
  if (request && Object.hasOwn(simple, request.action)) {
    fields(request, ['action']); return simple[request.action]();
  }
  if (request?.action === 'review') {
    fields(request, ['action'], ['offset', 'limit']);
    return controller.review({ offset: request.offset, limit: request.limit });
  }
  if (request?.action === 'initialize') {
    fields(request, ['action', 'consentDigest'], ['historicalApprovals', 'historicalConsentDigest']);
    const { action, ...args } = request; return controller.initialize(args);
  }
  if (request?.action === 'historical_preview') {
    fields(request, ['action', 'paths']);
    return controller.previewHistorical({ paths: request.paths });
  }
  if (request?.action === 'historical_approve') {
    fields(request, ['action', 'consentDigest']);
    return controller.approveHistorical({ consentDigest: request.consentDigest });
  }
  if (request?.action === 'review_action') {
    fields(request, ['action', 'review']);
    const required = { dismiss: ['kind', 'id', 'digest'], clear: ['kind', 'id', 'revision', 'digest'],
      reflect: ['kind', 'id', 'digest'], retry: ['kind', 'id', 'digest', 'proposal', 'consentDigest'] };
    if (!request.review || !Object.hasOwn(required, request.review.kind)) refuse('invalid_control_request');
    fields(request.review, required[request.review.kind]); return controller.reviewAction(request.review);
  }
  refuse('unknown_control_action');
}
