# Native Calendar

Validated on 2026-12-01 at source `0eafd074`. The normal executable is
53,048,320 bytes, SHA256 `69dffb01460f74acbd6772a0637b626194eaf70752009284903bc7335ae9f272`.
Four core organizer/settings tests, strict application Clippy, WASM/native builds
and actual Todos/Calendar/Notes/Markdown native workflows pass. All nine saved
screenshots were inspected. Exact evidence is in `evidence/organizer-native-20261201`.
Packaging and new model acceptance remain pending; earlier binaries are preserved.

The implementation ports `src/renderer/src/organizer/CalendarView.tsx` and
`organizerDates.ts`, reusing the original `organizer.css` and existing encrypted
account organizer API. Calendar data is account-level, not workspace-level.
It includes a 42-day month grid, local-noon date arithmetic, month/year limits,
arrow/Home/End navigation, selected-day events and due tasks, all-day or timed
events, optional end time, literal details, save, deletion confirmation and
dirty-draft guards. Calendar and Todos reload on activation so a completion
change in either view appears in the other. Stale revisions fail without
overwriting saved records; reload retains the draft for explicit recovery.

`Vault::organizer_preferences` exposes only the existing `basic.language` and
`basic.weekStartsOn` display preferences. Invalid/missing values use the original
German/Monday defaults; no setting is rewritten and other account settings are
never returned. Calendar date labels follow those preferences. UI action labels
remain English, matching the current native shell; full localization and the
native preference editor remain separate parity work. Rendering pages in groups
of 100 does not truncate stored collections.

Shared organizer title admission now uses actual JavaScript `trim`, matching
the original BOM/NEL distinction instead of Rust's different whitespace set.
The three prepared UI harnesses test both boundaries before any write.

The prepared native harness imports the actual original date helper and checks
the rendered month grid against it, including leap day, DST months and years
0001/9999. It exercises event editing, reversed-time refusal with no write,
cross-view task completion, discard/keep, stale revision refusal, deletion,
lock/restart, original AuthService readback and German/Sunday preferences. Only
a copied synthetic encrypted account is used. It checks original fixture hashes,
unrelated records, unloaded models, and captures light/dark screenshots. These
passed in the recorded native run, with zero owned processes after each supervisor.

Earlier attempts are retained under `native/artifacts/tasks-calendar-validation-20261201`
and `-r2`: strict UI Clippy found an extra clone, then the real calendar selector
found boolean ARIA serialization. The final source emits literal true/false strings,
and both theme screenshots confirm the selected task filter and calendar date.
Existing dependency warnings and repeated stable-rustup text in cached build logs
are retained; the measured compiler is pinned 1.95.0, but the origin of that text
remains unresolved. No warning-free dependency or no-toolchain-network claim is made.

The fresh `queue-tasks-validation.py` run waits for Mistral's recorded terminal
state and zero owned compiler processes. It then builds once and runs Todos,
Calendar, Notes and Markdown acceptance sequentially. Every failure stops the
queue without an automatic retry. The earlier Todos-only queue was cancelled
before it launched a compiler; its cancellation record is retained.

## Manual testing

1. Use a disposable synthetic account or copied original fixture. After Mistral
   releases the compiler slot, run `build-notes-preview.py --output
   native/artifacts/<fresh-build>`. Require organizer/settings tests, application
   Clippy, WASM and native build to pass. Do not replace the historical release.
2. Run `supervise-calendar.py --build native/artifacts/<fresh-build> --output
   native/artifacts/<fresh-calendar-ui>`. Inspect both theme screenshots and
   require zero owned processes on exit. Repeat the Todos, Notes and Markdown
   supervisors on that exact executable.
3. Open Calendar. Use arrows, Home/End, Today and the month controls. Verify the
   focused/selected date and agenda agree across month boundaries and leap day.
   January 0001 must disable Previous; December 9999 must disable Next.
4. Create an all-day event, then edit its title, date and details. Switch to timed
   mode. An end before the start must fail without writing. Save valid times,
   or clear the optional end time. Ctrl/Cmd+S must save exactly once.
5. Edit an event, then change days: Keep preserves the draft; Discard changes
   day. Change the same event through a second API call, then save the stale
   editor: expect `ORGANIZER_CONFLICT`, no overwrite and the draft retained.
6. Toggle a due task in Calendar, switch to Todos, toggle it there and return.
   Both views must show the persisted completion. Cancel and then confirm event
   deletion; only the selected event may disappear.
7. Lock while an event draft is unsaved, then restart. The draft must be absent;
   saved data must still open in the original app. With synthetic account
   preferences set to German/Sunday, verify Sunday is the first column and date
   headings are German. No model or GPU inventory is needed for these steps.
