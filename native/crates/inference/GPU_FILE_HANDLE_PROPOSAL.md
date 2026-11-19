# Same-handle model loading — proposal only

**Historical proposal at `40ff9640`; the coordinator approved its code-only scope.**
The subsequent implementation and its still-unrun validation gates are documented
in [GPU_FILE_HANDLE.md](GPU_FILE_HANDLE.md). The original text below records the
proposal boundary, not the current implementation status.

Requested after CPU validation of `53b22168`. **No implementation, build or runtime
test of this proposal has been performed.** Review/authorization is required
before editing the bridge. The pathname-rebinding gate in `GPU_LOADER.md` remains
open; passing those CPU tests does not establish native artifact identity.

## Problem and exact boundary

The current GPU adapter holds a Windows read-only-sharing File while hashing and
loading, but both verification and native loading reopen a pathname. A changed
ancestor directory/reparse binding can select a different file even while the
original file object remains protected. Canonicalization alone is not proof that
native code consumed the hashed object.

Proposed first target: existing Windows MSVC build only, explicit single-file
canonical GGUF profiles, common-only bridge plus separately selected CUDA build
later. No engine source, crate version, dependencies, lock or desktop/core/UI
changes. Non-Windows remains unsupported by this adapter until its own file
immutability and handle rules are reviewed. Do not weaken the guard for portability.

The existing wrapper/sys version stays **0.1.161**, authenticated by
`VENDOR_SOURCES.json` (wrapper repository revision
`e7af607ebd5ec2932709ef918c17cca2f9b0fce4`; this is not claimed to be a separate
llama.cpp submodule revision). Exact source facts already read:

- `llama.cpp/include/llama.h:529` exposes
  `llama_model_load_from_file_ptr(FILE*, llama_model_params)`.
- `src/llama.cpp:489–496` sends that stream to the loader with an empty pathname
  and empty split list. The proposed bridge must never fall back to a filename.
- `src/llama-model-loader.cpp:675–698` reads GGUF metadata from that FILE and
  constructs `llama_file(file)`. Tensor offsets use the same file object. The
  FILE branch does not load companion splits; reject split metadata explicitly
  rather than accidentally admitting an incomplete model.
- `src/llama-mmap.cpp:98` uses `owns_fp(false)` for the supplied FILE. Its destructor
  does not close that borrowed stream. The caller therefore needs an owner.
- The Windows mmap implementation calls `_fileno`/`_get_osfhandle`, creates its
  read-only mapping from that handle and owns mapping/view cleanup. Model code
  retains mappings after loading (`llama-model.cpp:1957–1958`). Keep the FILE owner
  until model destruction anyway; do not depend on an assumed early-close option.

## Proposed safe API and files

Wrapper additive Windows/common API:

```rust
LlamaModel::load_from_open_file(
    backend: &LlamaBackend,
    source: &mut std::fs::File,
    params: &LlamaModelParams,
) -> Result<LlamaModel, OpenModelFileError>
```

The mutable borrow expresses exclusive cursor use during the call. The returned
model owns a native duplicate/stream, so it does not borrow the Rust File after
return. This API proves which open file is used, not its digest or protection
against writes through other handles. The inference adapter separately provides
the private Windows share guard, hash check and serialized ownership. No safe API
accepts arbitrary `FILE*`, CRT descriptor or integer Win32 handle.

Private C ABI in `wrapper_common.h/.cpp`, with implementation isolated in a
reviewable `model_file_impl.h`:

```c
struct llama_rs_model_file;
// source_handle is borrowed; success returns ownership of only a duplicate.
llama_rs_model_file * llama_rs_model_file_open_win32(void * source_handle);
llama_model * llama_rs_model_file_load(llama_rs_model_file *, llama_model_params);
void llama_rs_model_file_free(llama_rs_model_file *);
```

Opaque state contains the CRT stream and no pathname. Rust uses only an opaque
RAII owner. Proposed wrapper files: new private `src/model_file.rs`, registration
in `src/lib.rs`, additive loader and optional owned-stream field in `src/model.rs`.
Existing pathname constructors initialize that field to None and preserve their
historical behavior. `LlamaModel::drop` must call `llama_free_model` **before** the
stream field's destructor calls the matching C free function. Context lifetimes
continue to prevent model destruction while a context exists.

