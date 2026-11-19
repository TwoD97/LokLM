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

The optional SDK pin requires Rust >=1.95. No Cargo fetch/build, tests, GPU
initialization or model access was performed during the initial code-only slice;
rustfmt/source review and any later authorized checks are reported separately.
No lockfile is supplied because creating one resolves optional dependencies and
was excluded from the initial resource grant.

The subsequently approved `cargo test --offline --no-default-features -j 2`
attempt exited **101 before compilation**: Cargo cannot check out the pinned
optional mistralrs revision because its git checkout is not cached. No tests ran,
no source was fetched, and no lockfile was created. The CPU2 slot was released.
Installed Rust/Cargo are both 1.95.0, matching the SDK's declared minimum; see
FETCH_PLAN.md for the separately gated source/lock preparation.

The later authorized lock-resolution attempt populated the two exact git source
checkouts but exited **101 after 20.4 seconds**: serde-saphyr 0.0.16 requires
`regex <1.13`, conflicting with core's `=1.13.2` pin. No lockfile, compilation or
test execution resulted; conditional archive fetch was not run. See
REGEX_COMPATIBILITY.md for the proposed minimal fix, still awaiting review.

## Next acceptance commands (require coordinator resource slot)

From this directory, with network/fetch approval and reviewed Rust toolchain:

```powershell
$env:CARGO_BUILD_JOBS = '2'
cargo test --no-default-features -j 2
cargo check --no-default-features --features cuda -j 2
cargo tree --no-default-features --features cuda -e normal,build
```

Inspect the tree for absence of `llama-cpp-2`, `llama-cpp-sys-2` and llama vendor
build edges; a policy-only tree must omit mistral/Candle. Cargo can resolve/fetch
optional git dependencies even for policy tests, so `--offline` is appropriate
only after the exact dependencies are already cached. Once a reviewed lockfile
exists, repeat commands with `--locked`. On an Apple GPU host, use `metal` instead
of `cuda`. `sdk` alone and `cuda,metal` are deliberately rejected combinations;
the Cargo dependency build can fail earlier if that host lacks both toolchains.

The SDK wait-cancellation test is `cargo test --no-default-features --features
cuda --lib transport::tests::cancellation_drops_a_pending_wait_without_gpu_or_model
-j 2`; it builds the GPU library but never initializes a device/model. Runtime
model commands are deliberately deferred: there is no safe runnable loader or
telemetry harness in this slice, and inventing a CLI command would imply one.
L01 must first wire verified local artifact ownership, template fixtures and GPU
execution observation, then request the serialized baseline evaluation slot.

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
