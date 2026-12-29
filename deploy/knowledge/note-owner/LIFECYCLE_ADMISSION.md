# Suspended/configuration admission correction

The owner now requires the actual bound `services.appLifecycle.isSuspended()` method to return exactly `false` before binding, resuming or accepting current work. Missing, throwing or nonboolean getters fail closed. The cached pinned `AppLifecycleService` implements that flag as explicit suspension **or** absent/false current `isConfigured`; the tests now model that real dependency instead of omitting the lifecycle service.

The concrete trigger is `ControlService.applySettings()` returning normally while the lifecycle is still suspended or unconfigured. Its normal early return is not a resume signal. The existing settings wrapper still preserves the original receiver, arguments, return value and exception. On release, the owner checks the authoritative flag; if it is not ready, it increments its lifecycle generation and drains internally before returning a paused status. It does not preserve an old queue through the previous `if (queue)` shortcut and does not enqueue/await its own public `pause()` method from the serial lane. A genuine later unsuspended/configured resume can reopen once under the existing authority and database bindings.

`current()` rechecks the flag even if no lifecycle callback was delivered. Existing mapper read/write admission then rejects results after asynchronous inspection when suspension has appeared. A preview rechecks ownership/lifecycle after its awaited activation snapshot. Direct preview, initialization and tick calls cannot override the gate. Empty-inventory resume tests flip suspension separately during the final `raw.info()` and `raw.id()` reads: the existing final inventory `active()` check rejects both, so attach cannot publish active and resume drains to paused without writes.

This is admission evidence, not proof that every lifecycle handler completed successfully. The pinned control method also ignores the bail-on-failure results of resumed/resuming aggregates. One explicit regression preserves an earlier false resumed handler and a skipped later handler while the authoritative flag is unsuspended/configured; it documents that the narrow owner gate cannot claim aggregate success. No upstream method or event semantics were changed.

There is no atomic transaction between an independently changing lifecycle flag and a native database commit. An operation already admitted/dispatched may finish while retirement occurs; existing durable intent, uncertain readback and drain handling remain necessary. The new asynchronous-inspection test establishes refusal before its checkpoint/note commit, not kernel-level preemption of an already-running write.

## Evidence

The focused lifecycle selection passed eight tests (`105.4191 ms`), and the combined owner/runtime/socket suite passed 78 (`387.4538 ms`), with zero failures/skips. Only lightweight one-worker Node tests ran; no Docker, browser, model, build, socket listener or live service was launched for this correction. Exact commands, hashes and cached upstream identities are in `lifecycle-admission-validation.json`. Earlier 54/70 synthetic and actual 8-test socket reports remain unchanged and retain their original scopes.

Production scope is only `runtime.mjs`; `runtime.test.mjs` adds the explicit getter and focused regressions. Settings wrapper, daemon, mapper, schemas, note transformer, transport, CLI shim and deployment files are unchanged.

## Manual testing

1. Run the combined command recorded in the evidence JSON from the repository root. Expect 78 passes with no runtime services. The selected lifecycle command should independently report eight passes.
2. In the synthetic fixture, let the wrapped settings method return normally with suspension true, then with `isConfigured=false`. Confirm the exact upstream result survives, owner status is paused and preview/tick cannot write.
3. Remove the getter, make it throw, or return a nonboolean. Confirm paused admission and no raw exception text in diagnostics. Restore a genuine unsuspended/configured getter and call resume twice; only one state reopen should occur.
4. Flip suspension during asynchronous note inspection or snapshot acquisition. Confirm no new note/checkpoint write in those cases and no stale preview publication.
5. Preserve the ignored-aggregate regression: a skipped resumed handler is not labeled successful merely because the getter permits admission. Real composed-CLI acceptance remains a separate gate.
