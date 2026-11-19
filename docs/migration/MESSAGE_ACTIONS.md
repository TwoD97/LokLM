# Original chat message actions — bounded Copy slice

Status: **normal UI acceptance with an in-page clipboard adapter passed**;
actual OS clipboard permission/success remains untested. Source `75b67478`
includes root's scoped retrieval `3ee27247`. New normal executable:
16,364,032 bytes, SHA-256
`f6cbf044ab597cf00abae276ef240fd34c257ddd12c791056ca266180214b84f`.
The accepted `55e099d6` executable and historical evidence remain unchanged.
This is not full message-action or desktop parity.

## Reference and behavior

Original references:

- `src/renderer/src/chat/MessageList.tsx`: every nonempty, nonstreaming assistant
  gets Copy; user, empty and streaming messages do not. Older completed messages
  retain their actions while a newer answer streams. The callback receives the
  original `m.content`, including Markdown and raw citation markers.
- `src/renderer/src/chat/ChatView.tsx`, `onCopyMessage`: call
  `navigator.clipboard.writeText(content)` and show `chat.copyFailed` on rejection;
  no success toast, text transformation, history write or citation rewrite.
- `src/renderer/src/i18n/dict_chat.ts`: the English error is
  “Could not copy. Select the message to copy it manually.”
- Existing `MessageList.rendering.test.tsx` and `MessageList.sources.test.tsx`
  exercise finished/live rendering and source authorization. New
  `MessageList.copy.test.tsx` directly exercises the unchanged original component
  for raw Markdown/citation/Unicode/whitespace payloads, action eligibility and
  preservation of the single final Regenerate control.

The native port uses the same original `chat__msg-actions` / `chat__msg-action`
styles and 14-pixel Copy icon. It calls the browser API synchronously within the
button activation before awaiting its promise, retaining the user gesture.
Both immediate exceptions and asynchronous denial use the original error text.
It neither reads the clipboard nor adds a native clipboard plugin/dependency.

The native UI additionally checks that the message still belongs to the current
unlocked view. Its clipboard-specific navigation counter suppresses delayed
errors after navigation, including away and back to the same conversation, and
after lock. This does not change the general operation/cancellation generation.
An already invoked OS clipboard write cannot be revoked, and locking does not
erase content the user has chosen to copy. Copy does not hold the composer busy.

## Bounded acceptance matrix

| Behavior | Code | Evidence |
|---|---|---|
| Copy exact stored text, including markers, markup, Unicode and whitespace | Implemented | Two original-component tests and normal adapter harness pass |
| Hide Copy for user/empty/provisional messages; retain it for older completed messages | Implemented | Original reference tests plus real pending-Ask response barrier pass |
| Original action icon/style and keyboard activation | Implemented | Light/hover and dark/focus screenshots inspected; Enter activation passes |
| Explicit browser denial / unavailable API error | Implemented | Injected synchronous exception and promise rejection checks pass; real permission gate untested |
| Late failure after navigation or lock | Implemented | Navigation away/back and lock checks pass |
| Preserve stored history, citation rows and original fixtures | No store mutation | Exact pre/post native state and fixture byte checks pass |
| Actual OS clipboard success and WebView permission behavior | Browser API wired | Unmeasured; separate manual gate, not proven by injected writer |
| Other message actions, translation and rich Markdown rendering | Not part of this slice | Remain explicit migration gaps |

Validation: both original-component tests, targeted ESLint, strict WASM Clippy,
WASM and normal desktop builds passed. Native Copy passed five phases and the
existing Regenerate harness passed all six phases against the new binary;
four screenshots were inspected. No OS clipboard or microphone was accessed,
and no model/GPU inference ran. Both native/CDP runs closed and resources were released. See
[build/source manifest](evidence/windows-copy-executable.json) and
[normal Copy/regeneration evidence](evidence/native-copy-normal.json).

The first `pnpm exec vitest` attempt failed because this worktree had only
minimal Playwright dependencies. Existing package directories were reused from
the original migration worktree via local junctions, with test cache/build
outputs in this release worktree; the direct Vitest entrypoint then passed.
There was no dependency download, lock update or write to the original target.
The build used the coordinator-requested existing nested libclang directory;
its exact path is recorded in the manifest. Root's earlier 47 core tests and
core/native Clippy for `3ee27247` are attributed separately, not claimed as
rerun during this Copy slot.

## Manual testing

1. Obtain the consolidated CPU2/native slot from the coordinator. Run the original
   reference tests with one worker, then strict WASM UI Clippy and the WASM build:

   ```powershell
   node node_modules/vitest/vitest.mjs run --project web src/renderer/src/chat/MessageList.copy.test.tsx --maxWorkers=1
   # Own target directories only; CARGO_BUILD_JOBS=2.
   cargo clippy --locked --manifest-path native/Cargo.toml --release -p loklm-ui --target wasm32-unknown-unknown -- -D warnings
   # From native, with CARGO_TARGET_DIR=<this worktree>/native/target-wasm:
   trunk build --release
   ```

   Build the normal desktop executable with the existing CPU2/toolchain setup,
   record its new source/hash manifest and preserve all earlier frozen binaries.
   Any native vendor integration remains separately owned and scheduled.
2. Set `LOKLM_NATIVE_BUILD_MANIFEST=docs/migration/evidence/windows-copy-executable.json`
   for the frozen `f6cbf044` binary, or supply a newer binary's own manifest, and run
   `node --import tsx native/scripts/normal-message-copy.mjs`. It copies the
   original synthetic vault and seeds only that copy through the original
   `AuthService`/encrypted store; no original fixture is rewritten. The script
   checks the executable hash before launching the normal desktop.
3. Expect exactly two Copy buttons for the synthetic nonempty assistant messages,
   none for the user or empty message, and one Regenerate control. Copy and Enter
   must forward the original Markdown, citation marker, Unicode and whitespace
   unchanged to the **in-page clipboard adapter**. This test does not touch the
   real OS clipboard. Stored messages/citations must remain identical.
4. Inject clipboard denial and synchronous failure: expect the exact original
   error text without an unhandled page exception. Hold a clipboard promise,
   navigate away and back, then reject it: no stale error may appear. Repeat
   across lock/unlock; locked UI has no Copy controls or restored private draft.
5. While a real no-hit Ask response is delayed, Copy on completed history stays
   enabled and provisional rows have no Copy. After the real response completes,
   its saved assistant gets Copy. Inspect `message-copy-light.png` and
   `message-copy-dark-focus.png` for original appearance and visible focus.
6. After a separately coordinated manual clipboard slot, open only synthetic
   content, click Copy in the unmodified normal app, and paste into an empty
   scratch editor. Expect the exact raw text and citation markers. Do not read or
   restore a preexisting clipboard value in an automated harness; this step
   replaces the clipboard and must remain explicit. Browser permission failure
   must show the documented error. Actual OS success remains pending until this
   step is performed.
7. Confirm normal native/CDP processes close and report slot release. Keep
   prepared-versus-tested status explicit; successful injected clipboard tests
   do not establish real OS clipboard acceptance or full visual/functional parity.
