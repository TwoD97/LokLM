import { loadYamlHeaderValidator } from '../note-identity/yaml-header.mjs';
import { createOwnerController, bindOwnerLifecycle } from './runtime.mjs';
import { dispatchOwnerControl } from './control.mjs';
import { startPrivateControlServer } from './socket-server.mjs';
export { installSettingsBoundary } from './settings-boundary.mjs';

/** Explicit pinned CLI hook only. Import/construction never start a listener or initialize state. */
export async function prepareOwnerDaemon({ policy, services, modules, vaultAccess, parseFilePath, vaultRoot }) {
  const headerValidator = await loadYamlHeaderValidator('/app/node_modules/yaml');
  const controller = createOwnerController({ policy, services, modules, vaultAccess, parseFilePath, headerValidator, vaultRoot });
  return createOwnerDaemonHost({ controller, lifecycle: services.appLifecycle, enabled: policy.enabled });
}

/** Injectable lifecycle transport boundary for synthetic tests; construction performs no I/O. */
export function createOwnerDaemonHost({ controller, lifecycle, enabled, startServer = startPrivateControlServer, timers = { setTimeout, clearTimeout } }) {
  let unregister = () => {}, stopTimer = () => {};
  let timer = null, closed = false, started = false, closePromise = null, controlServer = null, serverPromise = null;
  function schedule() {
    if (!closed) { timer = timers.setTimeout(poll, 5000); timer.unref?.(); }
  }
  async function poll() {
    timer = null;
    try { if (controller.status.status === 'active') await controller.tick(); }
    catch { /* Controller retains bounded diagnostic; never log note/error contents. */ }
    finally { schedule(); }
  }
  const host = Object.freeze({
    async start() {
      if (started || closed) throw new Error('owner_start_not_admitted');
      started = true;
      try {
        // The CLI installs the per-instance settings wrapper before calling start().
        stopTimer = lifecycle.onBeforeUnload.addHandler(async () => {
          await host.close(); return true;
        });
        unregister = bindOwnerLifecycle(controller, lifecycle);
        await controller.resume();
        if (closed) throw new Error('owner_retired');
        serverPromise = startServer({ enabled, dispatch: encoded => dispatchOwnerControl(controller, encoded),
          onFailure: reason => controller.fail(reason) });
        controlServer = await serverPromise;
        if (closed) { await controlServer?.close(); throw new Error('owner_retired'); }
        schedule();
      }
      catch (error) { await host.close(); throw error; }
    },
    holdSettings: () => controller.holdSettings(),
    releaseSettings: (token, succeeded) => controller.releaseSettings(token, succeeded),
    // This is an in-process boundary for the reviewed local control transport, not remote auth.
    dispatch: encoded => dispatchOwnerControl(controller, encoded),
    status: () => ({ ...controller.status, privateControl: controlServer?.status ?? null }),
    close() {
      if (closePromise) return closePromise;
      closed = true; if (timer) timers.clearTimeout(timer); unregister(); stopTimer();
      // Both retire admission synchronously, then await their shared in-flight drains.
      const controllerClose = controller.close();
      const socketClose = serverPromise ? serverPromise.then(server => server?.close(), () => undefined) : Promise.resolve();
      closePromise = Promise.all([controllerClose, socketClose]).then(() => undefined);
      return closePromise;
    },
  });
  return host;
}
