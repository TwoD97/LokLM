# Packaged CouchDB authorization candidate accepted locally

**13 helper tests, 17 packaged direct HTTP checks, and all 38 original gateway /
encrypted LiveSync checks passed.** This is an optional local candidate image,
not a production deployment, push, or full real-device acceptance.

The subtree's `.gitattributes` preserves exact source/report bytes across Git
checkouts. Upstream EUnit sources and NOTICE retain their original whitespace;
unified patches retain required context-line spaces. Whitespace checks apply to
the authored scripts/docs separately, without rewriting hash-pinned artifacts.

## Actual image identity

| Field | Recorded value |
|---|---|
| Docker inspected image ID / iidfile | `sha256:693fff8dde592d14714b4849b66947b78249f6cb55d55c7edd1c5f0d49b2a05b` |
| Unique local tag | `loklm-couchdb-auth-candidate:72bd989f2b254dd4b0859d7f851b4d69` |
| Local RepoDigest | `loklm-couchdb-auth-candidate@sha256:693fff8dde592d14714b4849b66947b78249f6cb55d55c7edd1c5f0d49b2a05b` |
| Build config digest | `sha256:0ed3b7929f1746e3c489a3fe8dd278b119e8368e05a5811fea4c6c420d267a6a` |
| Build platform manifest | `sha256:505c5fe60bedd490bbeb6c6bef281644768721b24cac4cf6ff5a1398b6ec0200` |
| Image size | 430,738,581 bytes |

The current Docker image store reports the manifest-list identity as its image
ID. Config digest is recorded separately. Local RepoDigest presence does not
mean the artifact was uploaded: no push occurred.

Both build stages used the already cached exact upstream base
`couchdb:3.5.0@sha256:1c0a30a54535377bc9ae23f42efb1ca4e92abe796f78ec98b768ac1d5874cc1b`.
The narrow 13-file context transferred 137.82kB; the source/header check and
same-image compiler stage took about0.6s. No image pull, downloaded build frontend,
package install or GPU/model operation was requested or observed. Build used the
existing default Docker builder, network-none RUN, requested CPU2/1GiB limits and
bounded Erlang schedulers. Compiler stdout verified the original six exports.

It reproduced the exact accepted 5220-byte production BEAM:
`c79616939bd48e0269dcabfe6949038be533fa5bee79939264067cc9583c73bc`.
Final config and BEAM are image files owned5984:5984, mode0644. Licenses, notices,
modification description, patch and source provenance are packaged in the image.
There is **no runtime BEAM bind mount** in either packaged acceptance fixture.

## Evidence and preserved baseline

- Build: `evidence/loklm-couchdb-auth-candidate-72bd989f2b254dd4b0859d7f851b4d69.json`.
- Packaged HTTP: `evidence/packaged-http-003.json`, SHA256
  `1165253cd2962e22da3c500c5afd767369ec6584750ccdfa4b163a542a574a1b`.
- Gateway/LiveSync: `evidence/packaged-gateway-loklm-tls-3428e820daab.json`, SHA256
  `cb773463719f301544a1979f565eae8f402dbf32824e61a6e0fcd5ce0ae7f1d9`.
- Closure: `evidence/packaged-candidate-closure.json`, SHA256
  `9a56fb44594448eb88ac9987b80c0a4ed7c500551cc2382a387cb110ac83b664`.

The existing accepted fixture tag `loklm-test-couchdb:3.5.0` still points to
`sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9`.
The configured default `loklm-couchdb:3.5.0` tag was absent before and after this
build; do not mistake those null metadata fields for inspecting an existing tag.
No default tag/config/Compose/probe was edited or retagged. Original report005
continues to describe the original image's masked500, rather than being rewritten.

The final read-only closure verified no container/network/volume remained under
the successful unique Compose project label and no matching helper container
remained. Fixture cleanup removed synthetic CA, private keys, credentials, note
data and all owned runtime resources. HA was not addressed. The optional local
image and evidence remain intentionally retained.

## Tests actually executed

