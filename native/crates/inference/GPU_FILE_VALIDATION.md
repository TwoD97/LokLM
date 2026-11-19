# FILE transport CPU checkpoint — partial, not GPU acceptance

Tested source: **`44b1aaf8d67222f44cf4034d887e16888dc30130`**. Windows MSVC,
cached application lock, offline, Cargo/CMake/test maximum 2 threads. Window
2026-11-19 **22:10:38–22:13:10 UTC**, explicitly released after every issued
command exited. No source repairs during testing. No real model, backend/GPU
initialization, UI, external service changes or downloads.

| Completed check | Result |
| --- | --- |
| Native observation state / native observation / native memory suites | 3 pass |
| Production FILE ownership state with injected dependencies | pass |
| Actual Win32/CRT file fixture, metadata/model doubles | pass |
| Actual guarded-file ancestor rename | **SKIP: filesystem denied rename; unresolved** |
| Mock CRT `/MT` and `/MDd` compilation | both rejected at intended header guard |
| Pure CRT build-policy unit test | 1 pass |
| Default inference | 24 pass |
| No-default inference | 5 pass |
| Actual-source wrapper harness, including real metadata-only GGUF parser | 8 pass |
| RegisteredGpu / new_context_observed compile-fail doctests | 1 pass each, 87 filtered each |
| Strict all-target inference default/no-default and harness Clippy | all 3 commands exit 0 |
| Locked no-default dependency tree | llama excluded |

Dependency warnings remain: deprecated upstream `cc::Tool::env` and unused Mtmd
variant. The separate **warning-free wrapper** gate is still open; successful
strict application/harness checks do not erase dependency warnings.

## Unexpected effective-build finding — stopped immediately

The first actual native-build provenance check found **no forced CRT header** in
the current CMake cache or generated native project. No further compiler or test
command was launched after that finding, and no object-directive acceptance was
claimed. The explicit native `/MT`/`/MDd` negatives above cover the test bridge,
not an effective CRT assertion in the actual GGUF/llama build.

Read-only diagnosis after CPU release:

- Sys build script ends with `.always_configure(false)`. Pinned cmake **0.1.58**
  `src/lib.rs:826–830` skips its configure command if the cache exists. Actual build
  output for both `3472ffa42bf1b429` and `5617bf9f5e611f8d` explicitly reports
  `Skipping configuration step`.
- Current `3472ffa42bf1b429/out/build/CMakeCache.txt` still has only existing
  `/O2 /DNDEBUG /Ob2 -nologo -MD -Brepro -W0` C/CXX flags. Its generated
  `ggml-base.vcxproj` timestamp is 21:17:42 UTC, before this window, and lacks the
  guard. The selected RelWithDebInfo runtime is MultiThreadedDLL.
- Actual `ggml-base.tlog/CL.command.1.tlog` contains C `/TC` and C++ `/TP` records,
  including `ggml.c` and `gguf.cpp`, with `/MD` and no `model_file_crt` entry.
  Those are **old commands**, not evidence that the new guard reached either
  translation unit. Existing cache selects static libraries and CUDA/Vulkan/
  OpenMP OFF.
- A second source-level precedence issue also needs repair: cmake 0.1.58's
  `set_compiler` omits its accumulated cflag/cxxflag values if an explicit
  `CMAKE_C_FLAGS` / `CMAKE_CXX_FLAGS` definition exists. The upstream build forwards
  CMAKE environment definitions. Fix must preserve the guard in those definitions
  as well as reconfigure this bridge configuration; never delete cache to mask it.

## Exact artifact identity

Lock remains `236f7b8bb93a08abe407de189db77e049088ca054fc06cdfdde82016961adc21`.
Current ignored artifact paths can be reused by later tests; these hashes apply
only to the stated source/window. The source manifest remains recorded in
`GPU_FILE_HANDLE.md` at `44b1aaf8`.

