import { refuse } from './mapper.mjs';

/** One explicit enabled-owner instance only; leaves the commonlib prototype untouched. */
export function installSettingsBoundary(control, host) {
  const own = Object.getOwnPropertyDescriptor(control, 'applySettings');
  let cursor = control, descriptor;
  while (cursor && !descriptor) { descriptor = Object.getOwnPropertyDescriptor(cursor, 'applySettings'); cursor = Object.getPrototypeOf(cursor); }
  if (!descriptor || typeof descriptor.value !== 'function' || descriptor.writable !== true || (!own && !Object.isExtensible(control)) || typeof host.holdSettings !== 'function' || typeof host.releaseSettings !== 'function') refuse('settings_boundary_unavailable');
  const original = descriptor.value;
  async function applySettings(...args) {
    const token = host.holdSettings();
    let succeeded = false;
    try {
      await token.ready; // Drain before *any* original settings mutation, even skipped lifecycle handlers.
      const result = await Reflect.apply(original, this, args);
      succeeded = true;
      return result;
    } finally {
      // releaseSettings retains a paused failure and does not replace the original result/error.
      await host.releaseSettings(token, succeeded);
    }
  }
  Object.defineProperty(control, 'applySettings', { ...descriptor, value: applySettings });
  if (control.applySettings !== applySettings) refuse('settings_boundary_unavailable');
  return () => {
    if (control.applySettings !== applySettings) return false;
    if (own) Object.defineProperty(control, 'applySettings', own);
    else delete control.applySettings;
    return true;
  };
}