The packaged HTTP fixture verified installed BEAM and config bytes, owner and
permissions inside a stopped candidate container before startup. All17 checks
then passed: ordinary member actual403 with exact policy unchanged, anonymous /
wrong credentials401, server-admin200, named-database-admin200, role-database-admin200,
actual changed-policy readback, repeated member denial under both admin modes,
and exact final policy restoration. This is the real CouchDB request path.

The gateway variant starts from the exact original source SHA256
`6ac23876c7911acac3365b4aaa8aca49887a1220cccd665a147a13fea21cfa73`, explicitly
decoded as UTF-8. `packaged-fixture-provenance.json` pins original/derived hashes.
All original assertions and Unicode fixtures are retained; the variant changes
only candidate image selection, cached supporting-image pins, resource ceilings,
no-pull enforcement, evidence destination and failure reporting. CPU caps total
1.25 for active services plus0.5 for the sequential CLI helper.

All38 checks passed in60.02s, including:

- Trusted TLS, untrusted CA and unknown hostname refusal.
- Knowledge bearer-token boundary; CouchDB credentials, proxy-auth header denial,
  dedicated non-admin sync identity, Secure HttpOnly session and CORS boundaries.
- Blocked gateway administration routes with exact backend policy preservation.
- Actual pinned upstream LiveSync encryption: Unicode note and256KiB attachment
  roundtrip through HTTPS; clear note text absent from database wire payload.
- Unbuffered continuous changes heartbeat.
- Gateway restart, real certificate replacement/recreation and changed served
  certificate hash; subsequent bidirectional note edits and attachment retrieval.
- No credentials, content or request paths in gateway logs.

Supporting images were already cached and selected by exact ID/digest, including
LiveSync `d1f30b731e0c11872da330ff29941ef92ca9ee6572c2201f7b44e1fa6a785394`
and knowledge service `bf1c6c43ed0572dd347a268af6c7a7680907da2663428391c1f6c9b25f753af4`.
This is actual upstream CLI interoperability, not an Obsidian desktop UI run.

## Retained fixture corrections

All failed attempts remain disclosed in `evidence/package-launcher-*.json` and
`packaged-http-001.json` / `packaged-http-002.json`:

1. Windows source-manifest backslashes failed WSL lookup before build; relative
   manifest paths now use POSIX separators. Build input content stayed identical.
2. Historical compiler `/tmp` output was gone; packaged fixture now verifies the
   permanently retained production BEAM instead of that disposable location.
3. A generated fixture variable shadowed its digest function; renamed the local
   variable. Its cleanup still ran; no production behavior assertion failed.
4. `/_up` became healthy just before administrator hashing. Logs show the first
   admin request preceding admin initialization. Added a bounded authenticated
   `/_session` readiness check; no failed writes are accepted or retried as passes.
5. A guard confused the LiveSync application command `pull` with Docker image
   pulling. It now inspects only the Docker operation position. The next complete
   run passed; no assertion was weakened. Explicit UTF-8 also preserved the exact
   original Unicode literals when generating on Windows.

## Manual testing and remaining gates

1. Inspect the closure and local image identity above. Re-verify
   `python prepare_package.py`; it checks source/config context only and never
   starts services. The source manifest remains a pre-build input snapshot with
   null image fields; actual identity belongs to build/closure evidence.
2. In a newly scheduled isolated window, run the source-hash-pinned generated
   packaged HTTP and gateway fixtures with fresh report/project names. Expect
   actual403/admin200, all38 gateway checks and complete cleanup. Never use the
   production deployment `.env` or vault for these tests.
3. Before deployment, separately review/adopt the optional Compose override and
   transfer or publish the exact candidate through the user's chosen deployment
   process. No production switch or push is authorized by this report.
4. Exercise ordinary human-named Obsidian Markdown and attachments through
   create/edit/rename/delete/restart without manual UUID preparation. That
   ordinary-note identity/ingestion flow remains unproved; the passing synthetic
   fixture deliberately includes its existing `loklm_id` field. Do not rewrite
   the real vault to compensate.
5. Actual Unraid hardware, actual Obsidian UI/device enrollment, the prepared
   upstream HTTP EUnit suite and a live multi-node outage experiment remain
   separate. The conservative mixed-failure semantics have helper coverage,
   not broad distributed-system certification.
