# Compatibility checks and remaining gates

The main adapter's 13 tests passed in both normal and preserve_order modes, and
strict Clippy passed; see ../VALIDATION.md. OBSERVATION_RESULTS.md records 144
identical YAML observations, 57 selected upstream passes, three negative comparator
checks, and both strict fidelity tests failing on `_10` and trailing-space inputs.
SDK topology remains uncompiled. Obtain new CPU2 grants
before running them. They never load models or initialize GPUs; an SDK-feature
compilation can still be expensive.

## Differential quoting

The validated recorder separates diagnostic observation from strict scalar
fidelity. OBSERVATION_PLAN.md contains the approved sequence and commands;
OBSERVATION_RESULTS.md records their actual, deliberately separate outcomes.

`baseline` and `patched` are independent Cargo roots using identical `quoting.rs`.
Baseline uses official unpatched serde-saphyr 0.0.16 with archived regex 1.12.2; patched
uses the audited complete vendor package with regex 1.13.2. Both pin smallvec
2.0.0-alpha.12 and serde_json 1.0.154. These probe roots do not import loklm-core,
so the baseline cannot downgrade or conflict with its fixed regex pin.

The shared corpus covers over 140 synthetic strings as values and map keys:
numeric forms/near-matches, huge values, underscores, nonfinite spellings,
booleans, Unicode digits, every printable ASCII single-character key, control
characters and literal thought markers. Observation mode records actual round-trip
and scalar types, including failures, and emits exact serialized YAML for
cross-version comparison. Strict fidelity remains a failing acceptance gate.

The separate source grant generated and fetched both probe locks and a disposable
upstream test lock. See SOURCE_SETUP.md for their hashes, controlled differences,
archive checks and exact next commands. The baseline regex family matches the
archived package lock; all other common dependencies match each other and the
main adapter lock. This does not recreate the entire archived dependency graph.
The original registry archive checksum was verified. In an approved CPU2 slot:

```text
cargo test --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2
cargo test --offline --locked --manifest-path compat/patched/Cargo.toml -j 2
cargo run --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2 --bin quoting-corpus -- --observe
cargo run --offline --locked --manifest-path compat/patched/Cargo.toml -j 2 --bin quoting-corpus -- --observe
```

Capture each binary's stdout as a UTF-8 JSON artifact. Require nonempty arrays of
equal length and exact structural equality of every input, value_yaml, key_yaml
and typed value. A process error/missing artifact is failure, not an empty match.
Use `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2` and coordinator-agreed process caps.

For the selected upstream serde-saphyr tests, recreate a disposable verified source
copy using scripts/prepare_yaml_tests.py and compat/upstream-tests/Cargo.lock as
described in SOURCE_SETUP.md. Never rewrite the vendor archive's original lock or
write build outputs into that directory. A full unrelated upstream suite remains
outside the bounded acceptance scope.

## Actual topology and core compatibility

`tests/topology_sdk.rs` exercises the pinned SDK's real Topology parser, range
precedence and regex-selector precedence, plus duplicate keys, invalid regex and
invalid ranges. All successful fixtures omit device fields, and the rejected
device string fails before device construction. This is not a mocked parser.
It requires an approved SDK GPU-feature **compile**, but no device/model run:

```text
cargo test --offline --locked --no-default-features --features cuda --test topology_sdk -j 2
```

`tests/json_feature_compat.rs` and the original-context compatibility cases in
`tests/contracts.rs` exercise ordered schema/duplicate-key rejection, original
ComparisonPlan citation validation and fixed existing vector profile bytes.
Run both main adapter variants in separately approved CPU2 slots:

```text
cargo test --offline --locked --no-default-features -j 2
cargo test --offline --locked --no-default-features --features serde_json/preserve_order -j 2
```

The tests do not establish compatibility for every persisted core/desktop data
shape. L01/root must additionally run the existing complete core persistence,
provenance and citation fixtures with that unified serde_json feature. No global
feature or shared-core source change is included in this preparation.
