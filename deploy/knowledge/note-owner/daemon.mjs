import { loadYamlHeaderValidator } from '../note-identity/yaml-header.mjs';
import { createOwnerController, bindOwnerLifecycle } from './runtime.mjs';
import { dispatchOwnerControl } from './control.mjs';
export { installSettingsBoundary } from './settings-boundary.mjs';

/** Explicit pinned CLI hook only. No automatic init and no listener in this source slice. */
export async function prepareOwnerDaemon({ policy, services, modules, vaultAccess, parseFilePath, vaultRoot }) {
  const headerValidator = await loadYamlHeaderValidator('/app/node_modules/yaml');
  const controller = createOwnerController({ policy, services, modules, vaultAccess, parseFilePath, headerValidator, vaultRoot });
  let unregister = () => {}, stopTimer = () => {};
  let timer = null, closed = false, started = false, closePromise = null;
  function schedule() {
    if (!closed) { timer = setTimeout(poll, 5000); timer.unref(); }
  }
  async function poll() {
    timer = null;
    try { if (controller.status.status === 'active') await controller.tick(); }
    catch { /* Controller retains bounded diagnostic; never log note/error contents. */ }
    finally { schedule(); }
  }
  return Object.freeze({
    async start() {
      if (started || closed) throw new Error('owner_start_not_admitted');
      started = true;
      try {
        // The CLI installs the per-instance settings wrapper before calling start().
        unregister = bindOwnerLifecycle(controller, services.appLifecycle);
        stopTimer = services.appLifecycle.onBeforeUnload.addHandler(async () => {
          closed = true; if (timer) clearTimeout(timer); return true;
        });
        await controller.resume(); schedule();
      }
      catch (error) { closed = true; unregister(); stopTimer(); await controller.close(); throw error; }
    },
    holdSettings: () => controller.holdSettings(),
    releaseSettings: (token, succeeded) => controller.releaseSettings(token, succeeded),
    // This is an in-process boundary for the reviewed local control transport, not remote auth.
    dispatch: encoded => dispatchOwnerControl(controller, encoded),
    status: () => controller.status,
    close() {
      if (closePromise) return closePromise;
      closed = true; if (timer) clearTimeout(timer); unregister(); stopTimer();
      closePromise = controller.close();
      return closePromise;
    },
  });
}
