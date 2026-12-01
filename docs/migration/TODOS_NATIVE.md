# Native Todos

Validated on 2026-12-01 in the same normal executable as Calendar, SHA256
`69dffb01460f74acbd6772a0637b626194eaf70752009284903bc7335ae9f272`.
Its actual native workflow and light/dark screenshot review pass, including
literal ARIA true/false selected-filter states. See CALENDAR_NATIVE.md and
`evidence/organizer-native-20261201` for shared compiler/build and regression evidence.
Earlier binaries remain preserved. No new installer or model acceptance is claimed.

The UI uses the existing original-schema encrypted account organizer API and
the original `organizer.css`. It adds quick entry, optional due dates, open/all/
completed filters, original completion/date/creation ordering, inline edits,
completion/reopen and explicit deletion confirmation. Dirty edits are guarded
before filtering, selecting another task or changing its completion state.
Failed/stale writes retain drafts and offer reload. The checkbox retains its
durable state while the write is pending, including when a discard is declined.
Drafts survive sidebar navigation and retire on lock; no tasks are workspace
scoped. Results page in groups of 100 without truncating the stored collection.

References: `src/renderer/src/organizer/TodosView.tsx`, `organizer.css`, and the
original OrganizerService snapshot in the existing organizer fixture. Native
labels remain English; due dates now use the original locale formatter and
the original separate Edit action is present. Calendar has a prepared source slice with its
own pending acceptance; the other original tools remain open.

Validation uses the actual normal native executable and a copy of the original
synthetic encrypted account. The prepared `normal-tasks.mjs` verifies original
completed-task reading, filter visibility, create/edit/due-date persistence,
complete/reopen, keep/discard, stale-revision refusal, reload without draft loss,
delete confirmation, lock/restart, unchanged notes/events and original
AuthService readback. It captures light/dark screenshots. Rust formatting and
JavaScript syntax checks passed; this is not a compiler or runtime result.

`queue-tasks-validation.py` waits for the recorded Mistral compiler's terminal
state, zero owned descendants and an idle compiler/native process check. It
freezes the source identity, then runs the bounded organizer/core/UI/native
build followed sequentially by Todos, Calendar, Notes and Markdown native acceptance.
Failures stop the queue without retry. A successful queue still requires image
inspection and a separate packaging decision; no model is loaded.

## Manual testing

1. Use a fresh synthetic account or copied fixture, never the sole original vault.
   Build with `build-notes-preview.py --output native/artifacts/<fresh-build>`
   after the compiler slot is released. Require every build phase to pass.
2. Run `supervise-tasks.py --build native/artifacts/<fresh-build> --output
   native/artifacts/<fresh-ui>`. Inspect both screenshots and require zero owned
   processes. Repeat the Notes and Markdown supervisors on the same binary.
3. Open Todos, add a title and optional leap-day due date. Edit both fields,
   complete and reopen the task. Open/Completed/All must show the expected rows.
4. Change an inline draft, then switch filters. Keep must preserve it; Discard
   must switch. Cancel a completion change while dirty: the checkbox must still
   show the last saved state. A failed write must not imply completion.
5. Update the same task through a second API call, then save the stale editor.
   Expect `ORGANIZER_CONFLICT`, retained draft and no overwrite. Reload, select
   the current task and explicitly discard before editing the new revision.
6. Cancel then confirm deletion. Only the selected task should disappear.
   Restart and reopen in the original app: notes, events and remaining tasks
   must remain compatible. Lock must remove unsaved task text from the UI.
