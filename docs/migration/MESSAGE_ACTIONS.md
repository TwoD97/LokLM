# Original chat message actions — bounded Copy slice

Status: **code prepared, not compiled or runtime-accepted**. Resource scheduling
currently holds CPU/native/browser/model execution. The accepted normal
`55e099d6` executable and its source/evidence have not been changed or relabeled.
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
| Copy exact stored text, including markers, markup, Unicode and whitespace | Implemented | Original-component tests and normal harness prepared; unrun |
| Hide Copy for user/empty/provisional messages; retain it for older completed messages | Implemented | Original reference tests plus real pending-Ask response barrier prepared; unrun |
| Original action icon/style and keyboard activation | Implemented | Light/hover and dark/focus screenshots plus Enter activation prepared; unrun |
| Explicit browser denial / unavailable API error | Implemented | Injected synchronous/asynchronous denial checks prepared; unrun |
| Late failure after navigation or lock | Implemented | Navigation away/back and lock checks prepared; unrun |
| Preserve stored history, citation rows and original fixtures | No store mutation | Exact pre/post native state and fixture byte checks prepared; unrun |
| Actual OS clipboard success and WebView permission behavior | Browser API wired | Unmeasured; separate manual gate, not proven by injected writer |
| Other message actions, translation and rich Markdown rendering | Not part of this slice | Remain explicit migration gaps |

Only `cargo fmt`, `node --check native/scripts/normal-message-copy.mjs` and
`git diff --check` have run for this source preparation. No model, GPU,
microphone, clipboard read/write or native browser has been started.

## Manual testing

1. Obtain the consolidated CPU2/native slot from the coordinator. Run the original
   reference tests with one worker, then strict WASM UI Clippy and the WASM build:

   ```powershell
   pnpm exec vitest run --project web src/renderer/src/chat/MessageList.copy.test.tsx --maxWorkers=1
   # Own target directories only; CARGO_BUILD_JOBS=2.
   cargo clippy --locked --manifest-path native/Cargo.toml --release -p loklm-ui --target wasm32-unknown-unknown -- -D warnings
   # From native, with CARGO_TARGET_DIR=<this worktree>/native/target-wasm:
   trunk build --release
   ```

   Build the normal desktop executable with the existing CPU2/toolchain setup,
   record its new source/hash manifest and preserve all earlier frozen binaries.
   Any native vendor integration remains separately owned and scheduled.
2. Set `LOKLM_NATIVE_BUILD_MANIFEST` to that new manifest and run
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
