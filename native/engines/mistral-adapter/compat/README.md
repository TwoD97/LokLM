# Compatibility checks and remaining gates

The main adapter's 13 tests passed in both normal and preserve_order modes, and
strict Clippy passed; see ../VALIDATION.md. The differential/YAML/SDK checks below
remain prepared but unrun. Obtain separate source-resolution and CPU2 grants
before running them. They never load models or initialize GPUs; an SDK-feature
compilation can still be expensive.

## Differential quoting

`baseline` and `patched` are independent Cargo roots using identical `quoting.rs`.
Baseline uses official unpatched serde-saphyr 0.0.16 with regex 1.12.4; patched
uses the audited complete vendor package with regex 1.13.2. Both pin smallvec
2.0.0-alpha.12 and serde_json 1.0.154. These probe roots do not import loklm-core,
so the baseline cannot downgrade or conflict with its fixed regex pin.

The shared corpus covers over 140 synthetic strings as values and map keys:
numeric forms/near-matches, huge values, underscores, nonfinite spellings,
booleans, Unicode digits, every printable ASCII single-character key, control
characters and literal thought markers. Each run proves round-trip equality and
that YAML still deserializes as a string rather than a coerced scalar, and emits
the exact serialized YAML for cross-version comparison.

The two probe lockfiles are deliberately not generated under the main adapter's
source grant. In a subsequent source slot, generate/review them, pin their other
common dependencies to equal versions, and require only the intended regex and
regex-automata/regex-syntax differences. Do not attribute differences to regex if
unrelated packages differ. The original registry archive must match the approved
checksum before any baseline test. Then, in sequential approved CPU2 slots:

```text
cargo test --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2
cargo test --offline --locked --manifest-path compat/patched/Cargo.toml -j 2
cargo run --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2 --bin quoting-corpus
cargo run --offline --locked --manifest-path compat/patched/Cargo.toml -j 2 --bin quoting-corpus
```

Capture each binary's stdout as a UTF-8 JSON artifact. Require nonempty arrays of
equal length and exact structural equality of every input, value_yaml, key_yaml
and typed value. A process error/missing artifact is failure, not an empty match.
Use `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2` and coordinator-agreed process caps.

For full upstream serde-saphyr tests, create a disposable verified source copy
outside the audited vendor directory, apply the same two manifest changes, and
resolve its dev-test lock in a separately granted source slot. Never rewrite the
vendor archive's original Cargo.lock or write build outputs into that directory.
Include its quoting, scalar, alias/duplicate-key, budget and round-trip suites.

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
