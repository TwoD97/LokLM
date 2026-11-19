# Manual testing — native preview

Do not point this preview at personal data. The default app ID and directory are
separate from Electron. The following instructions create synthetic data only.
Model workflows are under validation; check the migration report for limitations.

## Build prerequisites and commands (Windows)

Rust 1.95, Visual Studio C++ build tools, WebView2, CMake, libclang and Trunk
0.21.14. Add `wasm32-unknown-unknown` with rustup. `LIBCLANG_PATH` must name the
directory containing `libclang.dll`. It is a build dependency, not a secret.
Do not run original model download/install scripts for this preview.

```powershell
$env:NO_COLOR = 'true'
$env:CARGO_BUILD_JOBS = '2'
Set-Location native
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target-wasm'
trunk build --release
Remove-Item Env:CARGO_TARGET_DIR
cargo test -p loklm-core -p loklm-inference -p loklm-documents
cargo build --release -p loklm-native
```

## Manual testing

1. Create a new empty test directory and set `LOKLM_NATIVE_DATA_DIR` to its
   `vault` subdirectory in the terminal used to launch
   `native/target/release/loklm-native.exe`. Create an encrypted vault with a
   synthetic password. Save its generated recovery phrase privately, not in chat.
2. Create two workspaces. In the first import a local UTF-8 `Überblick Berlin.md`
   containing `# Reisen`, `Berlin ist die Hauptstadt.`, and
   `The library code is ALPHA-47.` on separate lines. The real Windows picker
   should open and importing should display the document and chunk count.
3. Search `Berlin`, then `ALPHA`. Open each source. Its indexed text, file path,
   headings and page metadata should refer to the imported document. Search an
   absent word and expect no-results. The second workspace must return no sources.
4. Import the same unchanged file again: it should not duplicate the document.
   Edit and reimport it: this preview must explicitly refuse replacement while
   preserving the old indexed revision and citations. Empty, invalid UTF-8 and
   oversized text must fail visibly without adding a partial document.
5. Put `<script>window.__documentExecuted=true</script>` and an instruction to
   upload files in a synthetic Markdown paragraph. Search and open it. Source
   content must appear as plain text; it must never execute or authorize actions.
6. Lock the vault. Sources, recovery phrase and answers must disappear. Unlock
   with a wrong password and expect an authentication error. Unlock correctly and
   verify the document remains. Close the native window, relaunch, unlock and
   verify it again. The original Electron vault must remain unchanged.
7. Lock and select recovery. Use the private synthetic recovery phrase to set a
   replacement password. Save the replacement phrase privately. The old password
   must fail after a subsequent lock; the new password must reopen the same data.
8. After a coordinated model grant and with sufficient RAM, open Settings >
   System > Local models and select the existing
   LokLM Qwen3.5-4B GGUF. It must verify its full checksum. Selecting another file
   must fail rather than silently using an unrelated model. Models use CPU only,
   two threads. No network server or automatic download should appear.
9. Load the installed BGE-M3 (Lite) or Qwen3 embedding model (Standard), select
   Index workspace, then cancel. Restarting indexing should retain completed
   chunks, finish remaining chunks and keep distinct model fingerprints.
10. In Chat, create a new conversation and ask a standalone question containing
    `Berlin` in English, then in another new conversation in German. Standalone
    retrieval uses the buffered bounded128 checked path: private thoughts/raw
    JSON must never stream or persist. Only its final parsed, source-linked answer
    is published. A failed check must show a failure, never ordinary fallback.
    Follow-up history turns use ordinary provisional streaming. Open each source
    and compare the passage; valid identity is not proof of entailment. With an
    actual reranker the original best weak hit is retained when all scores are
    below 0.2; that floor alone must not be represented as answerability.
    Actual checked model runs remain a separate acceptance gate until recorded.
11. Cancel during generation, then repeat and lock during generation. No late
    text or source should reappear. Lock unloads only this preview's own models.
    Reopen and verify that documents and completed index checkpoints remain.

**Historical harness (pre-navigation UI, retained as reference):** The following
`native-ui.mjs` controls match the saved library build, not the current UI.
Current no-model commands are listed in the history/HTML sections below.

