# CouchDB 3.5.0: preserve unanimous security authorization denials

**Packaged candidate validated: production compilation, 13 helper assertions,
17 packaged HTTP checks and 38 gateway/encrypted LiveSync checks passed. No
production adoption.** See [PACKAGED_VALIDATION.md](PACKAGED_VALIDATION.md) for
the actual local image identity and [VALIDATION.md](VALIDATION.md) for the prior
overlay/source gates, failed attempts and remaining limits.
Nothing here changes the default accepted image/config, default Compose files,
gateway, credentials, replication configuration or production policy. The
separately named local candidate image and optional override are documented in
PACKAGED_VALIDATION.md; neither has been activated as the default deployment.

## Observed failure and pinned source

The parent-owned report `../reports/couchdb-authorization-20261121-005.json`
records HTTP 500 `error/no_majority` for authenticated non-admin `_security` PUT.
Its request ID `9374b2c2c1` correlates with both shard logs returning
`{forbidden, <<"You are not a db or server admin.">>}`. Policy remained unchanged;
the server-administrator positive control returned 200. The HTTP status gate
remains failed. The report's synthetic resources were removed.

Upstream tag `3.5.0` resolves via annotated tag
`d3d0bf7d5aa3d1a31c21584ac09a75980fbe54bb` to commit
`11f0d36438afef9f2d30b4192d709feed908046e`. `source-pin.json` records exact
download URLs and SHA256 values for the two source files and original LICENSE /
NOTICE, retained under `upstream/`. GitHub tag metadata and HTTPS file identity
were inspected; this is not independent local PGP or packaged-binary attestation.

Source chain at that exact commit:

- [couch_db:set_security and check_is_admin](https://github.com/apache/couchdb/blob/11f0d36438afef9f2d30b4192d709feed908046e/src/couch/src/couch_db.erl)
  enforce authorization before a security mutation.
- [fabric_db_meta](https://github.com/apache/couchdb/blob/11f0d36438afef9f2d30b4192d709feed908046e/src/fabric/src/fabric_db_meta.erl)
  logs and discards failed shard replies, then applies its successful-write quorum.
- [chttpd_db](https://github.com/apache/couchdb/blob/11f0d36438afef9f2d30b4192d709feed908046e/src/chttpd/src/chttpd_db.erl)
  throws the returned failure, and
  [chttpd error_info](https://github.com/apache/couchdb/blob/11f0d36438afef9f2d30b4192d709feed908046e/src/chttpd/src/chttpd.erl)
  maps the original `forbidden` and `unauthorized` tuples to 403 and 401.

The startup single-node warning is not the cause established by this request's
logs. Changing n/q, granting the member administrative privileges, or translating
arbitrary 500s in Nginx would not repair this response propagation defect.

## Exact patch boundary

`security-denial.patch` changes only `src/fabric/src/fabric_db_meta.erl` and
`src/chttpd/test/eunit/chttpd_security_tests.erl`. Complete review copies are in
`patched/`; `patch-manifest.json` contains original/patched/patch hashes.

The fabric accumulator records explicit binary-reason `forbidden`/`unauthorized`
replies keyed by worker identity. Only when the existing majority check fails,
no shard has succeeded, every scheduled worker is accounted for, and every
recorded denial is identical, does the result return that original tuple.
The tuple is not wrapped in `{error, ...}`, which would lose HTTP mapping again.

This deliberately conservative change fixes the two unanimous denials observed
in report 005. A missing worker, maintenance response, generic failure, mixed
denial reasons, partial write or incomplete ring retains existing quorum/error
semantics. Existing early quorum success is unchanged. This does not add atomic
security updates, repair divergent shard policies, or promise 403 for a mixed
failure during an outage. It does not fail fast while other writes are pending.

The lower-level authorization checks remain intact. No synthetic clustered-handle
admin check is added to the HTTP handler: that handle does not contain the actual
security object and could incorrectly reject legitimate database administrators.

## Regression coverage

Thirteen embedded EUnit assertions passed against the actual result/denial helpers:
unanimous forbidden/unauthorized, missing worker, differing denial type/reason,
partial writes, no authorization evidence, zero workers, successful complete
ring, incomplete ring, duplicate worker replies, timeout and malformed-policy
exclusion. These are helper-level checks, not distributed runtime proof.

Five additions to the upstream HTTP security suite are prepared but unrun. They
exercise a real attempted
policy change: authenticated member gets 403 with unchanged policy; anonymous
gets 401 with unchanged policy; server administrator, database administrator by
role, and database administrator by name can each write and read back the new
policy. Named-admin setup explicitly clears admin roles. Existing malformed
policy cases and their existing expectations remain unchanged.

No expected positives were weakened to make a negative case pass. The established
local probe remains strict and unchanged; it currently pins the original image.
It cannot validate a newly built candidate without a separately reviewed,
explicit candidate-image boundary.

## Source verification

From the LokLM release checkout:

```powershell
python deploy/knowledge/couchdb-auth-patch/prepare.py
git apply --check --directory=deploy/knowledge/couchdb-auth-patch/upstream deploy/knowledge/couchdb-auth-patch/security-denial.patch
```

`prepare.py` performs no download/build/test. Its default only verifies originals
and deterministic output. Explicit `--write` regenerates artifacts inside this
directory from checked originals and the two test fragments. Source provenance
hashes are independent from the historical container image digest.

## Manual testing

These are reproducible validation steps; the completed bounded compiler/helper
and separate Python HTTP candidate results are in VALIDATION.md. The full
upstream HTTP EUnit suite remains unrun. New runtime executions need scheduling.

1. Use a disposable official CouchDB checkout at the exact commit above, with its
   existing approved Erlang/build dependencies. Verify the two source hashes,
   run `git apply --check` and apply only `security-denial.patch`. Inspect the diff;
   only the two declared upstream files should change.
2. Build using the upstream pinned build configuration, then run the fabric
   suite (`make eunit apps=fabric suites=fabric_db_meta`) and HTTP suite
   (`make eunit apps=chttpd suites=chttpd_security_tests`). These commands follow
   upstream Makefile selectors but remain unexecuted here. Preserve full output;
   compiler failure or an unexpected assertion failure stops acceptance.
3. In a separately reviewed disposable candidate image, replay the established
   synthetic direct-backend fixture. Confirm member PUT returns actual 403 and
   the original policy survives, wrong/anonymous credentials return 401, and
   legitimate database/server administrators can change and restore policy.
   Preserve original report 005 and label the new candidate by image/source hash.
4. Exercise the missing/mixed-worker and partial-write tests. They must retain
   `no_majority`; an incomplete successful-write ring must retain `no_ring`.
   A generic backend failure must never be relabeled authorization denial.
5. Only after direct-backend acceptance, repeat the existing isolated gateway and
   encrypted LiveSync note/attachment fixture. Preserve the gateway admin-route
   restriction. Real Unraid/Obsidian device enrollment remains a separate gate.

## Remaining limits

There is no image build, production deployment or upstream acceptance claim.
The passing local candidate is a read-only BEAM overlay, not a new accepted
release image. Verify packaging, upstream HTTP tests and LiveSync integration
before selecting a production runtime. The original patch-manifest's
UNCOMPILED_UNRUN field records its source-generation checkpoint; current actual
validation is separately bound to those same source hashes in VALIDATION.md.
