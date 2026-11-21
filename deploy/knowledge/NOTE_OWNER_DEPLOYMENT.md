# Opt-in same-owner LiveSync integration

This is source preparation, not an accepted image or note enrollment deployment.
The base `compose.yaml` is unchanged. `LiveSync.Dockerfile` keeps the original
`build` stage, upstream revision, node image digest and combined npm install/build
command intact so an existing matching build layer can be reused. The final
`baseline` stage remains the default image and copies only original CLI outputs.
Its workdir, user, entrypoint and daemon command match the prior image.

**BuildKit is required for build-work isolation.** It skips stages outside the
selected target's dependency graph. A legacy builder can execute preceding
unused owner stages even though the final image is baseline; do not describe
legacy-builder behavior as unchanged. No image build or service invocation ran
for this source slice; the later read-only Compose check is recorded below.

## Explicit owner branch

The separate `note-owner-build` stage starts from the original `build` stage.
It copies only the pinned patch applicator and shim, verifies both exact
upstream files before applying, then runs these two blocking commands in order:

```text
npm run check -w self-hosted-livesync-cli
npm run build -w self-hosted-livesync-cli
```

The pinned CLI defines `check` as `tsc -p tsconfig.json` and `build` as
`vite build`; a Vite success does not establish type-check success. The owner
runtime target copies that branch's CLI/node_modules/license plus exactly 13
production owner `.mjs` modules and the three sibling identity/YAML files.
Tests, source reports and arbitrary module paths are excluded. The YAML loader
retains the existing `/app/node_modules/yaml` package and its checked adjacent
`yaml-provenance.json`. No dependency, lockfile, shim or patch source is changed.

The fixed shim path is `/app/note-owner/daemon.mjs`. Check the eventual emitted
`dist/index.cjs` preserves a usable native dynamic import for that file URL,
and that the sibling ESM files retain their relative paths and provenance.
No second process opens the database: the hook receives the CLI's existing
services, physical database owner, selected vault and file-access modules.

## Build and Compose commands — separately scheduled gates

After an explicit build slot, use the existing cache without introducing a new
network download implicitly (from repository root, POSIX shell):

```sh
DOCKER_BUILDKIT=1 docker build --network=none \
  --target note-owner --file deploy/knowledge/LiveSync.Dockerfile \
  --tag loklm-livesync:1.0.51-note-owner deploy/knowledge
```

This command has not run. If required base/dependency cache is missing, stop and
review that prerequisite rather than silently enabling network access. Runtime
Compose CPU/memory settings do not bound Docker build workers; the build needs
its own supervised resource window. Record complete tsc and Vite outcomes,
source/patch/runtime hashes, unchanged upstream lock, image digest and actual
Node/libuv/YAML identities. A failing owner type-check stays failed. Compare
the original unpatched `build` stage with the same exact workspace `npm run
check` in a separately scheduled disposable container to distinguish baseline
upstream errors from new shim errors; do not remove or bypass the owner gate.

The optional overlay selects the distinct image and explicit `note-owner`
target. Configure policy values in the existing deployment environment:

- `LOKLM_NOTE_OWNER_AUTHORITY`: one canonical lower-case UUID for the sole
  authority. The shim validates it; Compose requires a nonempty value.
- `LOKLM_NOTE_OWNER_FUTURE_ARRIVALS`: explicit `0` or `1`, validated by the shim.
- `LOKLM_UID`/`LOKLM_GID`: the sidecar user, default `1000:1000`. The private
  tmpfs uses these same values, not an independently hard-coded owner.

During configuration validation, render the merged result:

```sh
docker compose -f deploy/knowledge/compose.yaml \
  -f deploy/knowledge/compose.note-owner.yaml config
```

Use synthetic environment files for acceptance. Rendered Compose may contain
existing CouchDB credentials: do not paste or commit the complete output.
Inspect only bounded redacted structural results. Require both the inherited
`/tmp` mount and `/run/loklm-note-owner`, the latter mode `0700`, correct numeric
UID/GID, size 1 MiB and `noexec,nosuid,nodev`. Verify the existing readonly root,
vault/state mounts, private network, resource limits and health dependency are
retained. Static YAML tests do **not** prove Compose merge behavior.

