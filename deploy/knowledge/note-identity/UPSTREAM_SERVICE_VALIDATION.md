# Pinned LiveSync service contract validation

On 2026-11-21 the bounded runner passed all six tests against the actual
`ServiceDatabaseFileAccessBase` implementation in the already-cached pinned
LiveSync image. `upstream-service-validation.json` retains the command, complete
TAP result, before/after source hashes and confirmed container closure. The
recorded run completed in 1.183 seconds; its Node test duration was 421 ms.

The test verifies the installed-lock and reviewed upstream source hashes before
importing the service. It uses the owner mapper and enrollment primitive with
that real service instance, including its actual fetch, Blob reconstruction,
entry preparation, live-base dispatch, receipt mapping and event emission.
Only the underlying database, target filter, logging and path dependencies are
injected. No PouchDB instance, user vault, credentials or remote service is used.

Covered behavior:

- Exact revision bytes and metadata survive upstream Blob reconstruction.
- Enrollment calls `putDBEntryWithLiveBaseRevision` through the real service;
  the expected base, timestamps and output bytes are checked. Removing the
  recorded insertion recovers the complete original BOM/CRLF/Unicode input.
- An advanced base returns refusal. The force-base and independent-root
  methods are traps and must never be called.
- Target denial prevents a write. An invalid receipt cannot become success.
- Retirement after a started write preserves an uncertain result, with no
  automatic resend.

The source files remained unchanged during the recorded run. The mapper hash
is `2ee3af292520a4077a1a9cad8eb55f5e17d763fed6bc7dc01aba596038b0954b`.
Later changes to any recorded source need their own result. The image is
`sha256:d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394`.

The container used no network, a read-only filesystem and source mount, one
test worker, 0.5 CPU, 256 MiB and 64 processes. No image was pulled or built.
The runner limits execution to 60 seconds and removes only its UUID container
after verifying its ownership label. No owned container remained.

## What this does not prove

The injected database implements test revision behavior; this is not proof of
actual PouchDB MVCC, CouchDB replication, encryption, daemon lifecycle,
filesystem reflection, Obsidian interaction or Rust indexing. The upstream
`file-saved` event has no path payload. Its emission alone establishes neither
successful reflection nor a ready knowledge index. Those gates require the
separate real two-peer fixture.

An initial host import could not run because the extracted package's transitive
`brace-expansion` dependency was absent. No packages were installed to bypass
that result. The accepted run uses the complete existing image dependency graph.

## Manual testing

1. On the Linux Docker host, check that the exact image above is already cached.
   Keep the current `note-owner/mapper.mjs` and this directory together under
   `deploy/knowledge`; the runner verifies their hashes before and after testing.
2. Run `python3 deploy/knowledge/note-identity/run_upstream_service_test.py
   --report /tmp/loklm-service-contract-new-result.json`. Set `DOCKER_HOST` only
   if the existing Docker configuration requires it. Choose an unused report
   path; existing evidence is never replaced.
3. Expect exit 0, six passed tests, `source_stable: true` and
   `owned_containers_remaining: 0`. Inspect the stored TAP result for the raced
   revision, target-denial, invalid-receipt and retirement cases.
4. Treat a missing image, dependency, changed source, timeout or nonzero test
   result as a failed gate. Do not pull a replacement image or label this run
   as real database/encryption acceptance.
