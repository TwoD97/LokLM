# Private operator channel — code candidate, runtime acceptance pending

The next separate slice now implements `socket-policy.mjs`, `socket-protocol.mjs`, `socket-server.mjs` and `control-client.mjs`, bound by the explicit owner daemon start. The isolated Linux transport fixture has run; the composed CLI owner listener has not been accepted. Deployment defaults remain unchanged. No second PouchDB process or new secret is introduced. The actual daemon remains unaccepted until the transport, real CLI and encrypted-note fixtures pass.

## Proposed local authority

The fixed endpoint is `/run/loklm-note-owner/control.sock`, outside the mirrored vault/settings directory. Provision its parent as mode `0700`, owned by the sidecar UID. `lstat` rejects symlinks/non-directories/untrusted ownership or group/other write permissions in ancestors; root-owned `0755` `/` and `/run` are valid. The designated parent must be exactly owned `0700`, and the socket must be absent. Bind inside that protected directory, chmod the created owned socket to `0600`, then reverify directory identities and socket identity/type/owner/mode before admitting requests. Refuse an existing socket without deleting it.

Authentication is the OS permission boundary of that owned directory/socket. Node's ordinary Unix server API does not provide a portable per-request peer-UID check, so do not claim a stronger peer-credential protocol. Processes running as the same sidecar UID, and host root, are trusted operators. Do not mount the socket into unrelated containers or expose a TCP proxy. A future helper may send one request through `docker exec` as the sidecar UID, but must not open the database itself.

Node owns native socket unlink on close. The implementation performs no manual unlink or recursive deletion and does **not** claim inode-checked native cleanup: the reviewed libuv close path unlinks its stored pathname. The protected directory trusts the sidecar UID and root, so a same-UID/root replacement race is outside that protection; pre/post identity diagnostics do not prevent native unlink. A subsequent operator may explicitly diagnose a stale path; startup never guesses or rebinds. The deployment must enable one enrollment authority; `_local` CAS does not prove absence of an independent peer authority. [Node 22 IPC lifecycle](https://nodejs.org/docs/latest-v22.x/api/net.html#identifying-paths-for-ipc-connections), [reviewed libuv close source](https://github.com/libuv/libuv/blob/v1.51.0/src/unix/pipe.c#L167-L180).

## Bounded protocol

One fatal-UTF8 JSON request per connection, at most 65,536 total bytes including exactly one terminal LF, buffered until peer EOF. Never dispatch on the first newline. The absolute read deadline is five seconds. Four admission slots remain reserved through both socket closure and dispatch completion, preventing disconnected-client queue growth. Responses are bounded to one MiB, with a five-second write deadline, fixed safe codes and no raw errors/note bodies. The client half-closes its write side, waits up to 30 seconds and never retries an uncertain result. Requests cannot select module/socket/database/filesystem destinations or force flags.

Actions already implemented in the pure dispatcher:

1. `status`: count-only current state; never claims peer delivery or Rust-index readiness.
2. `preview`: selected authority/vault, baseline sequence and consent digest for new arrivals. This performs no note/state writes.
3. `initialize`: explicit exact preview digest; optional initial historical proposals require their own exact digest. Missing state on ordinary restart stays `initialization_required`.
4. `review`: at most 16 pending rows and 16 review rows per page, plus at most one inventory issue; paths, revisions, content hashes and review digests only. Unknown target identities fail admission and identify a bounded reason/path here; non-target exclusions follow the existing target policy.
5. `review_action`: `dismiss`, `clear`, `retry`, or `reflect`, each bound to the current row digest; retry also binds fresh exact revision/content metadata. No automatic retry of uncertain note writes.

Historical approvals can accompany initial activation. The later `historical_preview` and `historical_approve` actions now support one to sixteen explicitly selected original-baseline notes with current revision/hash consent; see [HISTORICAL_ENROLLMENT.md](../note-owner/HISTORICAL_ENROLLMENT.md). Do not substitute `retry` for arbitrary historical enrollment or initialize again. Their source-dispatch tests pass; actual compiled daemon execution remains pending. A settings-application error deliberately leaves the controller paused; explicit repair/restart is required, not an automatic success retry.

## Required channel tests before deployment

1. Test wrong UID/mode, symlink parents, preexisting sockets, oversized/partial/multiple requests, timeout and concurrent connection bounds in a disposable owned directory.
2. Start disabled: no socket, module import, timer or enrollment. Enable one authority: expose preview but do not initialize automatically.
3. Obtain preview and initialize via the same live owner; mutate baseline revision or selected vault between steps and confirm refusal. Restart with absent/corrupt/copied state and confirm no new baseline.
4. Exercise exact review/dismiss/retry/reflection digests and confirm raw contents never appear in status, errors or logs. A stale digest must perform no write.
5. Stop during a dispatched enrollment/settings operation, await owned work, verify socket cleanup by inode and preserve uncertain intent for read-only recovery.

Synthetic tests exercise injected filesystem/network/timer boundaries, EOF framing, permissions, bounds, close draining and terminal listener failure. Separately, the reviewed isolated Linux transport fixture now passes eight actual tests with Node22.23.5/libuv1.51.0; [its acceptance record](../note-owner/ACTUAL_SOCKET_ACCEPTANCE.md) preserves the first failed fixture assumption and exact scope. Host Node24 checks alone are not the runtime identity evidence. The real CLI/PouchDB/peer feature remains unaccepted.