Inference changes are limited to `src/llama.rs` and `src/llama_gpu.rs`:

1. Open the guarded source once. Hash the **same open File** using a private
   `verify_open_file(&mut File, expected_sha, Ticket)` helper with bounded reads
   and Ticket checks. `verify_file(path,...)` can remain a historical metadata/test
   convenience wrapper, but GPU loading must no longer use it.
2. Seek the source to zero before and after hashing. Pass that File to the native
   loader for dry simulation and real loading; never resolve/reopen its pathname.
3. Runtime owns the original guarded File in a private mutex instead of retaining
   a PathBuf. Exact-profile resimulation acquires that same File with Ticket checks
   under the existing runtime gate. No File clone or raw handle escapes to callers.
4. Preserve public GPU request/report/operation signatures and numeric policy.
   Record a file-loader provenance version; do not claim changed arithmetic merely
   because the loading transport changed. Any discovered native policy change
   would require a separately justified numeric identity update.

Additional scope: sys include/rerun entries, source/patch manifests, native
dependency-mocked file suite, harness null/lifecycle tests, and a disposable Windows
file fixture. Estimated additional production surface is 150–250 C++/Rust lines
plus explicit failure/lifecycle tests; the eventual exact diff governs review.

## CRT provenance and build gate

Current cached Windows CMake evidence (`llama-cpp-sys-2-3472ffa42bf1b429`): native
libraries static (`BUILD_SHARED_LIBS=OFF`), RelWithDebInfo/Release C++ flags `-MD`,
CUDA/Vulkan/Metal/OpenMP off. Build.rs defaults `LLAMA_STATIC_CRT` false and sends
that selection to CMake. However, wrapper_common.cpp is built separately through
`cc::Build`; the existing defaults are not enough to assert future CRT compatibility.

Proposed implementation must explicitly constrain/verify the common wrapper and
native llama library to the same MSVC dynamic, non-debug CRT family for this first
bridge. Fail the bridge build for static CRT, mixed debug CRT, unreviewed dynamic
llama linkage or unsupported target; never silently pass FILE between unmatched
CRT instances. Record actual wrapper object `/DEFAULTLIB` directives and native
compile/link flags in the scheduled validation. Keep these checks narrowly tied
to the Windows common bridge, not a dependency upgrade or toolchain install.

