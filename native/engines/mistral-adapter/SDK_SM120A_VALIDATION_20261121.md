# Windows SM120a compiler attempt, 2026-11-21

The first explicit SM120a SDK compiler attempt is incomplete. It reached the supervisor's deadline condition before SDK checking completed. No linking, model, device, runtime topology or cancellation acceptance is claimed.

## Source and command identity

The adapter was clean at commit `d0ddb34c65e064b37c7fe19b84594e032a0f5e0f`, repository tree `57eae40a583d3ee26c0907c870a98295ade0875c`, adapter tree `3e15a14b71bbc37e35af28c50d0b7265603dae60`. All seven source-plan files, 876 selected CUTLASS files, cudaforge dependency source and five locks verified identically before and after.

The command was `cargo check --offline --locked --no-default-features --features cuda --all-targets -j 1 -vv`, with explicit `CUDA_COMPUTE_CAP=120a`, `NVCC_APPEND_FLAGS=-Xcompiler=/Zc:preprocessor --verbose`, process-local VS2022/CUDA13.3, no-lazy/no-transport Git and a fresh independent target. No previous SM80 outputs were reused. One Cargo/CUDAFORGE/Rayon worker ran inside an owned hidden Windows Job with two-CPU affinity, a 6GiB free-memory floor and 20GiB initial free-disk admission.

Initial disk free was 72,838,127,616 bytes. Initial host free RAM was 21,699,330,048 bytes; minimum observed free RAM was 18,946,404,352 bytes. The retained target contains 879,445,905 bytes. These are partial-build measurements, not final installer/runtime footprint.

## Terminal result and timing deviation

The child exited 124 after deadline termination; the supervisor exited 1 and reported zero active Job descendants. A subsequent exact-PID check found neither the child PID14388 nor supervisor PID26144. CPU2 was released; no retry or diagnostic followed.

The configured bound was 900 seconds, but the recorded elapsed duration is **974.516 seconds**, an overrun of **74.516 seconds**. The last nominal 60-second tool wait returned a reported 614.9826 seconds. The cause is not established. This is retained as a supervision/timing deviation, not labeled compliance with the requested hard bound. The original status and supervisor were not rewritten to hide it. A later supervisor review should distinguish timeout-condition observation, termination call and process-quiescence timestamps before another hard-bound claim.

## Actual compiler-command evidence

Cargo `-vv` exposed live nvcc output in this attempt. On Windows, nvcc put `/Zc:preprocessor` in an expanded response file, then executed `cl.exe @that-file`; the initial same-line extractor therefore reported zero. That original output remains unchanged.

A separate read-only extractor joined the exact normalized response-file path to the following actual `cl.exe` command within three log lines. It found **17 pairs**, including the formerly failing `src/reduce.cu`, and **13 actual `cicc` command lines with `-arch compute_120a`**. This closes the narrow observation that the conforming-preprocessor flag reached the inspected host commands and the inspected device compiler commands targeted SM120a. It does not establish success of every source or the full SDK. Thirteen partial PTX/native outputs are hashed in the report.

Artifacts are retained under:

`C:/Users/denys/AppData/Local/LokLM-build-cache/mistral-fb4cdc3-sm120a/sdk-compile-20261121-attempt1`

The raw `build.log` SHA-256 is `222ef8ff64b2dd5eb54330359da8506fca8ff0a12cfa71001f5e0e34427ac235`. `host-response-evidence.json` retains full paired lines and architecture commands. `provenance/sdk-sm120a-validation-20261121.json` records the source identities, exact status, artifact hashes, partial outputs and timing deviation. The supervisor source hash remains `ffe67df2078d6a667535554fafbf8c021706259f0c21587bc1cf1177e2f62e6e`.

## Remaining gates

Full SDK compilation and actual linking remain open. Windows paged-attention and baseline model capability gaps remain as described in the source plan. This compile-only run did not query a device, initialize a model/backend or execute a test binary. Any later same-configuration continuation must verify source, flags and target identity and receive a new bounded slot; this report authorizes no continuation.

## Manual testing

1. Verify the compact report's source/lock identities and hashes against the retained raw status and logs. Confirm both before/after identities match.
2. Inspect the `reduce.cu` resource expansion and matching `cl.exe @...res` command, plus the corresponding `compute_120a` line. Expect actual command evidence, not only an environment declaration.
3. Verify the unchanged original same-line extractor output is zero and the separate response-file-aware evidence explains the difference.
4. Confirm exit124, zero owned processes and the explicit 974.516-second elapsed value. Do not call the incomplete compiler gate or the 900-second hard-bound gate passed.
