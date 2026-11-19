# Isolated YAML source preparation

Subsequent CPU2 result: the first baseline test failed and the window stopped;
see VALIDATION.md. Source preparation below remains valid, but is not behavioral
compatibility evidence.

Source preparation completed under the coordinator's separate grant; no compiler,
build script, test, model, GPU or UI ran in this phase. The prior adapter policy
results remain 13 tests in each of two feature configurations plus strict Clippy.
YAML behavior and SDK compilation remain unproved.

The earlier unexecuted probe manifest selected regex 1.12.4 as a compatible
pre-1.13 release, not from the package's archived lock. That was insufficient for
an original-version comparison. It now selects exact archived regex 1.12.2, with
regex-automata 0.4.13 and regex-syntax 0.8.8 locked to their archived checksums.
The patched probe uses the main adapter family 1.13.2 / 0.4.19 / 0.8.12.
Both use the same remaining dependencies, including shared aho-corasick 1.1.5 and
memchr 2.8.3. This controls a regex-family differential; it does not claim the
entire archived dependency graph was reproduced.

All other common packages, including both syn major versions, match in version,
source, checksum and dependency entries between probes. Their package versions
and checksums also match the main aligned adapter lock. Both use indexmap 2.13.0,
smallvec 2.0.0-alpha.12 and serde_json 1.0.154. The other intended differences are
the probe root name and official registry versus manifest-patched path origin of
serde-saphyr 0.0.16. Neither probe imports shared application/core code.

| Lock | Packages | SHA256 |
|---|---:|---|
| baseline/Cargo.lock | 52 | `28bda18007839b1591eb9209e2e9282f73b18613f4ba3199f1d2e37ca76e755e` |
| patched/Cargo.lock | 52 | `aa59069338b96a5c01dc8daa2467898c36cc1d3791c35a4e61ec14b459b7108b` |
| upstream-tests/Cargo.lock | 159 | `707ab1c76858fdd9399c0719c34de6faaa06d2e0c2ec482b8c7d07277a3a453c` |

`../provenance/yaml-lock-audit.json` records exact regex-family entries, all 30
test/optional dependency versions absent from the main lock, and all 162 registry
package checksums across these roots. 158 cached archives were independently
SHA256-verified, including the original serde-saphyr archive checksum
`4db5a4a562bcc0017c34cd0efbabf447be783f00576a2a516947f884e6a7ed57`.
The Windows-target fetch omitted addr2line 0.27.1, atomic 0.6.1, gimli 0.34.0 and
object 0.40.0; their lock checksums are recorded, but their archives were not
present and are not claimed verified. This is not an all-platform source cache.

The disposable test root preserves all upstream source, test and dev-dependency
declarations. An empty `[workspace]` table is its only manifest addition; its
manifest SHA256 is
`1f73e8d435eec4c25d5530cc60f598814809195eb3bfd01b6de04a884b8fde89`.
Its replacement lock belongs only to the copy. The audited vendor's 434 files,
including original Cargo.lock, remain unchanged. Probe-only direct dev requirements
are upstream anyhow, chrono, indoc, miette/fancy, regex, serde/derive/rc,
serde-transcode, serde_bytes, serde_ignored, serde_path_to_error and serde_repr;
no new upstream feature is enabled. Optional figment/garde/validator dependencies
are also resolved by Cargo's lock generation. Garde 0.22.1 requires compact_str
0.8.x, while miette/textwrap require unicode-width 0.1.x; those compatible older
majors coexist with the main lock's 0.9.x and 0.2.x versions. They do not alter
the two differential graphs or production graph.

The disposable copy's inherited `.cargo/config.toml` retains upstream
`rustflags = ["-Funsafe_code"]`; it is not removed or relaxed for acceptance.
All 434 copied files were compared to vendor provenance: only the independent
workspace manifest and replacement test lock differ.

Main adapter lock remains
`afa542061d1c748ef57ce34e592a8d812ee4f977e078f872c13fb4aaaa8ba4dd`;
archived vendor lock remains
`3f5dc00665159514d85e261836cb510579952a4aecbbe9dd5a0ba416233bed9d`.
All three isolated locks contain only crates.io sources and local roots, no git
source or revision expansion. The main engine's two approved git pins are untouched.

## Commands and bounds used

`CARGO_NET_RETRY=0`, `CARGO_HTTP_TIMEOUT=30`; each lock generation had a 120-second
process-tree stop bound. `cargo generate-lockfile` exited 0 in baseline 1.83s,
patched 0.39s and disposable upstream tests 2.86s. Cached `cargo update --offline
-p <package> --precise <version>` aligned indexmap in all roots, the baseline
regex-automata/regex-syntax pair and disposable smallvec; each exited 0 in
0.25–0.47s. This also restored hashbrown 0.16.1 and removed smallvec-macro.

`cargo fetch --locked --target x86_64-pc-windows-msvc` ran sequentially under one
180-second total bound, exiting 0 in 1.02s / 0.17s / 1.09s respectively (2.28s
total). No toolchain upgrade occurred. Full command/output records are in
`../provenance/yaml-source-preparation.json`.

## Next CPU2 commands, not yet run

From the adapter root, use `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2`, and a
coordinator-approved ten-minute total bound. Stop on the first error; do not
resolve/update locks or fetch during this offline compiler slot.

```text
cargo test --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2
cargo test --offline --locked --manifest-path compat/patched/Cargo.toml -j 2
cargo run --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2 --bin quoting-corpus
cargo run --offline --locked --manifest-path compat/patched/Cargo.toml -j 2 --bin quoting-corpus
```

Capture stdout from each run as separate UTF-8 JSON artifacts. Both commands must
exit 0; require arrays longer than 140 entries and exact structural equality,
including YAML bytes and string scalar types. This is synthetic test data only.

Recreate the disposable root with a new absolute path outside the adapter:

```text
python scripts/prepare_yaml_tests.py <new-disposable-root> --lock compat/upstream-tests/Cargo.lock
```

Then run only these selected tests in that root (not in vendor):

```text
cargo test --offline --locked -j 2 --test key_quoting --test key_edge_cases --test serialize_string_fields_quoted --test scientific_notation --test number_bases --test strict_booleans --test anchors --test merge_keys_serde --test attacks --test json_value_order
cargo test --offline --locked -j 2 --test basic_tests duplicate_keys
```

These cover quoting/string round trips, scalar parsing, alias identity/merge,
budget rejection, mapping order and duplicate-key policies. They do not exercise
the real SDK Topology parser, which still requires a separately approved GPU
feature compilation, or establish private-phase/checked-generation parity.

## Manual testing

1. Run `scripts/audit_yaml_locks.py --cache <crates.io-cache-directory> --output
   <temporary-report.json>`; expect three lock identities above, only documented
   differential changes, and verified vendor inventory.
2. In the next approved CPU2 window, run the exact offline commands above and
   compare both nonempty JSON artifacts. Expect identical observations and all
   selected tests to pass; report actual counts and any failure without fallback.
3. Recheck main/vendor lock hashes afterward. They must remain unchanged, and
   test outputs must reside in the probe/disposable roots.
