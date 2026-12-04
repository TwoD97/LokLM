# Same-image compile and isolated runtime plan

Historical inspection/plan below is superseded for completed gates by
[VALIDATION.md](VALIDATION.md). The corrected launcher omits explicit `-root`:
`erlexec` obtains it from `ROOTDIR`; passing both failed before compilation.

Status: **stopped-image inspection completed; no compile, VM, service, build,
pull, test or model was launched.** Root approval is still required to execute
the stages below. `image-inspection.json` is the exact retained inspection record
(SHA256 `76064c6b4ac765d0819d94d86842ff72c175a28457623d5e51c61d65384b16e1`).

## Completed inspection

Used only existing image
`sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9`,
Linux amd64. Created one uniquely named/labelled container with `--pull=never`,
`--network none`, `--read-only`, entrypoint `/bin/false` and tmpfs over the image's
sole declared data volume. It remained in `created` state. `docker cp` read
release/compiler metadata and headers; no shell or entrypoint ran. Removed that
exact stopped container after verifying its ID/image/label. No anonymous data
volume, port or network was created; no other container was addressed. Inherited
default WSL user could not access the local socket; the authorized inspection
used WSL root, matching the earlier fixture's local Docker access.

Files prove the image contains:

| Component | Observed version/path |
|---|---|
| CouchDB applications | 3.5.0 |
| ERTS | 14.2.5.9, from `releases/start_erl.data` and release terms |
| Compiler | 8.4.3.2; `compiler.app` and `compile.beam` present |
| Kernel / stdlib | 9.2.4.7 / 5.2.3.3 |
| syntax_tools | 3.1 |
| fabric / mem3 / couch headers | Present in their `/opt/couchdb/lib/*-3.5.0/include/` directories |
| EUnit | Not listed in either release; physical presence at an unlisted location is unproven |

All three required header byte hashes match official CouchDB commit
`11f0d36438afef9f2d30b4192d709feed908046e`:

- fabric.hrl: `c630a4ceaf42240478d8cf9e00b8e346fb7cf9dc2e09faa4fdbfe43a12a45a0f`
- mem3.hrl: `c8b53352d1ba611e7dc506a53b89bccc9212293233c8a67f1f92bdda01eb8863`
- couch_db.hrl: `bb6b2d5d2887d45ffd1f68fff78772d0372d492e4e53d4083b594c206ee71dd5`

The inspected ERTS/kernel/stdlib/compiler tuple matches both official OTP
26.2.5.10 and 26.2.5.11; it does **not** uniquely identify the full OTP patch
release. Compiling with this image's actual compiler avoids guessing that ABI.
Do not label it OTP 26.2.5.9: that tag's ERTS is 14.2.5.8.

## Smallest executable next stage: compile one production BEAM

No new image, package, native compiler or full CouchDB build should be needed.
Use the exact cached image in a new disposable, network-none compiler container;
mount this proposal read-only and a new empty task-owned output directory writable.
Use `--pull=never`, two CPUs, bounded memory/PIDs and a bounded supervisor.
Override the service entrypoint; do not invoke `bin/couchdb` or the CouchDB boot
script. Follow the upstream `rel/files/couchdb.in` environment setup, but select
the shipped **start_clean** boot instead:

```sh
export ROOTDIR=/opt/couchdb
export BINDIR=/opt/couchdb/erts-14.2.5.9/bin
export EMU=beam
export PROGNAME=erl
exec "$BINDIR/erlexec" +S 2:2 +SDcpu 1 +SDio 1 +A 1 \
  -boot "$ROOTDIR/releases/start_clean" \
  -noshell -noinput -eval '...bounded compile driver...'
```

This command is a reviewed plan, not a tested invocation. `erlexec` executable
presence and clean-boot behavior need the first bounded runtime check. Use no
distributed node name, cookie/config override, CouchDB arguments or HTTP listener.
The clean release metadata starts kernel/stdlib and loads other apps without
starting the CouchDB service. The driver must inspect `application:which_applications()`
and stop if CouchDB has unexpectedly started.

The driver should record `erlang:system_info(otp_release)`, compiler version,
`code:which(compile)`, and required `code:lib_dir/1` paths. Then call:

```erlang
compile:file("/candidate/patched/src/fabric/src/fabric_db_meta.erl",
    [binary, return_errors, return_warnings, warnings_as_errors])
```

