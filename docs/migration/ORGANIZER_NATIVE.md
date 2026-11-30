# Native account organizer

Source implementation, 2026-11-30. Compiler and native acceptance are pending;
this is not part of the released installer. Heavy validation waits for Macro's
active DeltaNet run **and paired evaluation** to exit, plus 12 GiB free host RAM.

The original OrganizerService stores all notes/tasks/calendar events in the
encrypted account KV string `organizer.v1`, independent of workspaces. The Rust
port uses that exact key and schema, validates all three collections before a
write, and preserves the other collections. No workspace table, migration,
model operation, reminder, or external calendar service is introduced.

Core implements list/create/update/delete for the three original record kinds.
Notes is exposed in the UI with the original organizer stylesheet, title/body
editor, Ctrl/Cmd+S, search, latest-update ordering, explicit save, stale-revision
errors, delete and discard confirmation. It retains drafts across sidebar
navigation and destroys them on lock. Search results show 100 entries at a time
with Show more; no records are truncated. UI strings currently follow the native
English shell; locale-aware case folding, Tasks/Calendar screens and the original
date-label localization remain open parity work.

Bounds use UTF16 units before title trimming, matching the original service:
200 title, 100,000 note body, 10,000 event details, 10,000 items per kind, 16 MiB
serialized snapshot. UUIDs, canonical UTC timestamps, positive safe revisions,
calendar leap dates and same-day time ordering are validated. A corrupt stored
snapshot is refused rather than replaced with an empty one. Unknown snapshot
metadata is retained; updating one record uses the original known field set.
Revision exhaustion is refused rather than writing an unreadable next revision.

The runtime serializes the entire operation under its existing account mutex.
Writes use the existing encrypted vault persistence; errors restore the candidate
in memory. As with settings, a backup can contain a newer recoverable generation
if the final primary rename fails. The UI retains the draft and explicitly asks
for reload after uncertain outcomes. Cancellation after a successful durable
write suppresses publication without pretending the write was rolled back.

## Prepared validation

`capture-organizer-reference.mjs` ran the actual original in-memory service and
captured its account snapshot and 11 input outcomes. Fixture includes original
source hashes and synthetic Unicode/markup, UTF16 limits and date boundaries.
It uses exclusive output creation; no original fixture or real account changed.

Three Rust test groups cover original snapshot/input equality, encrypted reopen,
task/event preservation, stale updates/deletes, failed writes, revocation, corrupt
data, duplicate IDs, leap dates and canonical timestamp extremes. These tests are
**not run yet**. Rust formatting, JS syntax and source whitespace checks passed.

`build-notes-preview.py` schedules core tests/Clippy, WASM UI Clippy/build and a
normal CUDA-cache application rebuild with one build/test thread and no model
load. `supervise-notes.py` owns the native process tree in a bounded Windows Job.
The copied-vault UI test exercises original notes, editing, exact literal body,
search, draft confirmation, concurrent revision conflict, reload, deletion,
lock/restart and original AuthService readback. It captures light/dark images;
passing automation does not replace image inspection. Existing Markdown acceptance
then runs against the same new binary. Existing installer/portable files remain
unchanged. A failed phase stops the sequence and keeps its evidence.

The queue then transfers resources to the existing pinned Mistral compiler
continuation, with a fresh output directory and its original source/cache checks,
12 GiB admission, 6 GiB stop floor, 90-minute compile bound and no model load.
It never starts concurrently with training or native UI. Compiler success alone
does not establish SDK runtime, baseline model or second-engine parity.

All changed Rust files pass scoped rustfmt checks. The workspace-wide formatting
check still reports a preexisting import-order difference in inference/llama.rs;
this slice leaves that frozen engine source untouched. Queue admission was checked
with missing/running/incomplete/complete/failed-child/failed-supervisor cases.

## Manual testing

1. After the current Macro recovery has completed training and evaluation, run
   `python -B native/scripts/build-notes-preview.py --output native/artifacts/<new>`.
   Require the build report to pass before launching its executable.
2. Run `python -B native/scripts/supervise-notes.py --build native/artifacts/<new>
   --output native/artifacts/<new-ui>`. This uses only copies of the original
   synthetic fixture and fixture credentials, never a real account. Inspect both
   Notes screenshots for readable labels, focus and contained scrolling.
3. In a synthetic account, open Notes. The original note should be readable.
   Create a titled Unicode/multiline note and press Ctrl+S; reopen and restart.
   Text should remain exact, with Markdown and HTML literal. Search by a body word.
4. Edit a draft and select another note or New note. Keep must retain the draft;
   Discard must switch. Navigate to Library and back: the draft remains. Lock and
   unlock: the private unsaved draft is gone.
5. Change the selected note through a second API request with its current revision,
   then save the old UI revision. Expect conflict and retained draft, no overwrite.
   Reload, select the current saved note, and explicitly discard the stale draft.
6. Cancel note deletion; the record remains. Confirm it; only that note disappears.
   Tasks/events, settings, workspaces, documents and conversations remain intact.
7. Run the existing Markdown supervisor against the same binary. Verify no model
   is loaded and all native/WebView processes close. GPU model operation, installer
   refresh and full application parity remain separate gates.
