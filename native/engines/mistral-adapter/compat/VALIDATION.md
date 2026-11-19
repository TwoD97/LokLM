# YAML compatibility window: stopped on baseline failure

At source commit `95a1e526`, the approved CPU2 window stopped after the first
command, exactly as required:

```text
CARGO_BUILD_JOBS=2
RUST_TEST_THREADS=2
CARGO_NET_OFFLINE=true
cargo test --offline --locked --manifest-path compat/baseline/Cargo.toml -j 2
```

Compilation succeeded, then the test exited **101** after **24.31 seconds**:
**0 passed, 1 failed**. The complete wrapper exited after 24.33 seconds, well
inside its ten-minute process-tree stop bound. Cargo, its test process and the
wrapper exited; CPU2 was explicitly released to the coordinator before reporting
documentation was written.

`corpus_round_trips_and_preserves_scalar_types` failed at `quoting.rs:71` for
synthetic input `_10`: deserialization into `serde_json::Value` produced
`Number(10)` instead of `String("_10")`. The preceding typed-String round-trip
assertion succeeded for this input, showing why that check alone is insufficient.
This execution used the **unpatched** registry serde-saphyr 0.0.16 and archived
regex 1.12.2 / regex-automata 0.4.13 / regex-syntax 0.8.8, with the previously
documented controlled common dependencies. It is not evidence that the manifest
patch caused the failure.

Read-only inspection of the checksum-verified source explains this result:
`src/ser_quoting.rs::is_numeric_looking` requires an initial digit for decimal
numeric-looking strings, whereas `src/parse_scalars.rs` decimal parsers skip
underscores at any position. `src/de.rs::deserialize_any` then attempts integer
parsing for a plain scalar. This is a source-level explanation of the observed
baseline behavior, not a runtime comparison with the patched package.

The patched test, both corpus runs, the ten selected upstream targets and the
duplicate-key filter **did not run**. No complete JSON corpus artifacts were
produced, so nonempty structural equality and quoting parity remain unproved.
Do not count the baseline's successful compilation as compatibility acceptance.

All five main/vendor/probe lock hashes remained identical before and after;
`../provenance/yaml-validation.json` records exact command, timing, result, hashes
and stdout/stderr digests. `yaml-baseline-test-failure.txt` retains the complete
test stdout. The 434-file vendor inventory was independently reverified after
the failure. No source, manifest, lock, dependency, feature, toolchain or corpus
was changed during the window. No fetch, SDK compilation, GPU/model or UI
operation occurred.

The separate 13-test adapter policy passes in normal and preserve_order modes
and strict Clippy result remain as recorded in `../VALIDATION.md`; they do not
cover this YAML defect. SDK transport, checked/private phase composition,
baseline embedding/reranking and full engine acceptance remain incomplete.

## Next decision

Keep the strict scalar-type assertion and `_10` case as a failing fidelity gate.
The coordinator subsequently authorized a code-only diagnostic observation mode
that records all cases and their typed outcomes without asserting success,
allowing a regex-family comparison while retaining the failed fidelity result.
See OBSERVATION_PLAN.md for the implemented but uncompiled recorder and exact
next commands. Equality of two defective outputs must not be reported as scalar
preservation. No vendor source fix is included; further compilation requires a
new coordinator grant.

## Manual testing

1. In a new approved CPU2 window, rerun the exact locked offline baseline command
   above at the recorded source revision. Expect the `_10` scalar-type assertion
   to fail, with zero tests passing and one failing.
2. Compare all five lock hashes to `../provenance/yaml-validation.json` and run
   `python scripts/vendor_serde_saphyr.py --verify` from the adapter root. Expect
   unchanged hashes and 434 verified source files.
3. Preserve the failure if preparing an independently approved observation mode;
   never remove the input, relax the fidelity gate or count absent corpus output
   as equality.