Automated WebView testing uses `cargo build --release -p loklm-native --features
ui-test` and `node native/scripts/native-ui.mjs` from the repository root. That
build substitutes a test file for the OS picker. Never distribute it as the
normal application. The harness enables a temporary loopback-only WebView CDP
endpoint for its own process; production startup does not enable that endpoint.
Node/TypeScript in these scripts runs the original compatibility fixtures and
test driver only; the native application does not load a Node backend.
For optional real CPU model tests, set `LOKLM_TEST_MODELS_DIR` to the directory
containing the existing canonical GGUF files and `LOKLM_TEST_GENERATION=1`.
Allow several minutes and adequate free RAM; do not overlap other model jobs.
`LOKLM_TEST_GENERATOR_ONLY=1` with those same settings skips embedding/reranking
and tests real lexical retrieval, bilingual generation, citation opening and
stream cancel/lock using only the Qwen4B model. It cannot be combined with the
combined-residency flag.
`LOKLM_TEST_COMBINED=1` additionally keeps the embedding and reranking models
loaded with generation and checks locking during streaming; use with the model
directory and generation flags. `LOKLM_TEST_PDF=1` selects the simple PDF fixture
workflow; `LOKLM_TEST_DOCX=1` selects DOCX instead. For format-specific manual
fixtures and failure expectations, see [PDF_IMPORT.md](PDF_IMPORT.md) and
[DOCX_IMPORT.md](DOCX_IMPORT.md). If testing a saved
ui-test executable after building the normal executable, set `LOKLM_TEST_EXE`
to that explicit test binary. Never distribute the ui-test build.

`native-stream-lock.mjs` requires the completed synthetic UI fixture and a saved
`native/artifacts/loklm-native-ui-test.exe`. It copies that test vault before
checking real generation lock/revocation. No personal vault is discovered or used.

## Native grammar adapter

The native grammar adapter has a separate synthetic vocabulary/model harness in
[NATIVE_GRAMMAR.md](NATIVE_GRAMMAR.md), with numbered setup and DE/EN, invalid
source, UTF-8, cancellation and lock checks. Its results do not imply that the
desktop answer action has switched to the checked route.

After building the normal executable, run
`python native/scripts/normal-workers.py native/target/release/loklm-native.exe`
with Python 3.11 or later. Expect nine synthetic PDF/DOCX worker checks and an
executable hash. This exercises private parser entry points without opening a
GUI or a vault; the real UI workflow above remains separate.

## Library reader and removal

Use only a new synthetic vault and files. This reader displays the stored indexed
revision as plain text; PDF images and original document formatting are still
pending. The executable must come from this checkout, not an earlier artifact.

1. Import a synthetic Markdown document with 45 sections (`# Section 1` through
   `# Section 45`, each followed by a distinct short paragraph such as
   `Uniqueentry44 Berlin passage 44.`). Click its title in the Documents list.
   Expect passages 1–20 of 45 with headings. Next shows 21–40, then 41–45; Next
   must then be disabled. Previous returns to 21–40. No text should execute.
2. Search `Uniqueentry44`, open the result, and expect the page containing passage
   44 with **Cited passage** highlighted. PDF imports retain indexed page numbers;
   DOCX/Markdown retain heading paths. The path is provenance, not a link that
   launches another application.
3. Change or move the synthetic original outside LokLM, then open its library
   entry again. Expect the same indexed revision with its stored-revision notice,
   not the changed external text. Restore the original before the next step.
4. Select **Remove from library**, read the confirmation, and choose **Keep
   document**. The entry and passages remain. Repeat and choose **Confirm
   removal**. The entry, source pane, old search results and answer disappear.
   Searching again finds no removed passage. The original file remains byte-for-
   byte unchanged. Import it again and expect a new readable entry.
5. Create another workspace, import the same synthetic file and remove it there.
   Return to the first workspace; its document remains. Lock with a removal
   confirmation open: all document/confirmation text must disappear. Unlock and
   check the unconfirmed entry remains. Close/reopen the application and confirm
   completed removals stay removed while retained documents stay readable.
6. When root grants a separate CPU-model slot, start real answer generation or
   indexing. Document/removal controls must not permit a simultaneous mutation.
   Cancel, open the document and remove it; no late answer/source or vector result
   may resurrect the retired passages. Lock during the operation as well. This
   real-model scenario is not certified by the no-model library tests.

Automated coverage: `cargo test --locked --manifest-path native/Cargo.toml -p
loklm-core --test document_library` checks ordered paging, original-fixture
provenance, cancellation/revocation, storage-fault rollback, cascade cleanup,
original-file preservation, restart and stale vector rejection. The existing
`node native/scripts/native-ui.mjs` now also runs library browsing/removal and
workspace tests (45-passage pagination in Markdown mode). Its final close drains
the synthetic vault before a copy is used for normal-executable acceptance.

Save the ui-test executable separately before building the normal binary. After
the no-model Markdown UI run passes, run `node native/scripts/normal-library.mjs
native/artifacts/native-ui-<exact-profile>` using that run's explicit synthetic
profile path. It copies only that test vault into a new sibling test directory,
then launches **the normal** `native/target/release/loklm-native.exe`. It checks
ordered reading, citation navigation, confirmation/keep/remove, original-file
preservation, locked reads and durable removal after restart. Test-only loopback
CDP is enabled by the harness environment; production startup has no listener.
Neither script automates the normal OS picker or loads models unless separately
requested through the existing explicit model-test flags.

