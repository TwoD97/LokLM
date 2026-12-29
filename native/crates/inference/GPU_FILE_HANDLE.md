# Same-open-object model transport — code-only checkpoint

Historical code checkpoint at `44b1aaf8`. Subsequent partial CPU validation and
the effective native CRT build failure are recorded in
[GPU_FILE_VALIDATION.md](GPU_FILE_VALIDATION.md). The original status below is
retained to identify what had, and had not, run when this source was committed.

Implements the reviewed proposal at `40ff9640`, after source `53b22168` and its
separately recorded CPU evidence. **No compiler, native fixture, Cargo test, GPU
initialization or model load has run for this change.** Previous CPU results do
not validate this new transport. The loaded-artifact identity and CRT/runtime
acceptance gates remain open.

## Behavior and ownership

`Model::load_on_gpu` opens the existing Windows read-only-sharing guard, hashes
that exact `File`, rewinds it and transfers ownership to `Runtime::source` behind
a private mutex. Initial dry and real loads, and later exact-context resimulation,
all use that object. No pathname is stored in Runtime or reopened by these paths.
The historical public `verify_file` and wrapper pathname loader remain separate
fixture/convenience APIs; the GPU adapter never uses them.

The additive wrapper API is:

```rust
LlamaModel::load_from_open_file(
    &LlamaBackend,
    &mut std::fs::File,
    &LlamaModelParams,
) -> Result<LlamaModel, OpenModelFileError>
```

The private native bridge type-checks the borrowed disk handle, duplicates it
without inheritance and checks object identity. `_open_osfhandle` adopts only the
duplicate; descriptor **0 is success**. `_fdopen` adopts that descriptor. Each
transition keeps exactly one cleanup owner. A fresh unbuffered stream is rewound
before metadata parsing and again before `llama_model_load_from_file_ptr`.
Exceptions become fixed typed failures; neither paths nor native diagnostics
enter those errors. Split metadata of **any value/type** under any of the three
known split keys is rejected before model load, with no companion-file fallback.

Duplicated handles share a cursor. Hashing and native loads are sequential;
resimulation holds the source mutex under the complete-operation GPU gate.
Successful models retain their stream. Wrapper `Drop` frees the native model
before stream/descriptor/duplicate cleanup; application field order then closes
the original guard. The application owner is assembled **before** its final
fallible Ticket check, so cancellation there preserves the same drop order.
Ticket revocation also takes precedence over native errors and discards successful
owned results before publication.

The Windows/common wrapper model gains a private stream-owner field, so that
configuration no longer uses `repr(transparent)`. It remains opaque Rust storage;
no native cast or ABI uses its struct layout. Existing pathname construction sets
that field to `None`. Non-Windows open-file loading explicitly returns Unsupported.
Existing operation signatures, exclusive observed-context borrowing, checked
output and ordinary-generation contracts are unchanged.

`GpuLoadReport::file_transport()` identifies `same-open-object-win32-crt-md-v1`.
This is artifact transport provenance, **not** achieved execution or a new claim
of numerical equivalence. The previously versioned GPU numeric fingerprint remains
unchanged: no precision/profile/engine setting changed in this slice.

## CRT and source boundary

Only Windows MSVC static native libraries with the application dynamic nondebug
CRT are admitted. Policy rejects configured static CRT, shared libraries, debug
native profiles, `crt-static`, unsupported runtime overrides and conflicting
flags. The common-wrapper compiler arguments are checked. `model_file_crt.h` is
included in the bridge and forced into native C/C++ compilation, checking actual
translation-unit macros and emitting an MSVC mismatch tag. Unsupported builds
fail; they do not silently switch runtime selection. Non-common/non-Windows
historical builds do not acquire this CRT policy. This is source-level enforcement,
not a substitute for later object-directive and disposable runtime checks.

All vendor edits remain inside the authenticated 0.1.161 wrapper/sys packages;
no `llama.cpp` engine source, dependency, lock, core, desktop or UI changed.
Existing MIT/Apache notices and original `VENDOR_SOURCES.json` are retained.
`VENDOR_PATCH.json` and `vendor-observation.patch` include the full cumulative
patch against both authenticated archives, rather than attributing old patches
to this new slice. Their current cumulative inventory has 9 changed original
files, 18 added files, 2 original lines removed and 2,836 added lines.

| Artifact | SHA256 |
| --- | --- |
| `native/Cargo.lock` (unchanged) | `236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21` |
| `VENDOR_PATCH.json` | `24f9cab006120ba41a857e507b7bb62ac0c98a25afd3d67a84fc7ffc3d547b86` |
| `vendor-observation.patch` | `5687b21b816968bede662d7068eb3be5d735c479ef44a18dd89035dda22b76d4` |

