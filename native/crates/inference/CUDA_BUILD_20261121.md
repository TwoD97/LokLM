# CUDA build acceptance — 2026-11-21

Attempt 5 successfully compiled and linked the four GPU examples at source `6f7b24931cd6dafa98d7c4a7d4e0cd25c7485017`. Cargo reported **16m59s**; the unchanged supervisor completed at **1316.610 seconds**, including a retained Visual C++ telemetry helper wait and separately authorized cleanup. Both command and supervisor exited 0, zero owned processes remained, and before/after source verification passed. No executable, model, device query, or GPU runtime was launched.

This is the first completed CUDA build recorded by this sequence. Attempts 1–4 and their failures/partial outputs remain preserved. `prior_attempt4_unchanged=true`; successful completion here does not rewrite their outcomes.

## Exact candidate

The command was:

```text
cargo build --offline --locked --manifest-path native/Cargo.toml -p loklm-inference --no-default-features --features gpu-cuda --example capabilities --example synthetic --example checked --example gpu_inventory --release -j 2
```

The retained target is `native/target-cuda-sm120-20261121`. This was a reviewed 2700-second inclusive window, two-CPU affinity, two Cargo/CMake jobs, NVCC threads 1, 6-GiB RAM floor and 20-GiB disk floor. Minimum observed free RAM was 11,645,083,648 bytes; minimum free disk was 69,287,755,776 bytes. Admission verified 292 retained cache records; final inventory records 495. Offline Cargo and disabled Git transport were retained; these are not a general network sandbox.

| Example | Bytes | SHA-256 |
| --- | ---: | --- |
| capabilities.exe | 152064 | 4d86d2a9a15a90e939c98d639e7e3137ba2bc1e01c47dce94591163cd3cd9538 |
| synthetic.exe | 42153472 | 01dae131f419074a27dc4e6a642de91283ffc5a9595f16b7e837325440bdd1e6 |
| checked.exe | 42872320 | d0245f859847fac4dbfd24620f68923f6f1a55f874cb936d04afd9186a6b2454 |
| gpu_inventory.exe | 38296064 | 0cca406d6b7a41e1892eea983208bc593629958bf8c874064ec22e413e7ce799 |

All four are under `native/target-cuda-sm120-20261121/release/examples`. These are development validation executables, not a packaged desktop release.

## Provenance and command audit

The reviewed supervisor is `native/artifacts/cuda-compile-20261121-attempt5/supervise.py`, SHA-256 `d05bfedbf44af20d88d4924eb03aa624789911183034daad6627ae152c0aceaf`. Its final `status.json` is `41d5d01fd99e4a436d2948c71757c2bc7d6e417e8f423764b1940cab619b3ddb`; `build.log` is `99517043835fda8708e2b592394139eb3fba4ed928bdbdc8e0acfd6fbaebe29c`. The companion [JSON evidence](CUDA_BUILD_20261121.json) pins these plus admission, cache, telemetry, source files, generated configuration, command logs and helper-cleanup artifacts.

The actual CMake cache records CUDA ON, Vulkan/OpenMP/NCCL OFF, CUDA13.3 `nvcc.exe`, `120a-real`, `host=x64` and `MultiThreadedDLL`. Its C and C++ flags include `/FI model_file_crt.h` and `-MD`. These generated values are configuration evidence.

Read-only audit of actual tracked compiler commands adds more specific evidence: eight non-CompilerId CL logs contain 128 C/C++ commands, all with `/MD` and forced `model_file_crt.h`. The current build-script output contains 31 actual NVCC commands, all using CUDA13.3, `compute_120a` to `sm_120a`, `--threads=1`, and host `/MD`. This is an incremental build; those 31 commands are not a claim that every retained CUDA object was rebuilt in this attempt. Prior cache identities were checked separately.

None of those 31 NVCC command lines mentions `model_file_crt.h`. Forced-header evidence is therefore limited to the inspected native C/C++ CL translation units; the generated project must not be used to claim equivalent CUDA command forcing. Final CRT object-directive/negative replay checks remain separate where required. Compiler success is not DLL loading, device compatibility, GPU placement/execution, or model-output proof.

Existing `cc::Tool::env` deprecation and disabled `Mtmd` warnings remain in the successful log. This was not warning-free acceptance.

## Retained helper cleanup

Cargo completed with exit 0, but one helper remained in the supervisor's Windows Job. A read-only query of supervisor PID26456's Job handle588 established sole membership PID21152. The exact process was VS2022 BuildTools `VC/Tools/MSVC/14.44.35207/bin/Hostx64/x64/vctip.exe`, created at `2026-11-21T19:35:47.925494Z` (FILETIME `134397633479254941`). Compiler cmd PID33972 had already exited 0.

After explicit coordinator authorization, the cleanup rechecked sole Job membership, full process identity and creation time using the opened process handle. Only that helper was terminated at `19:57:12.787102Z` and awaited successfully by `19:57:12.797293Z`. The unchanged supervisor then observed zero owned processes and completed normal source/cache/artifact verification. Its final defensive Job termination/close at `19:57:13.289668Z` occurred after quiescence. No unrelated process was touched. The complete observation and action are hash-pinned in the JSON.

Telemetry delivered 266 events, with zero dropped/errors/pending and a closed writer. The compiler's 16m59s and the supervisor's longer 1316.610s are intentionally reported separately.

## Remaining acceptance

Actual DLL resolution, loader/search-path admission, device enumeration, selected-device placement/compute proof, model generation/checked/embedding/reranking, performance and packaged footprint remain unrun. No default backend, production installation, deployment or model configuration changed.

## Manual testing

1. In this worktree, inspect `native/artifacts/cuda-compile-20261121-attempt5/status.json`; expect complete, exit0, owned0, source unchanged and prior attempt4 unchanged. Compare its hash with the companion JSON.
2. Hash the four example executables without executing them; compare sizes and SHA-256 values above. Check the historical attempt4 evidence still matches its admission records.
3. Inspect the pinned CMake cache, actual CL command logs and NVCC command lines. Confirm the documented architecture/CRT flags and the explicit CUDA forced-header limitation; do not infer runtime behavior from generated flags.
4. Inspect retained-helper cleanup evidence for exact Job membership, PID, creation identity and successful wait. Only a separately scheduled runtime grant may proceed to DLL admission/device/model checks; this compile-only record authorizes none.
