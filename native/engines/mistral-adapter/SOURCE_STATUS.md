# Source preparation status

**Later CPU acceptance:** policy-only adapter tests now pass 13/13 in both normal
and serde_json/preserve_order configurations; strict all-target Clippy passes.
The separately locked YAML probes now have 144 equal observations, 57 selected
upstream passes, three comparator negative checks, and two strict tests that both
fail on the same fidelity gaps. See compat/OBSERVATION_RESULTS.md. SDK compilation
remains unrun. Source preparation observations below are unchanged.

## Proven without compilation

- Official serde-saphyr 0.0.16 archive: 296,121 bytes, SHA256
  `4db5a4a562bcc0017c34cd0efbabf447be783f00576a2a516947f884e6a7ed57`.
  All 434 files/1,316,115 patched bytes retained. Only runtime regex bounds in
  Cargo.toml and Cargo.toml.orig differ. Licenses, Rust sources, package
  version/features and dev dependencies are unchanged. Those are **source**
  byte counts, not installer, process RAM or VRAM footprint.
- `scripts/vendor_serde_saphyr.py --verify` checks the complete file inventory
  and original/patched hashes. provenance/serde-saphyr-0.0.16.json and .patch
  record every hash and the exact two-line dependency diff.
- Approved patched lock generation exited 0 in 5.56 seconds (120-second cap).
  Initial source fetch exited 0 in 15.03 seconds (180-second cap).
- Cached lock alignment operations all exited 0: smallvec 1.80s, llguidance
  3.81s, toktrie_hf_tokenizers 2.10s, toktrie 1.92s, minijinja-contrib 1.87s,
  minijinja 1.87s, indexmap 1.90s. No network/compiler operation in those updates.
- Final Windows-target `cargo fetch --locked` exited 0 in 1.14 seconds under its
  separate 180-second cap. Both git checkouts retain exactly the approved SHAs.
- Final independent lock SHA256:
  `afa542061d1c748ef57ce34e592a8d812ee4f977e078f872c13fb4aaaa8ba4dd`.
  731 packages, no llama-cpp package; this is lock-graph evidence, not compiled
  dependency or binary evidence. Shared native Cargo.lock/manifests are unchanged.
- Installed rustc/Cargo 1.95.0 meet the pinned SDK's declared MSRV. The source
  preparation phase performed no toolchain upgrade, build script, compilation,
  tests, model access or GPU initialization; later policy validation is separate.

## Alignment and remaining risks

The finalized grammar/template chain matches pinned upstream versions:
llguidance/toktrie/toktrie_hf_tokenizers 1.4.0, derivre 0.3.8, minijinja and contrib
2.14.0, indexmap 2.13.0 and smallvec 2.0.0-alpha.12. Candle 0.11.1, cudarc 0.19.10
and tokenizer 0.21.4/0.23.2 versions already matched. The prerelease smallvec
version is upstream's choice, not a stability guarantee.

Core's fixed regex 1.13.2 requires regex-automata >=0.4.19 and regex-syntax >=0.8.12;
upstream's 0.4.18/0.8.11 cannot be restored while retaining that requirement.
These required differences stay inside the differential-test scope. The full
before/after resolved lock diff is provenance/lock-alignment.patch, with package
versions and hashes in .json. No unrelated packages were upgraded by alignment.

The graph is not a byte-for-byte copy of upstream's larger workspace lock.
provenance/upstream-version-differences.json enumerates all 260 package names
with selected adapter versions outside that upstream lock, including local/core
additions and shared registry dependencies. Critical-chain alignment must not be
misreported as equivalence of all transitives. Further compatibility review and
the actual compiler remain gates; no successful build is claimed.

serde-saphyr's transitive serde_json/preserve_order remains a separate compatibility
gate. Quoting differential probes, actual SDK topology tests and core ordered-
schema/fingerprint compatibility tests are prepared under compat/ and tests/;
the policy/core-feature subset has since passed. Controlled YAML differential
equality and selected tests passed, while strict fidelity failed in both probes.
SDK topology remains unrun; reviewed probe locks are now committed.

## Next acceptance

The bounded CPU2 policy/preserve_order/Clippy slot passed and was released;
SDK compilation remains a later, separate slot.
Follow compat/README.md for independently locked quoting differential tests.
No production loading, baseline GPU proof, full checked reasoning/schema bridge,
embedding/reranker format port, desktop integration or complete footprint
measurement is supplied by this source-preparation milestone.

Commits are scoped to this adapter. Unrelated JavaScript pre-commit hooks were
not run during the source-only resource grant; no JavaScript/UI file was changed.
# Compiler continuation pin, 2026-12-01

The first resumed queue verified all caches but did not launch: host free memory
was about 11.5 GiB, below its default 12 GiB admission. It was cancelled before
compiler launch, with its record preserved. A reviewed optional
`--admission-free-gib 10` profile retains the existing 6 GiB stop floor, one
Cargo/CUDAFORGE/Rayon worker, two-CPU affinity and 90-minute bound. The prior
continuation recorded initial free memory 19,834,499,072 bytes and minimum
18,588,291,072 bytes (a 1.16 GiB observed decline, not an isolated-process peak or
a guarantee for the remaining batch). No unrelated application is terminated.
Only 10 or 12 GiB admission is accepted; default remains 12. Admission tests cover
both profiles and reject an unreviewed lower threshold. SDK acceptance remains
pending the actual compiler result.

The continuation selects the installed Rust 1.95.0 compiler with commit
`59807616e1fa2540724bfbac14d7976d7e4a3860`, matching the retained target's
`.rustc_info.json`. It verifies that identity before cache admission and sets
process-only `RUSTUP_TOOLCHAIN`, `RUSTC`, `RUSTDOC` and the executable search path.
It does not install a toolchain or alter rustup defaults. CUDA source, flags,
dependencies and completed cache assertions remain unchanged. This source change
does not establish SDK compiler or runtime acceptance.

Manual testing: run `scripts/continue_sdk.py --verify-only --output <fresh-dir>`
with the installed pin, inspect `queue.json` for the exact compiler identity and
61 verified quant kernels; no compiler build should start. The existing admission
unit test covers release, memory, active-compiler and unknown-compiler states.

