# Bounded source and lock preparation proposal

**Current result:** the approved manifest-only compatibility patch subsequently
resolved the conflict. Lock generation exited 0 in 5.56s; initial source fetch
exited 0 in 15.03s. Root-approved cached lock alignment restored critical upstream
versions, and finalized-lock source fetch exited 0 in 1.14s. No compiler/test
was run. See SOURCE_STATUS.md and provenance/ for current lock hashes and exact
differences; the earlier failure evidence below is retained for audit.

Phase 1 was subsequently authorized and attempted; it failed as recorded below.
Phase 2 was conditional on successful reviewed lock resolution and was not run.
No CUDA compilation or model work is authorized. The earlier offline CPU2
attempt exited 101 before compilation:

```text
failed to get `mistralrs` as a dependency of package `loklm-mistral-adapter`
unable to update https://github.com/EricLBuehler/mistral.rs?rev=fb4cdc3730dc64b366724e7637a205a8b7747499
can't checkout from 'https://github.com/EricLBuehler/mistral.rs': you are in the offline mode (--offline)
```

No tests ran, no lockfile was generated, and that CPU2 slot was released. This is
a missing dependency cache, not successful adapter validation or a reason to
remove/stub the actual SDK dependency.

### Authorized phase 1 result

`cargo generate-lockfile --manifest-path Cargo.toml` exited **101 after 20.4
seconds**, within its 120-second cap, with HTTP timeout 30 and retries 0. The
failure is a real version conflict: mistralrs-core's serde-saphyr 0.0.16 requires
`regex >=1.0,<1.13`; loklm-core pins `regex =1.13.2`. No independent Cargo.lock was
produced, no compiler/build script/test ran, and phase 2 was stopped. Shared
native/Cargo.lock and all shared manifests remain unchanged.

Read-only git HEAD verification of the two populated source checkouts found:

| Cache checkout | Verified HEAD |
| --- | --- |
| `mistral.rs-d7a5d833e16ad691/fb4cdc3` | `fb4cdc3730dc64b366724e7637a205a8b7747499` |
| `hf-hub-3c7263c594854a05/473de94` | `473de9430b0fbc544fb1d91102180eb713f8dc87` |

These are source-checkout observations, not an independently resolved lock or
proof of archive completeness. REGEX_COMPATIBILITY.md proposes a reviewable
local dependency patch; no patch or additional Cargo operation has been applied.

## Compiler compatibility observed

Read-only version checks on this machine returned:

```text
stable-x86_64-pc-windows-msvc (active, default)
rustc 1.95.0 (59807616e 2026-04-14)
cargo 1.95.0 (f2d3ce0bd 2026-03-21)
```

The pinned upstream workspace declares `rust-version = "1.95"`; the installed
compiler meets that declared minimum. This does not prove transitive MSRV,
Windows ABI, CUDA toolkit/compiler compatibility, or SDK compilation. Do not
run rustup update/install or select a newer compiler to make resolution pass.

## Source dependencies and isolation

1. Official mistral.rs repository at exactly
   `fb4cdc3730dc64b366724e7637a205a8b7747499`. Its internal 0.10.0 workspace packages
   include mistralrs-core, quant, macros, vision, audio, MCP and code-exec; defaults
   disabled does not remove all of those source dependencies. The inspected
   pinned source tree contains no git submodule entries.
2. Official Hugging Face hf-hub source at exactly
   `473de9430b0fbc544fb1d91102180eb713f8dc87`, declared by the pinned mistral workspace.
   That is a source dependency, not an instruction to contact a model Hub at run
   time or inspect cached credentials.
3. crates.io registry metadata/archive dependencies, plus the existing local
   loklm-core package. The adapter directly pins Candle core `=0.11.1`; important
   versions in upstream's lock include Candle 0.11.1, cudarc 0.19.10, llguidance
   1.4.0 and Tokio 1.54.1. These upstream lock versions are evidence, not a claim
   that our independent graph is already locked to the same versions.

Primary evidence: [pinned manifest](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/Cargo.toml)
and [pinned upstream lock](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/Cargo.lock).
The latter is 219,837 bytes and has 857 packages for the ENTIRE upstream workspace,
with only hf-hub as an additional git source. That count is not the adapter's
dependency count or a download/installer size estimate. Do not copy the upstream
workspace lock into the adapter: Cargo must resolve the real local-core graph.

## Proposed exact phases for a separate root grant

Working directory for every command:
`C:/Users/denys/orca/workspaces/LokLM/loklm-mistral-engine/native/engines/mistral-adapter`.
Use the existing hidden-process supervisor: capture stdout/stderr to task-specific
temporary logs, wait only to the stated deadline, kill the owned process tree on
timeout, report exit and release the slot. No background process survives return.

Set only task-scoped process environment:

```powershell
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_HTTP_TIMEOUT = '30'
$env:CARGO_NET_RETRY = '0'
```

1. **Lock resolution, hard cap 120 seconds**:
   `cargo generate-lockfile --manifest-path Cargo.toml`.
   This may fetch the exact git source repositories and registry metadata even
   though it does not compile code. Only the adapter's own Cargo.lock may change;
   native/Cargo.lock and all shared manifests stay untouched. Stop after any
   error, authentication prompt, unexpected git source, MSRV conflict or timeout.
2. **Review lock before the next network step**: inspect every git source URL/rev
   and package version in that generated lock; require mistralrs's full exact SHA
   and hf-hub's exact SHA, reviewed registry checksums, and no llama runtime
   packages. An unexpected dependency is a reportable risk, not permission to
   rewrite manifests. Review new registry/MSRV constraints; no toolchain upgrade.
3. **Source archive fetch, separate hard cap 180 seconds**:
   `cargo fetch --locked --manifest-path Cargo.toml --target x86_64-pc-windows-msvc`.
   This fetches source archives only and does not run build scripts or initialize
   GPU/models. Cargo fetch has no feature-selection flag: optional dependencies
   can be fetched even though the subsequent policy-only test does not compile
   them. Target selection does not prove a minimal source-download footprint.
   Source byte count is currently unknown; do not promise an installer or RAM
   footprint. Stop on error/timeout rather than extend the budget or retry.
4. **Release network/source-preparation slot**, report both exit statuses,
   elapsed times, generated lock scope and dependency risks. Wait for a distinct
   CPU2 grant before `cargo test --offline --locked --no-default-features -j 2`
   with `RUST_TEST_THREADS=2` and hard cap 180 seconds. This is still a policy and
   protocol check, not an SDK compile or GPU acceptance.
5. **Later, separate SDK compile grant only**:
   `cargo check --offline --locked --no-default-features --features cuda -j 2`.
   Its bound must be chosen after CUDA/toolchain inspection; it is not bundled
   into the 120/180-second source phases. Metal needs a separate compatible host.

Total proposed initial network phase bound: at most 300 seconds across two
commands, with lock review between them. Root may grant only phase 1 first. No
model download/load/hash, inference, benchmark, services, CUDA compilation,
credentials, account mutation or toolchain upgrade is included in this plan.