| Artifact basename | SHA256 |
| --- | --- |
| `model_file_state.exe` | `04f7acd67603236dce8ab54eb33234afb37adb948b6b5fd864e5cc400dc0fb4a` |
| `model_file_windows.exe` | `d01deb75e427babdc54c6a09836009e1e6d863d9fa11fc00d480e256f7a4553a` |
| `model_file_build_policy.exe` | `5028065a778c810cc38a525d6a1c04c3c0125c59a091c63ea936ea0fa91bcfc5` |
| `loklm_inference-c81c1d2b084497fa.exe` | `5596ec704111e4e805d420db7691d0e035f305b6f13c7d5eb069ff026fcf16b0` |
| `loklm_observation_tests-a66e54440f20418a.exe` | `b86571b48577fdbc8f3e11897ea961933db86ac07bd8f907d425b2f8b176d120` |

Ignored logs under `native/artifacts`:

| Log | SHA256 |
| --- | --- |
| `file-bridge-native-44b1aaf8.log` | `cf25dfe709cb0a2022d0c84e7bb38e1dceaf91d81d2e9536cf87be2de838cbf7` |
| `file-bridge-inference-44b1aaf8.log` | `5fb6d5952bd26c5c4a74fffe71b52ef4a1567efe9a447a8dc578361432d008cd` |
| `file-bridge-policy-44b1aaf8.log` | `cab134255fc796facdbd4324cc000d3c4ada05dd346930f513b8a89cff0aaf4c` |
| `file-bridge-harness-44b1aaf8.log` | `cf590473ccaa6ed8beb5b148e4e4252b1395f1f75623397102342e2dc39e8c92` |

## Manual testing / remaining gates

1. Review source-specific results above; do not treat this checkpoint as complete
   CRT or artifact-identity acceptance. Ancestor rename SKIP remains unresolved.
2. After a separate reviewed build-policy repair and a fresh CPU grant, verify
   generated **C and C++** commands and actual object directives contain the guard
   and intended CRT. Require guard rejection in the actual native configuration,
   separately from the already-passed standalone bridge negatives.
3. Rerun affected tests with exact new source/object/log hashes. Stop at the first
   unexpected failure and preserve caches; previous passes belong to 44b1aaf8.
4. Keep valid-model/mmap lifetime, cancellation latency, GPU placement/compute and
   final desktop acceptance separate. Those need their own explicit resource
   window and cannot be inferred from synthetic metadata or native doubles.

## Subsequent code-only repair — not executed

Within the reviewed sys build-policy scope, the follow-up sets
`always_configure(file_bridge)` rather than false. Only the guarded Windows/common
configuration reconfigures its existing cache; no cache is deleted. Explicit
environment-forwarded C/CXX generic, profile and initialization flag definitions
also retain the forced include, preserving unrelated definition values. A new
pure policy test covers both languages, profile/init flags, empty flags and
unrelated keys. No compiler, fixture or Cargo command has run on this repair.

New cumulative vendor manifest SHA256:
`415221bc59bc4ebec1b7a009c4b8d8e3bf8177ed09c02d715b9d85de6b5dd376`;
patch SHA256:
`76d33fd0356431391fa6df39f562dd428ef870788f937e28fce51ec290ffd531`.
Inventory: 9 changed original files, 18 added, 2,889 added lines and 3 removed.
The additional original removal is the old unconditional no-reconfigure call.
Lock, native engine sources, application API and numerical identity are unchanged.

Next grant must budget for a real native rebuild; the earlier fast cached test
run is not a reliable build-duration estimate. After that rebuild, inspect the
selected C `ggml.c` and C++ `gguf.cpp` command records, generated projects and
both objects' CRT/mismatch directives. For native negatives, replay those exact
new compile commands into separate disposable object/PDB paths with `/MT` and
`/MDd` replacing `/MD`, requiring failure at `model_file_crt.h` in each language.
Do not modify the production cache/project or run/link those negative objects.
This replay is a pending validation procedure, **not already-run evidence**.