Require `{ok, fabric_db_meta, Beam, []}` (or equivalent successful no-warning
tuple). Do not define `TEST`; the production candidate then needs no EUnit.
Write the returned binary to a fresh output using exclusive creation, record
SHA256 and source/header/image hashes, and inspect BEAM module/exports. Exit the
VM. No production application/library path is overwritten, even inside this
compiler container. Compiler invocation, includes and exports remain unproven
until this stage actually succeeds.

## EUnit stage and exact additional source

The 13 prepared helper assertions require EUnit and `stdlib/include/assert.hrl`.
Neither was directly verified by the stopped inspection. First check those
specific paths in the approved compiler VM. Do not silently install a host OTP
or borrow an arbitrary EUnit version.

If EUnit is absent, the minimal source-only addition is EUnit **2.9** from official
OTP commit `f607645b971572b03f9f45551b1804f41fac8fa7` (tag OTP-26.2.5.10,
annotated tag `eaa1b25cd65de117e82a4fbf709cb5cf6836f5ff`). This is a test-only
dependency, compiled by the image compiler into an isolated `/test-deps/eunit-2.9`:
13 `.erl` files in `lib/eunit/src`, `eunit_internal.hrl`, `include/eunit.hrl`,
`eunit.app.src`, the version record and upstream license/notice files. If the
image lacks `assert.hrl`, retain that exact source from the same pinned OTP too.
Source hashes must be recorded before a grant to compile them. These files have
not been downloaded as a source bundle here.

Compile parse transforms first, then other EUnit modules with `NOTEST`, put their
ebin on the compiler VM code path, and render only `%VSN%` -> `2.9` in the isolated
app file (record this generated change). Compile `fabric_db_meta.erl` with `TEST`
to a **separate test output**, then run its EUnit generator. Never install or ship
that test/export-augmented BEAM as the production candidate.

The five upstream HTTP tests additionally need the full CouchDB EUnit helper
environment (`chttpd_test_util`, `test_util`, `test_request`, relevant dependencies).
Their availability is unproven and the runtime release is not that build tree.
Do not claim these tests ran merely because the standalone HTTP probe passes.

## Smallest actual HTTP acceptance without extra dependencies

After successful production compilation, use the existing strict Python fixture
as the baseline and a separately reviewed candidate fixture variation. Keep the
original exact-image probe and report005 unchanged. The candidate can use the
same base image with just the fresh production BEAM mounted read-only over
`/opt/couchdb/lib/fabric-3.5.0/ebin/fabric_db_meta.beam` in a **new disposable**
container. This needs no image build/pull. Record base-image, mounted source and
BEAM hashes distinctly; do not relabel it as the unmodified accepted image.

The candidate fixture must verify that exact mounted file hash before startup,
use synthetic credentials, new owned data/network names, ephemeral loopback-only
port and the existing bounded cleanup. Add named/role database-admin successful
writes and unchanged-policy denied writes. Compare baseline actual500 with
candidate actual403; anonymous/wrong credentials remain401, server and legitimate
database admins remain200. No HTTP status rewriting is involved. Record request
logs and policy hashes. Retain both outcomes even if the candidate fails.

The helper quorum/denial tests are still required before a runtime adoption
claim. This mount is a test-only candidate, not a production hot patch. A later
reviewed image build can package the validated BEAM reproducibly if approved.

## Licensing and manual gates

Apache CouchDB source/header notices are retained under `upstream/`. The inspected
compiler metadata carries Ericsson's Apache-2.0 notice. Proposed EUnit source is
also Apache-2.0; retain exact upstream licenses/notices and hashes before copying
it. No compiler/runtime redistribution beyond the existing pinned image occurs
in this plan. Docker/image and existing notice obligations remain unchanged.

1. Verify the inspection report's image ID and `owned_stopped_container_removed`
   cleanup result. Confirm `started=false` and `builds=0`.
2. In the separately granted compiler slot, run clean-boot/source compilation
   only. Expect no CouchDB application or listener and one fresh, verified BEAM.
3. Run isolated helper EUnit after verifying/provisioning only the pinned test
   source described above. Preserve original quorum/mixed-failure expectations.
4. In a separately granted runtime slot, execute baseline and candidate synthetic
   HTTP acceptance with exact source/BEAM/image provenance. Remove only fixture
   resources and preserve original reports. Real Unraid/Obsidian gates remain
   separate, and HA must never be addressed.
