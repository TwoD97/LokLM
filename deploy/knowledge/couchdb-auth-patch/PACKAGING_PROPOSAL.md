# Optional packaged candidate: source prepared, build not run

**Historical proposal below has now been executed in the separately authorized
window.** [PACKAGED_VALIDATION.md](PACKAGED_VALIDATION.md) records the actual image
and passing packaged HTTP/gateway/LiveSync acceptance. Source-manifest null image
fields remain the pre-build input snapshot; closure evidence holds actual IDs.

The hot-overlay candidate passed 13 helper assertions and 17 HTTP checks. That
does not yet deliver a deployable image. `packaging/` now contains a concrete
optional multi-stage Dockerfile, compile driver, source/config snapshots,
licenses/notices and Compose override. **No image build or new runtime ran for
this proposal.** `package-source-manifest.json` has null candidate identity fields
until a separately approved build produces actual values.

## Exact intended artifact

Both stages start at the same immutable upstream base used by the default
Dockerfile:
`couchdb:3.5.0@sha256:1c0a30a54535377bc9ae23f42efb1ca4e92abe796f78ec98b768ac1d5874cc1b`.
Do not resolve a newer tag or pull anything. Verify this exact base is already
cached before the build; the successful overlay's local packaged image identity
is provenance, not permission to substitute another base.

The compiler stage uses that image's own Erlang compiler and matching headers,
checks their hashes, requires ERTS14.2.5.9/compiler8.4.3.2, and compiles from the
same absolute source path/options as the accepted isolated gate. The build must
reproduce BEAM SHA256
`c79616939bd48e0269dcabfe6949038be533fa5bee79939264067cc9583c73bc` with only the
original public exports. No EUnit or test BEAM enters the final image. A byte
mismatch stops the build for investigation rather than changing the expectation.

The final stage copies the byte-identical existing nonsecret config (SHA256
`9e48b0ef51abde3797976951b45e295528b25ecea752283ebd6f55232f74da50`) and the
recompiled production BEAM with **couchdb:couchdb ownership and mode0644**. This
preserves the stock entrypoint's ownership behavior without a writable runtime
overlay. LICENSE, NOTICE, modification notice, patch and provenance are retained
under `/usr/share/doc/loklm-couchdb-auth-candidate/`.

The build context is only `packaging/`, with a deny-by-default `.dockerignore`.
It never sends the repository root, deployment `.env`, reports, credentials,
vault or training files to the Docker builder. `prepare_package.py` verifies or
explicitly refreshes this narrow snapshot; a changed default config fails its pin
and requires review. Default Dockerfile/Compose/config remain unchanged.

## Proposed bounded build and identity capture

After review/scheduling, verify the source manifest and cached base, then use the
existing local builder only. It must support the Dockerfile's network-none RUN
and COPY ownership/mode syntax without pulling a frontend or creating a new
builder. No package/download step exists. Retain CPU2/memory constraints on the
builder where supported; Erlang itself is capped at two schedulers, one dirty CPU
scheduler, one dirty IO scheduler and one async thread. Stop rather than silently
creating an unbounded or network-enabled replacement builder.

Example command shape (not executed):

```sh
docker --host unix:///var/run/docker.sock build --pull=false --network=none \
  --iidfile <fresh-task-evidence>/candidate-image-id.txt \
  --tag loklm-couchdb-auth-candidate:<unique-reviewed-run> \
  <this-directory>/packaging
```

Record the **actual** resulting image ID/config digest from `--iidfile` and
`docker image inspect`, base digest, source/context/config/BEAM hashes and build
stdout. Verify the resulting image's config and BEAM bytes using a uniquely owned
stopped container before service startup. A local build may have no registry
RepoDigest: record that as absent, never invent one or equate it with image ID.
If a transportable artifact is needed, `docker save` the reviewed local image to
a fresh owned file and record that archive's SHA256; pushing is a separate action.

## Optional Compose override and real integration gate

`packaging/compose.candidate.yaml` changes only the couchdb image/build selection.
Paths are relative to the existing **first** `deploy/knowledge/compose.yaml`.
It requires explicit `LOKLM_COUCHDB_CANDIDATE_IMAGE` and forbids pulling. Its image
variable must be the reviewed locally available candidate, not the default
`loklm-couchdb:3.5.0` tag. Do not retag over that accepted default image.

Do **not** run this override against the real deployment environment. First use
the existing synthetic Compose fixture with a fresh unique project and private
temporary environment/CA/credentials/data paths, extending only its explicit
candidate-image boundary. Reuse its exact gateway and real upstream encrypted
LiveSync note/attachment tests. Preserve originals and report new candidate
image identity, not the overlay identity. In this isolated fixture:

1. Repeat direct member403/policy-invariance, anonymous/wrong401 and named/role/
   server-admin200 checks against the packaged BEAM (no bind override).
2. Repeat trusted/untrusted TLS and host checks, credentials/token/session/CORS,
   blocked gateway administrative routes and unchanged backend security policy.
3. Run actual upstream encrypted LiveSync note and attachment roundtrip, streaming
   heartbeat, restart and certificate renewal. Verify data content as well as
   statuses, then remove only the new synthetic resources.
4. Confirm old accepted image/config and original reports remain unchanged.

Only after those gates may the candidate be considered for a separate production
adoption review. Full upstream HTTP EUnit and live multi-node failure testing
remain distinct from the passing Python fixture/helper checks.

## Separate normal-note usability gap

Successful synthetic LiveSync transport does not prove that an ordinary newly
created Obsidian Markdown note and attachment are imported automatically with
stable identity through edit/rename/delete/restart. The intended user flow must
not require manually constructing UUID filenames or a special seed fixture.
That ordinary-note ingestion/identity acceptance remains a separate task: add a
normal human-named synthetic note through the supported upstream path, observe
encrypted sync and knowledge indexing, then edit/rename/delete it. Preserve the
real vault; do not silently rename existing files or rewrite identities to make
the test pass. This authorization fix does not claim to close that gap.

## Manual testing

1. Run `python prepare_package.py` and inspect `package-source-manifest.json`.
   Expect only the declared narrow build inputs, matching config/source hashes,
   and no built image identity yet.
2. In the granted isolated build window, build from the cached pinned base. Expect
   the same production BEAM hash, original exports, correct file ownership and a
   newly recorded actual image ID. Stop on missing cache, dependency expansion,
   warning/error or byte mismatch.
3. Run the synthetic packaged-image HTTP/gateway/LiveSync matrix above. Inspect
   content/policy preservation and cleanup, not just an overall pass flag.
4. Review the normal-note gap separately before claiming a complete user-ready
   Unraid/Obsidian integration. No production switch is authorized by this file.