Only after image/merged-configuration acceptance, a separately granted synthetic
runtime can use `up --no-build --pull never livesync` with those two files and a
unique project. The base `setup` service remains on its original image; it does
not initialize owner state. No TCP port is added, and the socket is not mounted
into another service. A same-UID operator uses `docker compose ... exec -T
livesync node /app/note-owner/control-client.mjs` with one bounded JSON/LF request
on stdin. Status/preview are not initialization. Initialization needs the exact
current consent digest; do not provide an automatic initializer or retry an
uncertain mutation. Policy IDs are not passwords; no new secret is required.

## Disabled policy and lifecycle gate

Without the overlay, the base image contains no owner patch/runtime. In the
owner image, `LOKLM_NOTE_OWNER_ENABLED` absent or `0` returns from the shim before
runtime import, timers, socket or state operations. The lightweight composition
WeakMap registration still occurs; this is not a claim of zero executed code.
Verify ordinary startup, settings changes and unload for both disabled forms.
Invalid policy values must fail without initializing owner state.

The runtime lifecycle correction is independently owned and must be validated
before the image gate: database readiness alone does not imply the application
is unsuspended. Cached upstream `applySettings()` can return normally without
`onResumed` when `isSuspended()` is true. Its lifecycle aggregates can also stop
at earlier failures. Require the corrected owner admission checks and regression
evidence; do not infer successful full lifecycle realization from a normal
method return or from one callback. This deployment slice changes none of those
runtime files. Its current source and synthetic evidence are recorded in
[`note-owner/LIFECYCLE_ADMISSION.md`](note-owner/LIFECYCLE_ADMISSION.md) and
`note-owner/lifecycle-admission-validation.json`; actual CLI composition remains
a separate gate.

## Source checks and remaining acceptance

```sh
python -B deploy/knowledge/test_note_owner_deployment.py
```

Eight host checks passed using the existing PyYAML installation: default stage
reachability and pins, original combined cache layer, patch/check/build order,
runtime startup configuration, explicit relative-import closure and YAML
provenance inclusion, overlay policy/surface, custom UID/GID mapping, unchanged
base mounts/policy and disabled fixed-module boundary. These are source checks;
no tsc, Vite, image, Compose, socket, vault or peer operation was run by them.
The separate actual socket fixture proves its declared transport cases only.
An additional read-only check compared all 76 declared YAML files in the existing
public package cache against the unchanged provenance: YAML 2.9.0 matched, with
provenance SHA256
`f2285ebd89c780bb60cb6b381477db524f30934a6739a2b646cda8930722215d`.
No package import or execution occurred; the built image must verify its own copy.

The separately scheduled actual Compose configuration check completed five cases
in 2.195 seconds. It used an explicit temporary synthetic `--env-file` and
`--project-directory`, never the deployment's real `.env` or secret contents.
Baseline configuration retained only `/tmp` and its original image. The owner
overlay retained `/tmp` and added the private socket tmpfs, with matching
`1000:1000` and separately `1234:4321` service/mount ownership. Readonly root,
zero ports, two existing volumes, private network and healthy CouchDB dependency
were retained. Missing authority and missing future-arrivals policy each exited
1. Only redacted structural JSON was retained at
`C:/Users/denys/AppData/Local/Temp/loklm-owner-compose-validation-61b1f5f6fba941beb2cdf88e7e55ad8b.json`.
Dockerfile SHA256 was `85d424159cbb7181d82abf140cc4fef5c1ac3ca1681782b33fc63c6a3db0bf61`,
overlay SHA256 `b57202fab5cedb351da552a3901e5512db5f694088ef9a02b4c696737454c495`.
No daemon query, image build, container or service start occurred. Mounted
filesystem permissions, tsc/Vite, image contents and actual note behavior remain
unproved by this configuration check.

