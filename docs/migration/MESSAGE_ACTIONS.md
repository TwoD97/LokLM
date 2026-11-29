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

## Completed-answer Markdown (2026-11-29)

Completed assistant messages now render headings, paragraphs, emphasis,
strikethrough, lists, task lists, quotations, tables and fenced/inline code.
User messages and provisional output remain literal. Copy still forwards the
exact saved message, including its original whitespace and citation markers.
The existing encrypted message/citation schema and inference routes are unchanged.

The parser is pinned to pulldown-cmark 0.13.6 with only its HTML feature. The
lock adds exactly three packages and the UI dependency edge; existing versions
remain unchanged. Raw HTML is escaped. Image labels remain readable without
network fetches. Links permit explicit HTTP(S)/mailto URLs, escape attributes,
and carry noopener/noreferrer. External application navigation is not an
accepted gate of this slice.

Only the existing backend-validated UTF16 citation spans and matching saved
hits can produce source buttons. Code, HTML, image labels and link contents
never gain source actions. Clicks also check the current workspace and busy
state before dispatch. Invalid metadata makes all references inert. Messages
above 256 KiB, excessive nesting/events or more than 256 citations retain their
complete escaped text instead of a rich parse; saved content is never truncated.

This is a formatting subset of the original renderer. Math typesetting,
syntax highlighting and remote-image display are not implemented. This does
not establish complete original UI parity or a renderer performance win.
The rebuilt WASM is 1,681,688 bytes versus 1,444,885 bytes for the preserved
frontend (+236,803 bytes uncompressed); this is a size observation, not a speed
or memory benchmark.

Initial validation: all 10 UI library tests pass (eight renderer groups plus
two existing citation groups); strict UI all-target Clippy passes. WASM release
build passes. Normal CUDA build also passed (290.922 seconds after the 280.437-second WASM phase).
The native UI acceptance passed all three phases in 18.047 seconds, with zero
owned processes before and after cleanup. All three light/dark/code screenshots
were inspected and readable. Executable SHA256 is
`26fe28357b88c02c0196d68202688c335ffbf25409e36d82df55f06f258f0fe2`,
52,866,048 bytes, retained with its runtime DLLs in
`native/artifacts/markdown-build-20261129-attempt1`. Evidence is archived under
`evidence/markdown-native-20261129/manifest.json`. No new GPU model execution or
installer acceptance is claimed. Existing installed/portable release artifacts
remain untouched. The two preexisting vendor build warnings are unchanged.

### Manual testing

1. Build with `python native/scripts/build-markdown-preview.py --output
   native/artifacts/<fresh-build-name>`. The bounded wrapper compiles WASM and
   the normal CUDA desktop from the existing cache without loading a model.
2. Set `PYTHONDONTWRITEBYTECODE=1`, then run `python
   native/scripts/supervise-markdown.py --build native/artifacts/<fresh-build-name>
   --output native/artifacts/<fresh-test-name>`. It copies the original synthetic
   encrypted vault and seeds only the copy through the original store API.
3. In the synthetic Markdown chat, confirm headings, lists, quotation, table,
   code and Unicode are readable. User markup must remain literal. In light
   and dark themes, inspect the screenshots and check horizontal containment.
4. Focus the single active citation and press Enter: the saved ALPHA-47 passage
   must open. The same marker inside code must remain literal. HTML, a forged
   source button, unsafe link and remote image must remain inert with no remote
   fetch. An entity-encoded internal-marker lookalike must not create a source
   action.
5. Copy through the disclosed in-page clipboard adapter: the exact raw saved
   text must arrive, not rendered HTML. Confirm messages/citations survive a
   native restart unchanged, no model/device is loaded/discovered, original
   fixtures are unchanged, and every owned native/WebView process closes.
   Actual OS clipboard success remains the separate manual gate above.
