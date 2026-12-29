# Actual owner Docker orchestration — prepared, unrun

`test_note_owner_actual.py` is a standalone integration runner. It does not import
`test_livesync.py`, allocate resources at import, fabricate a database/receipt, or
insert note IDs. It invokes the pinned `actual-owner-integration.mjs` driver from
`859be4bf`, SHA256
`be96c7c02765ae4bb6dd35115db2fccbc4df2ec2cc27abde530070b82e24c88e`.
This runner, its pure `test_note_owner_actual_protocol.py` checks and this
companion document belong to this slice. Existing
runtime, CLI patch, driver, Dockerfile, Compose and evidence files are unchanged.

Syntax inspection and 15 pure protocol tests passed on Windows on 2026-11-21.
No Docker/WSL command, image build, integration execution, socket, daemon, vault
or model operation has run for this runner. The opt-in image's actual TypeScript
and Vite gates remain prerequisites;
the existing interrupted compiler-stage preflight is not image acceptance.

## Inputs and isolation

The three mandatory image arguments must be already-built local `sha256:` IDs
(64 lowercase hex digits), not tags or defaults. The owner image must come from
the explicit `note-owner` target; both A and B use that exact image, with B
explicitly disabled. The CouchDB image must be the reviewed configured image,
and the knowledge image must be the actual Rust knowledge service. The runner
does not build, pull, install or launch an embedding/answer/reranking model.

Before daemon work, image inspection verifies exact IDs and Linux platform,
original CLI/Rust entrypoints, and a network-none one-shot checks all 16 copied
production owner/identity files against current reviewed host bytes. It records
the compiled CLI hash and requires its owner-hook error marker. This is an image
content check, **not** a substitute for successful tsc/Vite or real lifecycle
execution. Build provenance must be reviewed with the image IDs before launch.

Execution is Linux root against the explicit local Unix Docker socket. The
runner ignores inherited Docker contexts, proxies, project `.env` and personal
settings. Each run creates a new `/tmp/loklm-owner-<random>-...` fixture root,
randomly named/labeled containers, an internal network, independent A/B state
and vault directories, and generated protected CouchDB/encryption/API secrets.
Only this fixture tree and the fixed public driver are bind-mounted. There are
no host ports and no production vault/database/secret arguments.

The evidence directory must be a new path under an existing canonical parent.
It receives a nonsecret ownership ledger **before** resource creation, with
exact generated names, labels and admitted IDs for recovery. Reports retain
operation exit codes, times, output sizes/hashes and the driver's bounded
synthetic structured diagnostics. Raw settings, Docker inspect environments,
CLI logs, credentials, passphrases and tokens are never printed or retained in
evidence. Synthetic consent/revision/hash receipts are retained where needed.

Each running service has 0.5 CPU: maximum simultaneous allowance is 2 CPUs
(CouchDB, A, B, Rust). Memory limits are 512 MiB, 1 GiB, 1 GiB and 2 GiB
respectively, with equal swap limits, PID bounds and bounded Docker log rotation.
CLI/Rust roots are read-only; UID/GID1000 state/vault mounts are writable only
where needed. Owner socket tmpfs is 0700 UID/GID1000; B's shared receipt mount is
read-only. The official CouchDB entrypoint retains its normal capabilities and
disposable writable image/anonymous volume; no production volume is mounted.

## Actual phases and assertions

1. Create a synthetic CouchDB database/security policy and independent settings
   with official `init-settings`, while neither peer state has a live daemon.
   Enable upstream encryption with a generated passphrase. Run driver `seed`
   before daemons: only UUID-free historical Markdown exists.
2. Start A and B with `ENABLED=0`. Actual arrival of the exact historical bytes
   at B establishes functioning daemon replication before running `disabled` on
   both. Require unchanged historical bytes and no owner listener. The absent
   enabled-variable variant remains a separate gate; this test covers explicit0.