## Manual testing

1. Run the eight host checks. In a supervised BuildKit slot, build the explicit
   owner target with cached/offline prerequisites. Both tsc and Vite must pass;
   inspect emitted CJS and all fixed runtime files. Preserve errors and compare
   unpatched type-check results if necessary. Confirm the default target remains
   baseline and has no owner patch or modules.
2. Render a unique synthetic Compose project with the opt-in overlay; verify
   both tmpfs mounts, matching configured user/UID/GID and no new ports. Start
   only its prebuilt images. Test the owner image with enabled absent and `0`:
   ordinary UUID-free note synchronization must preserve exact bytes, with no
   owner state, socket or timer. Invalid enabled/authority/arrivals values must
   refuse owner admission.
3. Use two independent synthetic peers and one owner authority. Start enabled
   with missing state, call preview, then explicitly initialize its exact digest.
   Before approval, no note/state mutation is allowed. Create a new human-named
   Markdown note without `loklm_id`, with ordinary YAML and a binary attachment.
   Require exactly one UUID insertion, byte preservation outside that insertion,
   confirmed local binary mirror, encrypted peer-B readback and real Rust index
   admission. Existing `test_livesync.py` seeds a UUID and does not prove this gate.
4. Restart the same owner: retain the original baseline and UUID. Test edit,
   rename/delete, historical UUID duplication, same-path recreation, offline
   conflict and reflection skipped by unsynced local edits. Preserve branches
   and bounded review diagnostics; never force overwrite or claim peer delivery
   from a local receipt. Missing/copied/corrupt state must not silently initialize.
5. Suspend or mark unconfigured with a still-ready DB, skip an earlier lifecycle
   callback, overlap settings calls, and stop during in-flight reflection.
   Expect no new enrollment, preserved upstream results, completed owned drains
   and no stale reactivation after unload. Confirm private socket cleanup and
   no second database owner. Inspect new/retained note bytes on both peers and
   Rust readiness separately before declaring end-to-end acceptance.

## Cached build-stage preflight, 21 November 2026

[Separate preflight evidence](evidence/note-owner-build-preflight-20261121.json)
records two unsuccessful attempts against source `dcf5b184`. The eight passing
source checks and five actual synthetic Compose configuration cases above remain
separate evidence; neither attempt establishes a compiler-stage or owner image.

The first attempt began at 17:45:08 UTC under the default WSL user and stopped
at Docker socket permission denial in 0.966 seconds, before build invocation.
`docker buildx inspect default` returned 0 despite reporting an error; image
history returned 1. Exit status alone was therefore insufficient. The original
report is retained with its hash in the committed evidence.

The retry used the authorized root WSL context and targeted only the original
`build` stage, with `--network=none --pull=false` and a 120-second total bound.
Its tool response became unavailable at context handoff. On recovery its new
evidence directory was empty: no live session ID, build log or supervisor report
was available. Actual build start, progress, bound enforcement and completion
cannot be established. The recovered process inventory showed no owned build or
supervisor; no retry followed, and the resource slot was released.

Read-only recovery observations at 17:48:31 UTC recorded WSL boot ID
`eeab3750-4638-4151-a38a-d8f99099c730`, Docker daemon ID
`dd68784e-3017-4c12-b5a6-e15883000b0a`, and dockerd start time 18:48:13 local
(Europe/Berlin, 17:48:13 UTC). Existing HA container
`06a7ef96aa418db0f12d50f73a8807778dbeead81c1a182e409ac0866ce512f5`
reported `StartedAt=2026-11-21T17:48:16.040821359Z` and `RestartCount=0`.
The cause of this startup/interruption is unproven. The unchanged container ID
and zero restart count do **not** establish unchanged uptime. No service or
container mutation was performed after these observations.

The next build gate still needs a fresh supervised attempt with retained
precheck, live-process and terminal evidence. Actual tsc/Vite, fixed-module image
contents and synthetic two-peer owner behavior remain open. This appendix was
written from retained files only, without further WSL/Docker queries or retries.