All `_open_osfhandle`, `_fdopen`, `_fseeki64`, `setvbuf`, `_close` and `fclose`
operations occur in C++ built against the validated CRT. Rust never constructs,
dereferences or frees a CRT FILE. A DLL boundary is not automatically safe just
because both sides use C signatures; Microsoft requires compatible CRT state
for these objects. [Microsoft CRT boundary guidance](https://learn.microsoft.com/en-us/cpp/c-runtime-library/potential-errors-passing-crt-objects-across-dll-boundaries?view=msvc-170)

## Ownership, duplicate, cursor and close sequence

1. C++ checks null/invalid source handles and disk-file type (not directory,
   pipe, console, process pseudo-handle). It borrows the live File handle only
   during this call. No guessed invalid handle goes to a CRT invalid-parameter
   handler. Failure returns a typed/static error, never a path or token dump.
2. Duplicate into this process with inheritance disabled and `DUPLICATE_SAME_ACCESS`.
   Never use `DUPLICATE_CLOSE_SOURCE`. Verify duplicate object identity/type with
   handle metadata. Failure leaves the original owned Rust File untouched.
3. `_open_osfhandle(duplicate, _O_RDONLY | _O_BINARY)` transfers ownership to a CRT
   descriptor **only on success**. Descriptor zero is valid. On failure, close the
   duplicate with CloseHandle; on success, that handle must not also be closed
   manually. [Microsoft _open_osfhandle](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/open-osfhandle?view=msvc-170)
4. `_fdopen(fd, "rb")` transfers descriptor ownership to the stream on success.
   On failure, close the descriptor exactly once with `_close`; after success,
   only `fclose` closes stream/descriptor/duplicate. Never close the Rust original.
   [Microsoft _fdopen](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/fdopen-wfdopen?view=msvc-170)
5. Configure the fresh stream as unbuffered before any read, clear error state and
   seek to offset zero, checking every return. This avoids mixing buffered CRT
   read-ahead with the pinned Windows `llama_file` implementation's direct ReadFile
   and SetFilePointerEx operations. No arbitrary embedded-GGUF offset is accepted.
6. Duplicated handles share the file position; duplication does **not** supply an
   independent cursor. Hashing, dry loading, real loading and resimulation must
   remain sequential under the private source/runtime gate. The pinned loader's
   supplied-FILE wrappers are local to loading; runtime decoding reads retained
   weights/mappings, not that FILE cursor. Retain the stream for the whole model
   lifetime rather than generalizing this pin-specific finding to other versions.
   [Microsoft DuplicateHandle](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-duplicatehandle)
7. All native exceptions stay inside the C boundary. Constructor, stream setup,
   seek, GGUF parsing, progress cancellation, failed model creation, later placement
   rejection and Rust unwind paths release only what they own. Successful native
   models are freed before their retained stream. The original File guard lives
   through model destruction. Read-only mmap handles/views remain model-owned;
   neither fclose nor original File cleanup substitutes for llama_free_model.

No global invalid-parameter handler, locale, logger, cwd or process-wide file mode
changes are permitted. A raw FILE pointer must not be persisted in logs or reports.

## Negative and compatibility validation plan

Before any GPU model run, a separately scheduled CPU2 window would cover:

- Production helper with mocked native load and controllable duplicate/open/fdopen/
  seek/allocation failures: close-once counts at every transition, descriptor 0,
  null/wrong-type/foreign handles, original handle still usable, no thrown C++
  exceptions or FILE pointers crossing into Rust.
- Actual disposable Windows binary fixture opened once with read-only sharing:
  hash that handle; change an ancestor/path binding where supported (otherwise
  use a controlled rebound lookup fixture); native test reader consumes only the
  original bytes through the handle. Also test direct replacement/write denial,
  DE/EN Unicode paths, NUL/CRLF/arbitrary bytes and nonzero initial cursor.
- Repeated serialized dry/real mock loads and hashing despite the shared duplicate
  cursor. No independent-cursor assumption. Count owned handles before/after in
  the isolated test process; separate external process changes from leak evidence.
- Invalid/truncated/split/misaligned synthetic GGUF input; no basename/split-path
  fallback. Progress callback revocation and successful native return followed by
  Ticket revocation both clean up and publish nothing.
- Mock model teardown verifies native model/mappings close before FILE and before
  original guard. Compile-fail lifetime checks plus Send/!Sync behavior preserve
  the existing model/context contract. No independent stdio heap frees.
- Existing original parser/checked-thought/schema fixtures and all observation/
  memory suites still pass. Lock and engine feature isolation remain unchanged.
- Inspect wrapper and llama object CRT directives, not just Rust/CMake defaults;
  incompatible configured CRT/linkage is rejected by a targeted build-negative.

Later actual-GPU validation must use the already-approved explicit model files,
same-handle hash provenance, observed placement/compute and actual source mapping
checks for each operation. It stays separately scheduled; no model read or GPU
initialization is authorized by this proposal.

## Manual testing

1. Review the API, CRT gate and ownership transitions above before approving bridge
   edits. Confirm the previous pathname loader remains an explicit release gate.
2. After implementation and a CPU slot, run the disposable file/ownership tests
   and existing inference/harness/native suites. Expect original-handle bytes after
   a path rebind, exact cleanup on every failure and no model/GPU initialization.
3. Review recorded CRT/linkage evidence and negative build selection. Do not accept
   matching filenames, path hashes or a successful compile as proof of FILE ABI
   compatibility or artifact identity.
4. Only after a distinct model/GPU slot, rerun actual pinned-model operations and
   cancellation, recording artifact/driver/build provenance. Keep existing user
   app/data and unrelated jobs untouched.
