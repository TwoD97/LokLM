# Experimental mistral adapter slice

Read CAPABILITIES.md first. This independent crate supplies real capability and
admission checks, original checked-plan/schema validation, vector profile domain
separation, and an optional SDK ordinary-generation transport. It is not wired to
the application and does not implement Model::load or checked generation.

`transport::generate_ordinary_no_thinking` sends actual SDK requests to an already
loaded, explicitly named model, checks configured GPU device, uses actual
tokenizer counts, disables silent prompt truncation, bounds ordinary output,
filters private fields, polls Ticket while awaiting responses, and validates
terminal/usage data. It only represents the original ordinary non-thinking mode;
it must never replace checked mode. Its execution evidence is explicitly
Unobserved. No baseline, GPU, template, worker-quiescence or privacy parity is
claimed by that transport. Model ownership/loading/telemetry remain an integration
gap. The SDK owns additional request/token/buffer copies whose zeroization has
not been established.

Installed Rust/Cargo 1.95.0 meet the optional SDK's declared minimum. Approved
source preparation is complete: Cargo.lock records the exact git revisions and
reviewed grammar/template versions; the Windows-target source fetch passed.
The complete checksum-verified serde-saphyr 0.0.16 archive is vendored, with only
its runtime regex bound changed to core's existing =1.13.2 in two manifests.
Original/patched file hashes and lock differences are under provenance/.

The policy-only adapter now compiles: all 13 tests pass both without extra
features and with serde_json/preserve_order, and strict all-target Clippy passes.
The SDK transport remains uncompiled; no backend/GPU initialization or model
access occurred. The separately locked YAML probes now emit 144 identical
observations and 57 selected patched-package tests pass, but both strict fidelity
tests fail on `_10` and trailing-space inputs. See compat/OBSERVATION_RESULTS.md;
equal defects are not general YAML fidelity or SDK acceptance. VALIDATION.md records exact
commands, counts, the four-line warning fix and the released CPU2 slot;
SOURCE_STATUS.md records dependency provenance and remaining gates.

## Next acceptance commands (require coordinator resource slot)

From this directory, in separately approved compiler slots:

```powershell
$env:CARGO_BUILD_JOBS = '2'
$env:RUST_TEST_THREADS = '2'
cargo test --offline --locked --no-default-features -j 2
cargo test --offline --locked --no-default-features --features serde_json/preserve_order -j 2
cargo check --offline --locked --no-default-features --features cuda -j 2
cargo tree --offline --locked --no-default-features --features cuda -e normal,build
```

Inspect the tree for absence of `llama-cpp-2`, `llama-cpp-sys-2` and llama vendor
build edges; a policy-only tree must omit mistral/Candle. A lock package inventory
alone is not compiled-dependency or binary evidence. On an Apple GPU host, use `metal` instead
of `cuda`. `sdk` alone and `cuda,metal` are deliberately rejected combinations;
the Cargo dependency build can fail earlier if that host lacks both toolchains.

The SDK wait-cancellation test is `cargo test --offline --locked --no-default-features --features
cuda --lib transport::tests::cancellation_drops_a_pending_wait_without_gpu_or_model
-j 2`; it builds the GPU library but never initializes a device/model. Runtime
model commands are deliberately deferred: there is no safe runnable loader or
telemetry harness in this slice, and inventing a CLI command would imply one.
L01 must first wire verified local artifact ownership, template fixtures and GPU
execution observation, then request the serialized baseline evaluation slot.
See compat/README.md for scoped YAML evidence and remaining topology/JSON gates.

## Manual testing

1. Run the no-model tests in an approved CPU slot; expect rejection of stale or
   canceled tickets, unknown/stale/wrong-device/insufficient VRAM, arithmetic
   overflow, wrong artifact claims, unsupported GGUF embeddings/ranking and
   bounded128+constraint composition.
2. Check the existing core fixture compatibility tests preserve ordered schema,
   language and original citation validation; no prepared plan may authorize
   checked SDK generation.
3. Build only one GPU feature and inspect dependency trees as above; verify the
   application integration later compiles out the unselected engine as well.
4. After a separate runtime harness is reviewed, test ordinary generation with
   literal role/think delimiters, delayed responses, cancellation/revocation,
   malformed usage and terminal reasons; require observed GPU execution before
   enabling application routing. Follow PATCH_PLAN for checked parity acceptance.