3. Stop/remove disabled A before enabling its sole owner against the same state.
   Run `initialize` and `create` exactly once. Initialization approves no history;
   creation writes ordinary BOM/CRLF/YAML Markdown without an ID and requires
   one real generated UUID with every other byte preserved.
4. Stop/start that same enabled A container, verify an observed changed process
   start timestamp, then run `restart` and B's `peer`. Require exact new-note and
   still-UUID-free historical bytes on B. Check actual bounded CouchDB documents
   exclude the synthetic note plaintext. `encrypt=true`, real peer readback and
   plaintext exclusion are the claim; absence alone is not cryptographic proof.
5. Copy the exact genuinely owner-enrolled new note into a separate synthetic
   admission snapshot. Run the real Rust `reconcile` once against that snapshot
   and fresh index, and close the process. Require one indexed source, chunks,
   zero embeddings. This is explicitly **not** a successful full-peer scan.
6. Reopen that same nonempty index in the real Rust service against full B's
   mirror, now containing the UUID-free history. Require whole-scan HTTP409,
   `last_error=reconcile_failed`, lexical-only/dense=false, readiness HTTP503,
   exact retained index status/generation and the original source row/hash/path.
   Neither input file may be rewritten. This proves preservation of a nonempty
   index rather than merely observing an empty index after refusal.
7. Only then run A's `historical` and B's `historical-peer`. The driver saves the
   exact historical proposal before one approval and refuses uncertain replay.
   Record its revision/hash/consent and require distinct generated IDs plus exact
   byte preservation. A complete Rust scan must now index precisely two sources;
   verify scoped lexical hits, original opening paths/hashes, readiness HTTP200,
   an unrelated-ID empty search and no embedding calls.
8. Create an ordinary binary attachment on A and require exact B bytes. Edit the
   generated note on B, require A readback and automatic Rust hash/search update;
   rename via B's watched filesystem and require stable UUID/new opening path;
   delete via B and require A disappearance plus removal from Rust retrieval.
   The historical source and attachment remain byte-identical on both peers.
   Actual private status must stay active, without pending/review/fault work.
   Repeat remote plaintext exclusion after the edit. No manual LiveSync chunk
   documents, CLI push against live state, seeded IDs or substitute DB are used.

## Grounded Rust protocol

These expectations come from current source, not inferred HTTP conventions:

- `native/crates/knowledge/src/main.rs`: `reconcile` is a one-shot command;
  `serve` first recovers the index, then starts a watcher/periodic worker and
  HTTP listener. Initial scan failure does not prevent the listener from starting.
- `src/files.rs`, `Vault::scan`: every Markdown note needs a valid `loklm_id`;
  UUID-free Markdown rejects the complete scan rather than being silently skipped.
- `src/index.rs`, `Index::reconcile`: `vault.scan()?` completes before source
  ingestion/deletion or successful-generation updates. `sources()` exposes
  `source_id`, `path`, `content_hash` and link metadata.
- `src/service.rs`, `reconcile`: gate contention returns429 before work;
  scan failure records generic `reconcile_failed` and returns409. Successful
  reconciliation returns200. `record_reconcile` clears process-local readiness
  on error, so `/v1/ready` returns503 with `ready=false`; successful reconciliation
  establishes200 readiness. `/v1/status` remains available independently.

Every returned opening URI must parse as `obsidian://open` with no URI path or
fragment and exactly one decoded `file` query parameter. Its value must equal
the returned source path, plus `#` and the final heading when the heading list is
nonempty. An empty final heading still contributes `#`, matching the Rust
formatter. Wrong paths/headings, duplicated file fields, additional fields,
malformed encodings and real URI fragments are rejected; an Obsidian prefix
alone is insufficient.