## Copy-only migration / rollback

`core::migration::copy_snapshot` stages and hash-verifies an entire closed vault
tree in a new sibling directory, preserves all original bytes and publishes a
versioned receipt. It rejects existing destinations, links/reparse points, live
SQLite journals, exceeded size budgets and cancellation. It does not convert
legacy v4/v5 payloads or Lance formats. No real-data UI migration is exposed.
Use only synthetic/copy fixtures until full compatibility passes. Rollback means
closing the preview and returning to the untouched original app/data. Publishing,
installing over the old app or migrating real data needs final user approval.
## History/settings and original-style UI (normal executable validated)

1. Use a fresh `LOKLM_NATIVE_DATA_DIR` containing a **copy** of the checked-in
   synthetic v6 vault and database; never point it at an original user profile.
   Build with at most two jobs. `node native/scripts/normal-history.mjs` creates
   that copy automatically and requires the matching executable manifest. Set
   `LOKLM_NATIVE_BUILD_MANIFEST=docs/migration/evidence/windows-integrated-executable.json`
   for the integrated build; the default identifies the saved history milestone.
2. Unlock using the synthetic fixture credential, select its workspace and open
   Library. Confirm the original blue/gray palette, sidebar navigation and document
   table. Unavailable modules are dimmed. Open a document: the source dialog must
   trap focus, close with Escape, show the indexed revision and require explicit
   confirmation before removal; Keep document preserves the entry.
3. Open Chat > History > Synthetic citations. Both original messages must be
   unchanged. Expand Saved sources and open the source. The `[1]` text is not
   guessed into an inline link. Rename the conversation, create another chat and
   switch between Library and Chat; an unsent draft must survive tab changes.
4. Without loading any model, send a unique nonexistent term to save a refusal;
   then send ALPHA to exercise model-unavailable failure persistence. Restart and
   reopen history: the user and assistant/refusal/failure turns must still exist.
   Actual generated multi-turn content requires a separately scheduled model run.
5. Open Settings > General, choose Light, then Advanced > Security, choose
   5 minutes, and save. Close/reopen the dialog,
   lock/unlock and restart: settings remain. Under a separately timed check, leave
   the unlocked UI untouched for five minutes (plus the five-second polling
   tolerance): it must lock. Typing or clicking resets inactivity; Never disables
   the idle deadline. Set `LOKLM_HISTORY_IDLE_ACCEPTANCE=1` for the real five-minute check. The
   recorded normal run observed lock at 304690 ms; the default short run does not
   claim timer-duration coverage.
6. Delete a chat after first choosing Keep chat. Only confirmed deletion removes
   messages; library documents remain. Remove a cited library document: historical
   text stays unchanged but Saved sources and inline links to it disappear. Lock
   must clear history and reject history IPC. Original fixture bytes remain intact.


## HTML source integration (acceptance pending for the new executable)

1. In an isolated synthetic profile, import a `.html` file containing a mismatched
   `<title>`, script/resource strings, `&amp;`, a leading BOM and literal Markdown.
   Expect filename title, `text/html` and original raw-byte size/hash. The reader
   shows escaped source on logical page 1 without DOM/entity/heading conversion.
2. Search a unique source token and open its citation. No script or remote/file
   resource may execute or load. Confirm removal only after checking Keep document;
   the original file's raw bytes must remain unchanged. `.htm` remains unsupported.
3. The picker-adapter harness is `node native/scripts/html-ui.mjs`, using the saved
   `native/artifacts/loklm-native-html-ui-test.exe` and integrated build manifest.
   It is not a normal OS picker test. Run `python native/scripts/normal-workers.py
   native/target/release/loklm-native.exe` separately for normal executable worker
   dispatch, including ten original HTML source cases and nine PDF/DOCX checks.
4. Do not install the picker-adapter executable. Normal packaging is separately
   coordinated and documented in [PACKAGING.md](PACKAGING.md).

### Settings button regression after integrated acceptance

1. Build the next normal executable from the corrected source; do not label the
   frozen `12eb3251` binary corrected. Open an isolated synthetic vault and Settings.
2. In General and Advanced, check **Save settings** in both light and dark themes,
   with the pointer over the button and after moving away. Its label must remain
   readable; screenshot both hover and resting states. The saved integrated light
   screenshot records the earlier failure and must remain as evidence.
3. Save a theme/security change, close and reopen the app, and verify persistence.
   The class fix reuses the original Settings button styles. Normal `03e30200`
   passes the repeated workflow; dark General and light Advanced hover/rest
   screenshots are recorded in `evidence/native-settings-normal.json`. Set
   `LOKLM_NATIVE_BUILD_MANIFEST=docs/migration/evidence/windows-settings-executable.json`
   when repeating `node native/scripts/normal-history.mjs` for this frozen binary.

