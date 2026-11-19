# Diagnostic equality and strict fidelity remain separate

This plan followed the failed baseline window in VALIDATION.md; its subsequent
execution is recorded in OBSERVATION_RESULTS.md. The original corpus function is
unchanged, including `_10`; it produces 144 inputs. Its LF-normalized source body
SHA256 remains `f3a8cfb91dd9f79d51871ae36e4a42f1873f7145e42d8b71610e95348be24456`.
`../provenance/quoting-corpus-inputs.json` records that exact input sequence,
extracted from the pre-refactor source at `95a1e526` and checked against the
unchanged current corpus function. No manifest, dependency or lock changes.

The shared recorder now evaluates all inputs without asserting fidelity during
capture. Each row records value/key serialization results, typed String and JSON
Value deserialization results, and typed map-key round-trip results. Operations
carry explicit `ok`/`error`/`not_attempted` status; a serialization error prevents
only its dependent parse, not the independent value/key branch. Each preservation
boolean is false for mismatch, error or unattempted parsing. Error text and actual
typed values are retained instead of discarding later observations.

The existing test `corpus_round_trips_and_preserves_scalar_types` still asserts
string round trip, scalar type preservation and key round trip for **every** row.
It observes all rows first and reports all failures together. Ordinary invocation
without arguments also asserts fidelity. Only explicit `--observe` emits the
complete diagnostic array without enforcing preservation. Invalid CLI arguments
exit 2. Neither an observer exit 0 nor identical failing observations closes the
strict fidelity gate.

`scripts/compare_yaml_observations.py` requires exact original inputs/order,
all operation fields, coherent statuses and independently recomputed preservation
flags before comparing complete records. Its report separately identifies
`observations_equal`, baseline/patched fidelity results, every fidelity failure
and every changed field. Exit 0 means diagnostic equality only; invalid capture
or any differential mismatch exits 1. The original baseline `_10` failure remains
open regardless of diagnostic equality. The subsequent window validated the
comparator against real captures plus malformed/truncated/inconsistent negatives.

## Proposed next CPU2 commands

Require an explicit new grant, max two Cargo jobs and two test threads, offline
locked resolution and a ten-minute total process-tree bound. Retain all logs and
stop on the first unexpected command failure. No fetch/update, models or GPU.
These replace the original baseline-test-first ordering, which necessarily
stopped before any differential capture. From the adapter root:

```text
CARGO_BUILD_JOBS=2
RUST_TEST_THREADS=2
CARGO_NET_OFFLINE=true
cargo run --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2 --bin quoting-corpus -- --observe
cargo run --offline --locked --manifest-path compat/patched/Cargo.toml -j 2 --bin quoting-corpus -- --observe
python scripts/compare_yaml_observations.py <baseline.json> <patched.json> --output <comparison.json>
```

Capture each successful process's stdout bytes directly to its named JSON
artifact; keep stderr separate. Require 144 observations in each artifact. Report
both the differential equality result and the actual failed fidelity cases.

If granted and diagnostics complete, recreate the writable upstream test copy:

```text
python scripts/prepare_yaml_tests.py <new-disposable-root> --lock compat/upstream-tests/Cargo.lock
```

Run in that disposable root, preserving its upstream unsafe-code policy:

```text
cargo test --offline --locked -j 2 --test key_quoting --test key_edge_cases --test serialize_string_fields_quoted --test scientific_notation --test number_bases --test strict_booleans --test anchors --test merge_keys_serde --test attacks --test json_value_order
cargo test --offline --locked -j 2 --test basic_tests duplicate_keys
```

Strict fidelity tests remain available as separate acceptance commands:

```text
cargo test --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2
cargo test --offline --locked --manifest-path compat/patched/Cargo.toml -j 2
```

Both strict tests were subsequently rerun with explicit continuation permission;
each failed on the same two inputs. Future runs still require the coordinator's
explicit authorization to continue after an expected strict failure. Never
relabel that failure as a pass, skip the strict assertion,
or silently omit its failing input. Recheck all five lock hashes and the complete
vendor inventory afterward; prior 13-test adapter policy results remain separate.

## Manual testing

1. In an approved CPU2 window, run both `--observe` commands and the comparator.
   Expect 144 exact original inputs and explicit outcomes even after `_10`; report
   actual differential and preservation results independently.
2. On copies of the generated artifacts, remove a row or change a preservation
   flag. The comparator must reject the incomplete/inconsistent capture. Restoring
   the artifacts must restore the original diagnostic comparison result.
3. Run the strict acceptance commands only under the approved failure policy.
   Expect the baseline type-preservation gate to remain failing for `_10`; report
   patched results without assuming they match the baseline.
