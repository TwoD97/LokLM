import type { LiveSyncBaseCore } from "@/LiveSyncBaseCore";
import type { ServiceContext } from "@vrtmrz/livesync-commonlib/context";
import type { InjectableServiceHub } from "@vrtmrz/livesync-commonlib/compat/services/implements/injectable/InjectableServiceHub";
import type { ServiceModules } from "@vrtmrz/livesync-commonlib/compat/interfaces/ServiceModule";
import { parseFilePath } from "@vrtmrz/livesync-commonlib/storage";
import type { FileAccessCLI } from "./serviceModules/FileAccessCLI";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

type Core = LiveSyncBaseCore<ServiceContext, never>;
type Host = { start(): Promise<void>; close(): Promise<void>; dispatch(encoded: string): Promise<unknown>; status(): unknown; holdSettings(): unknown; releaseSettings(token: unknown, succeeded: boolean): Promise<void> };
const bindings = new WeakMap<object, { services: InjectableServiceHub<ServiceContext>; modules: ServiceModules; vaultAccess: FileAccessCLI; vaultRoot: string }>();
const hosts = new WeakMap<object, Host>();

export function registerNoteOwnerBinding(core: Core, services: InjectableServiceHub<ServiceContext>, modules: ServiceModules, vaultAccess: FileAccessCLI, vaultRoot: string): void {
    if (bindings.has(core)) throw new Error("note_owner_duplicate_binding");
    bindings.set(core, { services, modules, vaultAccess, vaultRoot: resolve(vaultRoot) });
}

export async function startNoteOwnerAfterInitialSync(core: Core): Promise<void> {
    const enabled = process.env.LOKLM_NOTE_OWNER_ENABLED;
    if (enabled === undefined || enabled === "0") return;
    if (enabled !== "1") throw new Error("note_owner_invalid_enabled");
    const authorityId = process.env.LOKLM_NOTE_OWNER_AUTHORITY;
    const arrivals = process.env.LOKLM_NOTE_OWNER_FUTURE_ARRIVALS;
    if (!authorityId || !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(authorityId) || !["0", "1"].includes(arrivals ?? "")) throw new Error("note_owner_invalid_policy");
    const binding = bindings.get(core);
    if (!binding || hosts.has(core)) throw new Error("note_owner_invalid_binding");
    // Fixed deployment-owned URL; never a policy/request-supplied module path.
    const moduleUrl = pathToFileURL("/app/note-owner/daemon.mjs").href;
    const runtime = await import(moduleUrl) as { prepareOwnerDaemon(input: unknown): Promise<Host>; installSettingsBoundary(control: unknown, host: Host): () => boolean };
    const host = await runtime.prepareOwnerDaemon({ ...binding, parseFilePath,
        policy: { enabled: true, authorityId, futureArrivals: arrivals === "1" } });
    let restore: (() => boolean) | undefined;
    try {
        restore = runtime.installSettingsBoundary(core.services.control, host);
        await host.start();
    } catch (error) {
        restore?.(); await host.close(); throw error;
    }
    hosts.set(core, host);
    core.services.appLifecycle.onUnload.addHandler(async () => {
        await host.close(); restore?.(); hosts.delete(core); bindings.delete(core); return true;
    });
}

/** Reserved for the reviewed same-process private operator channel; not exported remotely. */
export function noteOwnerControlHost(core: Core): Host | undefined { return hosts.get(core); }