### Latest-turn regeneration (normal no-model acceptance passed)

1. Obtain the coordinated CPU2/native slot and build the new normal executable.
   Use an isolated copy of `native/crates/core/tests/fixtures/original-v6.vault`
   and `original-meta.db`, with that fixture's synthetic credentials. Never use
   an original user vault. Keep models unloaded for these state-machine checks.
2. Open Chat, start a new conversation, and send two unique no-hit questions
   such as `zzzxregenerationprefix9172` and `zzzxregenerationlast8291`. Hover the
   final assistant response and click **Regenerate**. Only the last exchange
   should be replaced; its question and preceding messages remain unchanged.
   Check the original message-action appearance and keyboard focus in both themes.
3. Run `node native/scripts/normal-regenerate.mjs` with
   `LOKLM_NATIVE_BUILD_MANIFEST=docs/migration/evidence/windows-regenerate-executable.json`
   for the frozen normal `55e099d6` executable. For any newer binary, supply its
   own exact build manifest instead of editing this historical manifest.
   The harness checks the executable hash, uses real no-hit responses and delays
   real IPC responses to reproduce races. Before deletion, Cancel must retain
   all messages. After committed deletion, Cancel must restore the removed
   question to the composer without sending. Duplicate Regenerate and Send are
   blocked throughout preflight/deletion. An unseen newer exchange is preserved
   and reloaded, with an explicit stale-history error.
4. Lock while the preflight response is delayed. Unlock and reopen the same chat:
   history is unchanged, the draft is empty, and no private late callback appears.
   Wrong-workspace deletion must be rejected. Restart and verify preceding
   messages, the separate original fixture conversation and its saved sources.
5. Core tests cover atomic rollback when the second delete fails, citation
   cascade without source deletion, hidden-prefix edits beyond the visible
   50-message page, revoked tickets and the regeneration snapshot limit.
   Histories above 16,384 messages or 16 MiB cannot be regenerated through this
   bounded native path; saved history is not truncated. Actual GPU-backed
   generation and cancellation during decoding require a separate granted slot.
   Recorded normal results and 11 inspected screenshots are in
   `evidence/native-regenerate-normal.json`; keyboard-only action acceptance and
   actual GPU-generated answers remain outstanding.

### Historical CPU checked-model preparation (superseded; do not run)

The 2026-11-19 binding GPU-only inference direction supersedes the sequence below.
It remains reference material only, never GPU acceptance. See
[GPU_UI_ACCEPTANCE.md](GPU_UI_ACCEPTANCE.md) for the proposed GPU scope and
separate renderer measurement gate. CPU2 compilation and no-model UI checks are
still valid; actual CPU-only model execution is held.

1. Obtain the exclusive CPU/model/native slot from the coordinator and an explicit
   existing canonical model directory. Keep other model services idle; no GPU,
   microphone or training is part of this run. At least 8 GiB free physical RAM
   is the acceptance preflight; the runtime also performs RAM admission checks.
2. Verify the frozen checked example hash in `windows-integrated-executable.json`.
   Run `native/target/release/examples/checked.exe grammar <explicit GGUF>` and
   then `generate <explicit GGUF>` sequentially, retaining exit status and output.
   Expected: pinned vocabulary grammar checks; synthetic DE/EN ALPHA-47 cited
   results, private counts at most 128, combined budget bound, ordinary streaming,
   timed cancel/lock. Do not infer all decode-phase races from a timer smoke.
3. Set `LOKLM_TEST_GENERATION=1`, `LOKLM_TEST_MODELS_DIR` to that provided directory,
   and `LOKLM_NATIVE_BUILD_MANIFEST` to the exact admitted manifest. Run
   `node native/scripts/checked-ui.mjs`. It checks the picker-adapter SHA before
   launching, creates an isolated `native-ui-checked-model-*` vault and original
   synthetic Markdown, loads only Qwen4B, and uses lexical retrieval.
4. Expect UI first/history cited answers and source navigation, actual checked
   German IPC routing with exactly one final validated public channel emission,
   a clean subsequent request, cancel interruption persistence, busy workspace/
   source guards, lock clearing/revocation/no late assistant/model unload, and
   explicit keep/confirm source removal preserving the original bytes. Inspect
   `checked-model-chat.png` and `checked-model-ui-result.json`; failures remain
   failures. A syntax check of this prepared script is not runtime acceptance.
5. Confirm the owned native/CDP processes exit and explicitly release the slot.
   Dense/reranker end-to-end, all private/final decode phases, normal OS picker,
   complete QA routing and matched performance measurements remain separate gates.