New vendor files: wrapper `src/model_file.rs`; sys `model_file_state.h`,
`model_file_impl.h`, `model_file_crt.h`, `model_file_build_policy.rs`, and
`tests/model_file_state.cpp` / `tests/model_file_windows.cpp`. Existing wrapper
model/lib, sys build/package/common bridge, inference loader/runtime, harness and
native test runner contain the corresponding narrowly scoped changes.

## Prepared checks — all execution pending

| Check | Actual boundary it will exercise |
| --- | --- |
| `model_file_state.cpp` | Production ownership algorithm with injected native dependencies: descriptor 0, duplicate/identity/descriptor/stream/seek/parse/load failures, exceptions, consumed-once state, close-once and model-before-stream cleanup. No fake fd reaches CRT. |
| `model_file_windows.cpp` | Real Win32 duplication and CRT stream handling on disposable Unicode files, NUL/CRLF/binary bytes, null/wrong-type source, surviving original handle, shared-cursor rewinds, repeated failure handle counts. GGUF/model functions are explicit dependency doubles. |
| Actual ancestor rebind branch | Attempts directory rename under an open guarded file and creates replacement path. If OS refuses, prints **SKIP**, not pass; that acceptance item stays open. |
| Wrapper source harness | Real GGUF metadata parser with synthetic truncated input and all three split keys, including unexpected BOOL types; no model or backend initialization. Write/delete denial, consumed stream and original-file survival. |
| Inference tests | Same opened object still hashes correctly after path rebind; clone cursor rewinds, mismatched digest and Ticket revocation. This fixture uses a rename-capable std File, separately from the production Windows sharing guard. |
| CRT negatives / policy tests | `/MT` and `/MDd` must fail specifically at the bridge guard, never execute; pure build-policy tests reject unsupported settings. |

Not covered by those proposed CPU checks: a valid GGUF native model/mmap lifetime,
actual-model cancellation during load and immediately before publication, CUDA
compiler/runtime ABI, GPU placement/compute, performance, or any installation.
Unusual GGUF alignment/large metadata behavior beyond the prepared truncated and
split cases remains untested. Existing strict warning-free **wrapper** Clippy gate
also remains open; previous dependency-cap behavior is not a new pass.

## Exact next validation commands

Run only after the coordinator grants the bounded CPU2 slot, from this worktree.
Capture each exit code independently; stop on failure or the granted deadline.
Native CRT enforcement can rebuild the cached native library despite no dependency
change, so no promise that the entire sequence fits one short window is made.
No `--all-features`, GPU/backend feature, download or upstream dev lock is allowed.

```powershell
$env:LIBCLANG_PATH = (Resolve-Path native/scratch/tools/libclang/libclang-18.1.1.data/platlib/clang/native).Path
$env:CARGO_BUILD_JOBS = '2'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '2'
$env:RUST_TEST_THREADS = '2'
& ./native/crates/inference/run-native-mocks.ps1
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-inference
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features
cargo test --locked --offline --manifest-path native/Cargo.toml -p loklm-observation-tests --lib
cargo rustdoc --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --lib -- --test --test-args RegisteredGpu
cargo rustdoc --locked --offline --manifest-path native/Cargo.toml -p llama-cpp-2 --lib -- --test --test-args new_context_observed
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --all-targets -- -D warnings
cargo clippy --locked --offline --manifest-path native/Cargo.toml -p loklm-observation-tests --all-targets -- -D warnings
cargo tree --locked --offline --manifest-path native/Cargo.toml -p loklm-inference --no-default-features
```

After the actual build, inspect `dumpbin /directives` for the newly produced
wrapper and GGUF/llama objects and record exact source/object hashes and CMake
CRT/cache selection. Do not reuse old object hashes as new evidence. A later
separate model/GPU window is required for same-object mmap/model and execution
acceptance. No model window is implied by the commands above.

## Manual testing

1. Review the scoped diff and cumulative vendor manifest; confirm unchanged lock,
   engine source and original application. Treat this checkpoint as uncompiled.
2. In a granted CPU2 slot, run the commands above. Require each ownership/metadata
   test to pass. Record an ancestor-rename SKIP as an unresolved case. Confirm
   `/MT` and `/MDd` fail at the intended guard rather than another compiler error.
3. Inspect actual CRT directives and new artifact hashes, then review the explicit
   wrapper warning boundary. A compiler pass alone is not FILE ABI acceptance.
4. After separately scheduled GPU/model validation, check original model hashes,
   file transport report, loaded placement, fresh per-request compute and source
   correctness. Exercise cancellation and rejection without fallback. Existing
   app/data must stay intact; no installer replacement is part of this slice.
