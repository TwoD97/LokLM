# Equal observations, failed string fidelity

At source commit `00289a83`, the approved offline CPU2 window completed in
**88.44 seconds**. Both dependency versions emitted **144 complete, structurally
and byte-identical observations**. The ten selected patched upstream targets
passed **54 tests** and the duplicate-key filter passed **3** more. However,
**both strict fidelity tests failed**, each with zero passed and one failed.
Equal known bugs are not scalar-preservation acceptance or full engine parity.

| Input | Actual outcome in both versions | Failed fidelity checks |
|---|---|---|
| `_10` | Plain YAML `_10` decodes into JSON number `10`; typed String and map key preserve `_10` | Scalar type |
| `"trailing "` (one final space) | Plain value and map key decode as `"trailing"`, losing the final space | String round trip, scalar value/type, map-key round trip |

The other 142 inputs preserved the three checked properties. No observation was
removed, sanitized, substituted or skipped. The exact recorded array is
`../provenance/yaml-observations.json` (52,507 bytes); both original process stdout
digests are
`0c2e253277da13d8d01854dfacf54a399eb9c653c18dbf79f154d63e1baafee7`.
This is a controlled regex-family differential over the recorded synthetic
corpus, not a proof for arbitrary YAML inputs or the full archived dependency
graph. Registry baseline and patched package identities remain those documented
in SOURCE_SETUP.md.

## Exact execution outcomes

`CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2`, `CARGO_NET_OFFLINE=true`; all Cargo
commands used `--offline --locked -j 2`. Python subprocesses used UTF-8 output.
The wrapper enforced a ten-minute total process-tree bound, stopped on unexpected
failures and continued through the two strict assertion failures only under the
coordinator's explicit permission.

| Command/group | Exit | Result | Seconds |
|---|---:|---|---:|
| Baseline `cargo run --manifest-path compat/baseline/Cargo.toml --bin quoting-corpus -- --observe` | 0 | 144 diagnostic observations | 2.45 |
| Patched equivalent | 0 | Same 144 observations | 28.42 |
| `python scripts/compare_yaml_observations.py <baseline> <patched> --output <comparison>` | 0 | No differential mismatches; both fidelity results false | 0.11 |
| Malformed JSON negative | 1 | Invalid JSON rejected | 0.09 |
| Truncated 143-row negative | 1 | Original input sequence mismatch rejected | 0.11 |
| Inconsistent preservation-flag negative | 1 | Recomputed flag mismatch rejected | 0.11 |
| Disposable source preparation | 0 | Verified source copy plus reviewed lock | 0.64 |
| Ten selected upstream targets | 0 | 54 passed, 0 failed | 50.39 |
| `--test basic_tests duplicate_keys` | 0 | 3 passed, 14 filtered | 2.45 |
| Baseline strict `cargo test --manifest-path compat/baseline/Cargo.toml` | **101** | **0 passed, 1 failed**; both inputs reported | 1.80 |
| Patched strict equivalent | **101** | **0 passed, 1 failed**; both inputs reported | 1.81 |

The selected target counts were anchors 7, attacks 16, json_value_order 2,
key_edge_cases 6, key_quoting 3, merge_keys_serde 3, number_bases 7,
scientific_notation 6, serialize_string_fields_quoted 1 and strict_booleans 3.
The exact argv, cwd categories, timing, exit codes, test summaries and log hashes
are retained in `../provenance/yaml-observation-validation.json`. Complete
upstream-test and strict-failure stdout, comparator report and negative-case
rejections are adjacent evidence files. No strict failure was counted as a pass.

## Integrity and resource closure

All five main/vendor/probe lock hashes were identical before and after. The
disposable test-copy lock also remained identical to its reviewed source. All
434 audited vendor files were reverified after execution; copied source files
differ only in the approved empty workspace addition and isolated replacement
test lock. Upstream `-Funsafe_code` remained enabled. No manifest, dependency,
feature, implementation, corpus or assertion changed during validation.

All Cargo processes, test processes, comparator processes and the wrapper exited.
CPU2 was explicitly released immediately after the last command and before this
documentation. No fetch/update, toolchain change, SDK compilation, GPU/device
initialization, model, server, UI or complete-process footprint work occurred.

The original 13-test adapter policy evidence remains separate. The actual SDK
transport/topology/cancellation path, bounded private reasoning plus checked
schema composition, baseline GGUF embedding/reranker support, verified loading,
GPU execution and application routing still lack full acceptance. The two
observed YAML fidelity gaps remain open; no upstream source patch or input
workaround is included.

## Implications for actual SDK topology

The pinned [topology source](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/topology/mod.rs)
deserializes `IndexMap<String, DeserLayerTopology>` with `Option<String>` isq and
device fields. It does not use JSON Value for this operation. Thus the observed
`_10` JSON-number result is not direct evidence of a topology layer being silently
converted to 10: our typed String/map-key results preserve `_10`, and source
inspection predicts the subsequent `usize` selector parse rejects it. That
prediction has not been executed through the SDK.

The trailing-space loss does affect the typed String and map-key destinations
used by topology. If a producer serializes a selector/value containing a final
space as an unquoted plain scalar, reparsing can lose that space before selector,
quantization or device validation. For example, a generated `"0 "` selector could
become `"0"`; this is a source-based implication, not a measured SDK result.
Quoted strings, range precedence, regex selector precedence and duplicate-key
handling need the actual SDK fixtures before claiming topology compatibility.
No producer/input workaround or upstream serializer fix was introduced.

The same source constructs a device as soon as a valid `cuda[ordinal]` or
`metal[ordinal]` field is parsed, even before it validates the selector. Future
no-device tests must omit device fields or use only a proven invalid specifier;
an invalid selector with a valid device string is not a no-initialization test.
The current adapter topology fixtures respect that boundary. This documentation
does not authorize executing them or enabling a backend.

## Manual testing

1. In an explicitly approved CPU2 window, rerun OBSERVATION_PLAN.md's observation
   captures and comparator with the same locks. Expect 144 equal records and
   explicit fidelity failures for `_10` and the trailing-space input.
2. Repeat malformed, truncated and inconsistent capture negatives. Expect exit 1
   and an explicit capture error for each; an invalid/empty capture is never an
   equality result.
3. Run the selected upstream targets and duplicate-key filter. Expect 54 plus 3
   passes. Run both strict tests only under the explicit continue-after-failure
   policy: each must retain its failing assertions and exit 101.
4. Compare the five lock hashes and verify vendor inventory afterward. Expect no
   change, then release all processes/CPU resources before further documentation.
