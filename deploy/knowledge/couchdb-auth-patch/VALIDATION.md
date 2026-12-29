# Isolated candidate acceptance, 2026-11-21

The later packaged-image gate is now complete in
[PACKAGED_VALIDATION.md](PACKAGED_VALIDATION.md). This document preserves the
earlier overlay/source validation boundary rather than relabeling that artifact.

**Passed in this earlier gate: production compilation, 13 actual helper EUnit
checks and 17 synthetic direct-backend HTTP checks.** The separate packaged
candidate has since passed its own17 HTTP and38 gateway/LiveSync checks; see
PACKAGED_VALIDATION.md. Neither artifact has been adopted in production.

All Docker operations used the exact existing image
`sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9`.
No image pull/build, system package install, GPU/model, HA or production service
operation occurred. Compiler containers had network disabled, CPU2/1GiB/128 PID
limits; HTTP candidate had one CPU/1GiB/256 PIDs and a disposable bridge with one
ephemeral loopback-only published port. Each owned container was removed; the
HTTP candidate's volume and network were also removed. The compiler source/output
cache in task-owned `/tmp/loklm-auth-compile-*` remains as diagnostic material.

## Bound source and artifacts

- CouchDB source commit: `11f0d36438afef9f2d30b4192d709feed908046e` (3.5.0).
- Patch: `7616d7de3444472858da57a6b9796832c2c35012c3bacaf1ca25600141e8c35d`.
- Patched fabric source: `864eb8961e9aeff293c20af8432c1926e70e3bbdec6dfebbb412ae723a2edeac`.
- Production BEAM: **5220 bytes**,
  `c79616939bd48e0269dcabfe6949038be533fa5bee79939264067cc9583c73bc`.
  Retained at `evidence/production/fabric_db_meta.beam`.
- Original probe remains byte-identical:
  `546cfcfa5f81f89634afed1f8289ada3f20d7a4c9deca3f3daf85d45dfff9a85`.
- `candidate-fixture-provenance.json` binds the separate derived fixture; it adds
  an explicitly verified read-only production BEAM overlay and stricter cases.

Production compilation used the cached image's compiler 8.4.3.2 on its own OTP26
runtime, with warnings-as-errors and no TEST definition. It emitted no warning.
Export inspection showed exactly `get_all_security/2`, `set_purge_infos_limit/3`,
`set_revs_limit/3`, `set_security/3`, and the two standard `module_info` exports.
The clean VM checked that the CouchDB application was not running.

## Actual helper execution

Successful report:
`evidence/loklm-auth-compile-fa9a4b32b5e84d8bb12ee8ae356b5edc.json`.

The image's EUnit lookup returned `{error,bad_name}` and its stdlib assert header
was present. Downloaded only the approved EUnit2.9 source/header/app/version and
license files from exact official OTP commit
`f607645b971572b03f9f45551b1804f41fac8fa7`; every URL, size and SHA256 is in the
compiler report. Sources/license are retained in `test-dependencies/eunit-2.9`,
with `evidence/retained-artifacts.json` recording their verified hashes. The
generated app file replaces only `%VSN%` with `2.9`. No host OTP was installed.

Compiled EUnit with the same image compiler into an isolated test directory, then
compiled the actual patched fabric module with TEST and warnings-as-errors into
a separate directory. EUnit executed all 13 assertions and passed in 0.045s.
They include unanimous forbidden/unauthorized, missing/mixed responses, partial
writes, no denial evidence, zero workers, successful ring, incomplete ring,
duplicate worker replies and excluded generic/malformed-policy errors.

One upstream EUnit dependency warning is explicitly retained:
`eunit_test.erl:405` has unused `id/1` under NOTEST. It was printed, not suppressed;
the patched production and test modules remained warning-free under strict
compilation. This does not establish a warning-free full upstream dependency set.

## Actual HTTP candidate

Successful report: `evidence/candidate-http-002.json`, **17/17 checks**.
The fixture verified source/production-BEAM hashes from the accepted compiler
report. It created the exact base-image container stopped, verified a read-only
mount at `/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam`, copied that file
out and verified its SHA256 before starting the service. Only the task-owned
candidate file was chowned to the image's verified couchdb account (5984:5984),
so the stock ownership-repair entrypoint could retain the read-only mount.

Observed results:

| Case | Actual HTTP/result |
|---|---|
| Authenticated ordinary member changes security | **403 forbidden**, exact policy unchanged |
| Anonymous / wrong credentials | **401**, exact policy unchanged |
| Server administrator | **200** |
| Database administrator by name, with no admin role | **200**, actual changed policy read back |
| Database administrator by role, with no named admin | **200**, actual changed policy read back |
| Ordinary member under either admin policy | **403**, exact changed policy unchanged |
| Final restoration | Original policy restored exactly |

This is a real CouchDB request path, not HTTP mocking or proxy response mapping.
It uses the separate Python fixture, **not** the upstream HTTP EUnit suite.
The historical unchanged-image report005 continues to record the original500.

## Retained failed attempts

1. `loklm-auth-compile-2664328f4f21403fa72fcf46196bfc57.json`: duplicate `ROOTDIR`
   and explicit `-root` caused `no_or_multiple_root_variables` before compilation.
   Corrected only the launcher; owned container removed.
2. `loklm-auth-compile-b2f433684f784a32847c2fcb365c0081.json`: production compiled
   successfully, but driver initially rejected the upstream EUnit NOTEST unused
   function warning. Corrected the driver to record dependency warnings; strict
   patched-module compilation unchanged. Both owned containers removed.
3. `candidate-http-001.json`: read-only root-owned candidate file was followed by
   immediate service exit and missing published ports, before HTTP requests.
   The next attempt used the image's account ownership only on this task-owned
   candidate and passed. Empty captured startup logs limit the first attempt's
   direct diagnostic detail. Its container/volume/network were all removed.

No production semantic failure was hidden or relabeled. All reports remain.

## Reproduction / Manual testing

These commands start disposable CPU/Docker work and require a scheduled slot.

1. In this directory, run `python prepare.py` and inspect the original/patch
   hashes. Under authorized WSL local Docker access, run
   `python3 run_candidate.py --run`. Expect a fresh accepted compiler report,
   warning-free production/test modules, 13 EUnit passes and compiler cleanup.
2. Run `python prepare_candidate_fixture.py`; confirm the original probe hash is
   unchanged. Run `python3 candidate_http.py --run --compile-report <fresh report>
   --output <fresh report path>`. Expect 17 passes and all three cleanup entries
   `removed`. Inspect member403/admin200 rather than only final boolean.
3. Inspect the read-only overlay/BEAM hash, raw request statuses, restored policy
   hash and sanitized scoped logs. The original report005 must remain unchanged.
4. The candidate-image packaging and gateway/encrypted LiveSync follow-up are now
   completed in PACKAGED_VALIDATION.md. Before production adoption, review that
   exact image and deployment separately. The prepared upstream HTTP EUnit suite,
   live multi-node outage behavior and real Unraid/Obsidian devices remain open
   gates; ordinary-note identity without manual UUID preparation is also separate.

Quorum failures currently have helper-level regression coverage, not a live
multi-node outage experiment. The conservative patch intentionally leaves mixed
authorization/outage results as quorum errors. No broad cluster consistency,
performance, production rollout or full Unraid completion claim follows.
