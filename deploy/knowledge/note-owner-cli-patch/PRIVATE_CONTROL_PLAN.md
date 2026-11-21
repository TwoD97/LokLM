# Private operator channel — review before implementation

The current slice implements only `dispatchOwnerControl` and the in-process `noteOwnerControlHost` boundary. No socket, network listener, second process opening PouchDB, secret, or deployment default has been added. The actual daemon remains operator-incomplete until this transport and its fixture are reviewed and implemented.

## Proposed local authority

Use one Unix domain socket at a fixed deployment-owned path such as `/run/loklm-note-owner/control.sock`, outside the mirrored vault and readable settings directory. Provision its parent as mode `0700`, owned by the existing sidecar UID. Before binding, `lstat` every configured parent, reject symlinks/non-directories/wrong UID or group/other permissions, and require the socket path to be absent. Set a process-local restrictive umask during creation or bind within the already-private directory, then verify mode `0600` and socket type. Refuse an existing socket; do not delete a possibly active owner's socket to recover startup.

Authentication is the OS permission boundary of that owned directory/socket. Node's ordinary Unix server API does not provide a portable per-request peer-UID check, so do not claim a stronger peer-credential protocol. Processes running as the same sidecar UID, and host root, are trusted operators. Do not mount the socket into unrelated containers or expose a TCP proxy. A future helper may send one request through `docker exec` as the sidecar UID, but must not open the database itself.

Retain the socket's device/inode from creation and remove it on graceful shutdown only if it is still that same owned socket. Do not recursively remove the directory. A subsequent operator may explicitly diagnose/remove a stale socket; startup never guesses. The deployment must enable only one enrollment authority. `_local` CAS and process ownership do not prove absence of an offline or independently configured authority.

## Bounded protocol

One UTF-8 JSON request per connection, at most 65,536 bytes and one terminating newline, with a short read deadline and bounded concurrent accepted connections (suggested four). Serialize mutating operations through the existing controller. Enforce a one-MiB response bound before write, use fixed safe error codes, and never return stack traces, settings, passwords, note bodies, tool arguments or provider errors. Close oversized/malformed/multiple-request connections without mutation. No request may name a module path, socket path, database, filesystem destination, or force flag.

Actions already implemented in the pure dispatcher:

1. `status`: count-only current state; never claims peer delivery or Rust-index readiness.
2. `preview`: selected authority/vault, baseline sequence and consent digest for new arrivals. This performs no note/state writes.
3. `initialize`: explicit exact preview digest; optional initial historical proposals require their own exact digest. Missing state on ordinary restart stays `initialization_required`.
4. `review`: at most 16 pending rows and 16 review rows per page, plus at most one inventory issue; paths, revisions, content hashes and review digests only. Unknown target identities fail admission and identify a bounded reason/path here; non-target exclusions follow the existing target policy.
5. `review_action`: `dismiss`, `clear`, `retry`, or `reflect`, each bound to the current row digest; retry also binds fresh exact revision/content metadata. No automatic retry of uncertain note writes.

Historical approvals currently accompany explicit initial activation. A separate later historical-preview/approval batch command is still needed for an already initialized authority; do not substitute `retry` for arbitrary historical enrollment or initialize again. A settings-application error deliberately leaves the controller paused; explicit repair/restart is required, not an automatic success retry.

## Required channel tests before deployment

1. Test wrong UID/mode, symlink parents, preexisting sockets, oversized/partial/multiple requests, timeout and concurrent connection bounds in a disposable owned directory.
2. Start disabled: no socket, module import, timer or enrollment. Enable one authority: expose preview but do not initialize automatically.
3. Obtain preview and initialize via the same live owner; mutate baseline revision or selected vault between steps and confirm refusal. Restart with absent/corrupt/copied state and confirm no new baseline.
4. Exercise exact review/dismiss/retry/reflection digests and confirm raw contents never appear in status, errors or logs. A stale digest must perform no write.
5. Stop during a dispatched enrollment/settings operation, await owned work, verify socket cleanup by inode and preserve uncertain intent for read-only recovery.

These are proposed acceptance steps, not executed tests. The current Node tests exercise the pure dispatcher/controller only.
