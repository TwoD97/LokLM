# Native Windows integration acceptance

The integration starts at Quiz `bf4ba617` and includes Writing `11fac6a7`, Translation `ac129652`, and the reviewed document revision implementation already present through `e94c8e81`. The normal CPU desktop evidence below comes from source `538520401b2b22c0ddbdda7f2d64531f515d14ad`, executable SHA-256 `1f2e3b1ac884e6a94d15d4e8f71d32fbc4dedf2999f28b7009a5ca991914687e`. See [build receipt](evidence/native-integration-20261207/build.json).

The merge keeps each module's generation boundary. Writing inherits the last chat session prompt or the account baseline and can return text at its token ceiling. Translation strips chat citations when requested, reads indexed documents and commits a new generated source before indexing or embedding. Quiz uses its persisted deck language for both prompts and keeps structured generation and publication checks. The uncommitted document-refresh worktree changes were inspected read-only. Its revision implementation was already on the Quiz ancestry, so there was no need to transfer those files or the unrelated deletions and Unraid work.

## Normal CPU executable results

| Workflow | Observed coverage |
| --- | --- |
| Library and organizer | Opened a copied original encrypted workspace. Imported Markdown through the actual Windows picker, refreshed the changed file, replaced its source through the picker, rebuilt its passages, and followed a search result into the source reader. The replacement remained readable after clean restart. Verified Arrow Down and Escape focus in the document menu. Created a note, task and calendar event through the UI and checked their persisted state. [Desktop receipt](evidence/native-integration-20261207/desktop.json) |
| Quiz | Seeded practice and test, keyboard selection, source navigation, scoring, attempt history and restart, lock during a held committed reply, failure/retry/delete without a model, and persisted English automatic and explicit German deck language under German UI. Seeded questions came through encrypted production storage. [Quiz receipt](evidence/native-integration-20261207/quiz.json) |
| Translation | EN/DE controls and default target, chat panel, settings status, real source reading, real durable generated document save and restart, and reported uncertainty after cancellation of a committed save. The harness supplied positive translation text and clipboard responses. [Translation receipt](evidence/native-integration-20261207/translation.json) |
| Writing | Real backend validation and model-unavailable errors, EN/DE rendering, cancellation with draft retention, ephemeral draft across restart, and native Windows clipboard fallback with exact readback. The harness supplied six modes of successful rewriting and held requests to drive loading and cancellation. [Writing receipt](evidence/native-integration-20261207/writing.json) |
| Core, engine and desktop tests | 100 core tests passed, with one opt-in Quiz fixture exporter ignored during the regular run. Also passed 35 inference tests and 22 desktop tests in the Rust 1.95.0 CPU release configuration. WASM Clippy passed with warnings denied. The CPU build emits the existing vendored `Mtmd` dead-code warning. [Core log](evidence/native-integration-20261207/core-tests.log), [engine and desktop log](evidence/native-integration-20261207/engine-tests.log), [WASM Clippy log](evidence/native-integration-20261207/ui-clippy.log) |

WebView captures at 1200×800 and 900×620 show the normal desktop UI without page-level overflow. The minimum viewport uses inner scrolling for the Writing and Translation workbenches. Inspected [Library keyboard focus](evidence/native-integration-20261207/library-keyboard-focus.png), [Calendar](evidence/native-integration-20261207/calendar-en-1200.png), [Writing German error](evidence/native-integration-20261207/writing-de-900.png), [Translation German](evidence/native-integration-20261207/translation-de-900.png), and [Quiz results](evidence/native-integration-20261207/quiz-results.png). The [Writing pending](evidence/native-integration-20261207/writing-pending.png) and [Translation pending](evidence/native-integration-20261207/translation-pending.png) captures use held harness replies. The shared navigation and organizer still have English strings.

## Reproduce the CPU checks on Windows

Run from the repository root with Rust 1.95.0, its WASM target, Trunk, wasm-bindgen 0.2.130, VS 2022 Build Tools, CMake, libclang, Python, Node and Playwright installed. Use fresh output directories containing synthetic data only. The Windows picker check expects the normal desktop window and the installed classic picker controls.

```powershell
$env:RUSTUP_TOOLCHAIN = '1.95.0'
$env:CARGO_TARGET_DIR = 'C:\niw'
$env:Path = "$env:LOCALAPPDATA\trunkrs\trunk\cache\wasm-bindgen-0.2.130;$env:Path"
trunk build --release --offline --locked --config native/Trunk.toml

$env:CARGO_TARGET_DIR = 'C:\nic'
$env:LIBCLANG_PATH = "$env:LOCALAPPDATA\LokLM-build-cache\tools\libclang-18.1.1\libclang-18.1.1.data\platlib\clang\native"
$env:CMAKE_GENERATOR = 'Visual Studio 17 2022'
$env:CMAKE_GENERATOR_TOOLSET = 'host=x64'
$env:CMAKE_MSVC_RUNTIME_LIBRARY = 'MultiThreadedDLL'
$env:CMAKE_BUILD_PARALLEL_LEVEL = '2'
cargo +1.95.0 build --release --offline --locked --manifest-path native/Cargo.toml -j 3 -p loklm-native
cargo +1.95.0 test --release --offline --locked --manifest-path native/Cargo.toml -j 3 -p loklm-native -p loklm-inference --lib --bin loklm-native
cargo +1.95.0 test --offline --locked --manifest-path native/Cargo.toml -j 2 -p loklm-core --tests

node native/scripts/native-integration.mjs C:\nic\release\loklm-native.exe C:\nic\new-ui ..\loklm-rust-release\node_modules\@playwright\test\index.mjs
```