The runner retries only explicitly rejected429 reconciliation admission,
explicit429 read-only search admission, and read-only readiness/file/status
observations. All positive searches and both empty-scope assertions use the same
fixed-route search helper: at most80 attempts within20 seconds or the shorter
remaining fixture budget, with each socket timeout capped to the remaining
window. Every other HTTP status and every transport exception stops immediately.
It never retries an owner mutation, an uncertain driver call, or accepted HTTP
mutation after transport failure. Nonblocking stdin backpressure retains the
entire unsent suffix for the next writable event.
Parent resource scheduling remains necessary; this file grants no execution.

## Bounds, failure and cleanup

Default total runtime is1200 seconds (explicit allowed range120–1800), enforced
by a Linux timer as well as monotonic per-operation budgets. Docker client
commands have bounded process groups and combined4 MiB output. Driver phases
are capped at75 seconds over their own40-second polling deadline. HTTP requests
are local admitted container IPs only, with redirects/proxies disabled, five-
second socket timeouts and8 MiB responses. The global timer also bounds slow
reads. All failure exits proceed to an additional bounded120-second cleanup.

Killing a Docker exec client alone does not stop its remote process: cleanup
therefore stops/removes its exact owned container after checking its label/name/
ID. No new work follows a timeout. Cleanup never uses broad prune or service
commands. It removes only the exact owned empty network and verified temporary
root; if cleanup cannot be confirmed, it reports failure and retains the private
root with mode0700. SIGKILL/host failure cannot run Python cleanup: the durable
ownership ledger is for coordinator recovery, not a claim of automatic recovery.

Reports distinguish external CLI/socket/file/index acceptance from untested
same-process settings suspension and write-success/lost-receipt fault injection.
Those remain explicit `false` fields and require the separate reviewed harness.
No Obsidian UI, Unraid device, GPU or dense retrieval claim is made.

## Manual testing

The focused pure protocol tests passed: **15 tests, 0 failures, 0.009 seconds**
using `python -B -m unittest discover -s deploy/knowledge -p
test_note_owner_actual_protocol.py` on Windows. They cover exact
Unicode/path/heading URIs (including empty headings),
wrong/duplicate fields, fragments and malformed encodings; successful429 retry,
immediate non429/transport failure, time/attempt bounds, empty search results and
rejection of a wrong opening despite a matching source ID/path/hash. Subprocess,
Docker and fixture allocation are forbidden by mocks; fake clocks avoid real
sleeps. Linux process-group execution/cleanup and actual service behavior remain
unrun. The repeatable lightweight test command is:

```sh
python3 -B -m unittest discover -s deploy/knowledge -p test_note_owner_actual_protocol.py
```

1. First finish actual opt-in image tsc/Vite and content/provenance review. Record
   three immutable local IDs. In the scheduled Linux Docker slot, choose a fresh
   evidence directory and invoke from this checkout (placeholders must be
   replaced with the reviewed IDs; the runner refuses placeholders/tags):

   ```sh
   python3 -B deploy/knowledge/test_note_owner_actual.py \
     --owner-image sha256:<owner-id> \
     --couch-image sha256:<configured-couchdb-id> \
     --knowledge-image sha256:<rust-knowledge-id> \
     --evidence-dir /tmp/loklm-owner-evidence-<unique> \
     --limit-seconds 1200 --execute-synthetic-owner-acceptance
   ```

2. Inspect the initial ownership ledger. Require only fresh labeled resources,
   no host ports, UID1000 private socket mount, disabled B and distinct state.
   The runner must reject an existing evidence directory, mutable image tags,
   changed driver/module bytes, or uncertain owner effects without replay.
3. Require all ordered driver phases and the explicit nonempty-index409/503
   refusal **before** historical consent, followed by two-source200 acceptance.
   Examine generated IDs, consent metadata, exact content hashes, edit/rename/
   delete assertions and attachment hash. A skipped phase is not success.
4. Require terminal report success only for its declared external scope and
   `cleanup.complete=true`. Confirm owned resources closed; inspect the ledger
   if interrupted. Preserve redacted failure evidence and open same-process
   settings/uncertain-effect gates. Never reinterpret a failed image build or
   partial fixture run as interoperability acceptance.