For the focused desktop runners, copy the CPU executable into a fresh staging directory and create the hash receipt in the same format as the linked build receipt. Run the existing Quiz fixture exporter and build the Translation conversation seeder first. Copy that seeder into staging as `seed-translation-conversation.exe` and record its hash in the receipt. Each runner takes a fresh output directory and the Quiz runner also takes the exported fixture directory.

```powershell
$env:LOKLM_QUIZ_FIXTURE_OUT = 'C:\nic\new-quiz-seed'
cargo +1.95.0 test --offline --locked --manifest-path native/Cargo.toml -p loklm-core --test quiz_store export_synthetic_normal_quiz_fixture -- --ignored --exact
cargo +1.95.0 build --offline --locked --manifest-path native/Cargo.toml -p loklm-core --example seed_translation_conversation

$env:LOKLM_QUIZ_SUPERVISED = '1'
node native/scripts/normal-quiz.mjs C:\nic\staged C:\nic\new-quiz-seed C:\nic\new-quiz-ui
$env:LOKLM_TRANSLATION_SUPERVISED = '1'
node native/scripts/normal-translation.mjs C:\nic\staged C:\nic\new-translation-ui
$env:LOKLM_WRITING_SUPERVISED = '1'
node native/scripts/normal-writing.mjs C:\nic\staged C:\nic\new-writing-ui
```

## CUDA model inputs

The configured repository, installation and account model paths and Hugging Face hub roots had no BGE candidates. The project provisioner read the installer manifest and downloaded model IDs `bge-m3-Q4_K_M` from the LokLM BGE-M3 bucket and `bge-reranker-v2-m3-Q4_K_M` from the LokLM reranker bucket. The provisioner received the native SHA-256 pin for each file, including the reranker whose installer record supplies an Xet hash. A separate local file hash matched every native SHA-256 pin, including the existing Qwen4B generator. See the [resolved model paths](evidence/native-integration-20261207/cuda-model-paths.json) and [full hashes and sizes](evidence/native-integration-20261207/cuda-model-hashes.json).

The isolated normal CUDA build linked in 23 minutes and 8 seconds with Rust 1.95.0 and CUDA 13.3 for `120a-real`. The staged executable is `C:\nic\cuda\loklm-native.exe`. The executable hash is `17450f37e66fa2b0f9dfb29ce23e98c058f8847c0137dad25282e705b586313a`. The local `C:\nic\cuda\result.json` contains 2,453 verified source and bundle inputs. The build used the same compiled source as the CPU acceptance run. The PE import table includes cuBLAS 13, and the staged directory contains the runtime DLLs from the existing preview package. [CUDA receipt](evidence/native-integration-20261207/cuda-build.json), [build log](evidence/native-integration-20261207/cuda-build.log), [PE dependencies](evidence/native-integration-20261207/cuda-dependencies.txt)

## Remaining parity gates

The follow-up report tracks implementation and desktop acceptance after this baseline, including the updated CUDA candidate and remaining workflow gaps. [Native parity follow-up](NATIVE_PARITY_FOLLOWUP_20261207.md)

- Once the owner releases the GPU, run `node native/scripts/native-integration.mjs C:\nic\cuda\loklm-native.exe C:\nic\cuda-ui ..\loklm-rust-release\node_modules\@playwright\test\index.mjs C:\nic\cuda-models.json`. Check the device index for the assigned slot. This exercises the normal app's model pickers, BGE indexing and reranking, a cited answer, Writing, and Translation. The harness has passed with the model argument omitted and awaits actual CUDA execution.
- Run `native/scripts/supervise-quiz-gpu.py` with `--build C:\nic\cuda`, `--fixture C:\nic\quiz-seed`, a fresh output directory, the pinned Qwen4B path and the assigned registry index. The checked plan uses source commit `538520401b2b22c0ddbdda7f2d64531f515d14ad` and build manifest SHA-256 `8822f1b53e61ba9c5f3bb74710c0eb1d7c2fa7fe7126e6e8db2dae8dc40c59bc`. Review questions and choices against both English and German source facts. The previous Quiz run had factual failures despite structured publication. [Previous Quiz GPU evidence](QUIZ_GPU_RESULTS_20261204.md)
- The original renderer still covers workflows outside this integration. These include transcription and diarization, standalone document summaries, folder sync and richer library organization, remaining conversation actions, settings, complete retrieval routing, richer document import and user-data migration. Installer and cross-platform acceptance remain separate. [Migration scope](README.md)
