# Native parity follow-up on Windows

## Account copy, standalone summary, and chat settings

The normal Rust 1.95.0 CPU desktop executable exercised wrong-password rejection and successful account copy through the physical Windows picker, then opened the encrypted copy. The harness compared the original vault and workspace database with the committed fixture bytes after restart. The copy omits unrelated account-root files and temporary workspace vector work directories. It admits the v6 vault format and preserves encrypted workspace records for the native reader. The later v5 conversion is covered below. Historical v4 and broader installed-user migration still need separate compatibility coverage.

The Library action menu opens a standalone document summary dialog. The CPU run checked the real model-unavailable error and keyboard focus return. Core tests used deterministic generated text to exercise large-passage splitting and reduction. The implementation uses the document language, preserves the original 512-token whole/partial/reduce prompts, and saves only against the source snapshot that supplied the text. Model-backed summary quality and summary-embedding retrieval are pending GPU and routing validation.

The normal app run created and renamed a conversation, assigned one document as its source scope, restored that scope after restart, and verified saved answer-language and calendar week-start preferences. The account preference supplies forced language or auto-detection for new questions, with a manual override available in the composer.

See the [desktop receipt](evidence/native-parity-20261207/account-summary-scope.json), [summary error](evidence/native-parity-20261207/summary-model-unavailable.png), and [conversation sources](evidence/native-parity-20261207/conversation-sources.png). The staged CUDA baseline remains at `C:\nic\cuda\loklm-native.exe`; set `LOKLM_INTEGRATION_BASELINE=1` when running the current desktop harness against that historical binary.

## Library organization and folder reconciliation

The normal desktop run created nested virtual folders, moved a document, pinned it, stored tags, filtered by tag and restored the folder and pin after restart. The folder sync panel connected a real directory through the Windows picker. Manual reconciliation imported a new source, ignored a dependency directory, refreshed changed source text, preserved stored passages when the file disappeared, and cleared the missing marker when the file returned. Disconnect removed indexed copies for the disconnected root and preserved the actual fixture source file.

See the [desktop receipt](evidence/native-parity-20261207/library-organization-sync.json), [organization controls](evidence/native-parity-20261207/library-organization.png), and [missing-source reader](evidence/native-parity-20261207/folder-sync-missing-source.png). Background watching and codebase-specific ignore and directory-selection rules remain open.

## Scoped retrieval and CPU speech

The chat router ports the original breadth patterns and corpus-intent rules, with title and pin matching for single-document summary questions. The normal desktop app answered a scoped corpus count without a language model and included a source citation. The encrypted chat write used the same conversation as generated answers. Ordinary, corpus and summary paths have different model requirements. Positive summary generation and semantic, hybrid and reranked retrieval need an authorized real-model run.

The normal transcription screen decoded a Windows SAPI fixture with two synthetic voices, produced timed Whisper segments and both diarization labels, rejected an invalid WAV, exported SRT through the physical Save dialog and saved a Markdown transcript in the encrypted library. The library reopened the transcript after a clean restart. One utterance near the voice transition was assigned to the other speaker, so the fixture shows the labeling workflow with limited accuracy. The native form offers CPU speech models and runs the existing Node add-ons via the sidecar. Microphone capture, speaker renaming, queued transcription and native installer provisioning remain open.

The test used Node 24.22.3, FFmpeg, @kutalia/whisper-node-addon 1.1.0, sherpa-onnx-node 1.13.2 and the corresponding Windows x64 binding. The speech root was C:\nic\speech and used the original pinned Whisper Base and Sherpa assets. The canonical diarization embedding release returned different bytes from the project manifest. The same pin was verified by the project provisioner from the mirror commit 533e660fabc9553c0dc0cb5b395b24eac1ece0ad. [Embedding mirror](https://huggingface.co/Maxkuo/eres2net-base-sv-zh-cn-onnx/tree/533e660fabc9553c0dc0cb5b395b24eac1ece0ad)

Set LOKLM_ROUTE_PARITY=1, LOKLM_LIBRARY_PARITY=1, LOKLM_SPEECH_FIXTURE to the path to a two-voice WAV, and LOKLM_NATIVE_SPEECH_RUNTIME_DIR to the provisioned speech directory. Run node native/scripts/native-integration.mjs with the staged normal executable, a fresh fixture output directory and the installed Playwright test module. The fixture accepts the expected phrases “blue train” and “red train”. See the [CPU receipt](evidence/native-parity-20261207/cpu-retrieval-speech.json), [corpus count](evidence/native-parity-20261207/conversation-scoped-corpus-count.png), [diarized transcript](evidence/native-parity-20261207/speech-transcript-diarized.png) and [fixture SRT](evidence/native-parity-20261207/synthetic-two-voice.srt).

## Text formats and offline OCR

The normal desktop picker imported a TOML file, rendered recognized text from a PNG and an image-only PDF, and reported an invalid PNG. After restart the encrypted library still displayed the PDF passage, and the scoped chat citation opened the stored source. The German transcription view was exercised at 900 by 620 pixels. The run had zero page errors and zero external requests. See the [combined desktop receipt](evidence/native-parity-20261207/cpu-ocr-retrieval-speech.json), [raster reader](evidence/native-parity-20261207/ocr-png.png), [scanned PDF reader](evidence/native-parity-20261207/ocr-pdf.png) and [German transcription](evidence/native-parity-20261207/speech-de-900.png).

OCR uses local Tesseract.js with the project's fast deu/eng tessdata, Sharp, PDF.js and the native canvas binding. The fixture runtime root C:\nic\ocr contained Node 24.22.3, the original installed dependencies, and tessdata provisioned with node scripts/download-tessdata.mjs. Set LOKLM_OCR_FIXTURES to a directory with lantern.png and lantern.pdf containing “Garden lantern document” and “Berlin station fixture” rendered as pixels, and LOKLM_NATIVE_OCR_RUNTIME_DIR to the OCR root. OCR installer integration and full PDF forms and outline support remain open. Embedded DOCX images are covered below.

The generated fixture SHA-256 digests are 62efbfc45cfdf80f637a24319c6e0e5162c67190bdf7edf250b128335ed158cd for the two-voice WAV, bd76d8c6bc24b2e9f9a0c0a7dca376510d63ee85af52dc6130c3fa28f2c7b431 for lantern.png, and b198410bb8f3760b240079c70c47f34c7919c276745a90e46446bb4dc95cad8f for lantern.pdf. The staged fixture files are available under C:\nic\speech and C:\nic\ocr.

## Idle folder reconciliation and final CPU rerun

The active, unlocked workspace checks connected folders every ten seconds while the app is idle. It compares a fingerprint of eligible files and runs the same reconciliation as Sync now when the paths, sizes or timestamps change. The normal desktop test created and edited a watched file from outside the app and opened the updated passage without pressing Sync now. The manual path still covers missing and restored files. Connection metadata persists after restart, and disconnect preserves the actual source. This implementation uses metadata polling for the current workspace. Files modified with identical size and a preserved modification time still require Sync now. Codebase-specific scan policies remain open.

The final CPU rerun covered scoped conversation regeneration, autosync, image and scanned PDF OCR, two-voice transcription, export, settings, and restart. The core suite passed 102 tests with one ignored. Run the existing desktop harness with LOKLM_AUTO_SYNC=1 and the other fixture variables above to reproduce the additional phases. See the [final CPU receipt](evidence/native-parity-20261207/cpu-final-workflows.json) and [automatic folder reconciliation](evidence/native-parity-20261207/folder-sync-automatic.png).

## CUDA handoff and remaining acceptance

The automatic-sync candidate built from c84a0f913f35423ff5d4c174dd610f0e087d265f with Rust 1.95.0 and CUDA 13.3 for 120a-real. C:\nic\cuda-autosync\loklm-native.exe has SHA-256 904135c39cce3b9a5e5c5c9440561e4d019e411019146363e3909c0045aa0cad. The local C:\nic\cuda-autosync\result.json manifest has SHA-256 bb7e4ab3d8ed5919a9f961dcb7a1a0b0856e0a996d0213b621c5f15a8731fc60. The original C:\nic\cuda\loklm-native.exe baseline still has SHA-256 17450f37e66fa2b0f9dfb29ce23e98c058f8847c0137dad25282e705b586313a. The CUDA slot remains reserved, so these checks cover compilation, staging and the Quiz supervisor plan.

After GPU release, update registryIndex in C:\nic\cuda-models.json to the assigned CUDA index and run the actual desktop harness.

```powershell
node native/scripts/native-integration.mjs C:\nic\cuda-autosync\loklm-native.exe C:\nic\cuda-autosync-ui ..\loklm-rust-release\node_modules\@playwright\test\index.mjs C:\nic\cuda-models.json
```

The CUDA phase uses the physical model selection dialogs, builds the embedding index, checks a cited answer, checks the Writing and Translation fixtures, and checks standalone summaries and their cache after restart. Run the separate Quiz supervisor from the compiled source commit using the manifest SHA above, C:\nic\quiz-seed and the owner-assigned registry index. Preserve the existing Quiz deck language policy and compare generated English and German choices against their fixture evidence.

The remaining items include real-model retrieval and generation, advanced provider settings, broader locale coverage, codebase folder policies, historical v4 vault export, speech capture and queuing, installer provisioning and platform-specific acceptance. The v6 fixture copy and Windows runtime prerequisites above cover the tested paths.

## Module preferences and speaker names

The Modules settings page now reads and writes the original basic.modules and basic.startView keys in the encrypted vault, preserving unknown module entries. The normal desktop fixture hid the active Calendar, verified fallback to Library, restarted into the selected Chat start view, and showed the existing Calendar event after re-enabling Calendar. The transcription fixture renamed a diarized speaker and verified the name in the on-screen transcript, exported SRT and saved text reopened after restart. Consecutive segments from the same speaker share a visible label, as in the original app. See the [normal CPU desktop receipt](evidence/native-parity-20261207/cpu-module-transcript-workflows.json), [module settings](evidence/native-parity-20261207/settings-module-visibility.png) and [speaker editor](evidence/native-parity-20261207/speech-renamed-speaker.png).

## Writing quality candidate

The replay at ae57f018 returned the original twelve outputs exactly. Its review shows English Concise copied the source, German Concise switched informal plural address to formal Sie, and German Expand added unsupported details and a grammar error. The integrated desktop candidate adds localized guidance for Concise and Expand, with checks for shortening, source facts, original address and avoiding fabricated detail. Source-language detection, the inherited session prompt and exact tokenizer admission still drive both modes. The original prompt fixture remains separate, so the exact historical replay can still be reproduced.

The 236512ea normal CPU executable completed 23 desktop phases, and 103 core tests passed with one ignored. The normal CUDA executable is C:\nic\cuda-guided\loklm-native.exe, SHA-256 67ce665b13c8efc8feb6bdfc9c7c9f66b84edee1374f7e4f55fd37f12dc85dc3, with manifest SHA-256 f9d4bfc96aef8a67afacbd54b60e5b69e74bde87a8e7f03a14d58d15a6312436. Its actual-output acceptance awaits the integrated GPU slot. Set LOKLM_CUDA_WORKFLOW to retrieval, writing, translation or summary to rerun an individual real-model workflow, or omit it to exercise all four in the same session. [CPU desktop receipt](evidence/native-parity-20261207/cpu-writing-guidance-workflows.json)

The same CPU executable passed the six seeded Quiz phases, including practice and test, keyboard and source mapping, lock retirement and restart history. German UI with automatic language still created an English deck for the English fixture, and explicit German remained German. It also passed the seeded Translation panel tests, including no-model readiness, source reads, cancellation and restart. The positive panel responses in that CPU suite use documented in-page adapters. [Quiz CPU receipt](evidence/native-parity-20261207/cpu-guided-quiz.json) [Translation CPU receipt](evidence/native-parity-20261207/cpu-guided-translation.json)

The chat composer now follows the original keyboard behavior. Enter sends, Shift+Enter inserts a newline, and IME composition or modifier keys leave the draft in the editor. The normal desktop fixture confirmed the newline and sent a scoped corpus question using Enter. [Keyboard CPU receipt](evidence/native-parity-20261207/cpu-chat-keyboard-workflows.json)

## Legacy v5 account copy

Selecting an original v5 vault in the native account-copy picker now converts the staged account’s encrypted manifest to v6. The original workspace key and external workspace files are retained. The copied v5 ciphertext and any copied old backup are kept under legacy-v5 in the new account so the original PGlite archive tail remains recoverable for separate export. The source vault and the source workspace database are unchanged. Historical v4 vaults contain only the old archive and still require an exporter that can recover the data from that archive.

The normal CPU desktop run opened a fixture generated in Node following the original v5 framing, rejected the wrong password, verified the encrypted archive copy, unlocked the converted account, opened its existing workspace, and verified persisted changes after restart. Core tests additionally checked original-backup archival and exact workspace key preservation. Reproduce the desktop case by setting LOKLM_LEGACY_VAULT to the staged C:\nic\legacy-v5-fixture.vault. The fixture SHA-256 is 434527f7a027095c25f3ebbcd44f039d3439d97acd157e093292498bf26bce16. [Legacy CPU receipt](evidence/native-parity-20261207/cpu-v5-account-copy.json)

## Embedded DOCX image text

DOCX packages that the bounded Rust parser flags as requiring the richer importer now use the original Mammoth-to-Markdown conversion and the same offline OCR sidecar. Before conversion the Rust parser checks entry names, total inflated size and each entry’s actual length. Mammoth external-file access is disabled. Up to 50 inline images are converted and their recognized text is inserted at the original position before Markdown heading chunking.

The normal picker imported a synthetic Word file with a scan beneath a German heading, displayed the heading and recognized English text, kept the fixture’s script text inert, and showed the stored OCR text after restart. The raster and scanned PDF paths and malformed image error passed in the same run. All 14 document unit tests passed. Reproduce the DOCX case with LOKLM_DOCX_OCR=1 and lantern.docx alongside the other OCR fixtures. [DOCX reader](evidence/native-parity-20261207/ocr-docx.png) [Desktop receipt](evidence/native-parity-20261207/cpu-docx-ocr.json)

The normal desktop deletion scenario first kept a disposable synthetic conversation, then confirmed deletion and checked its absence after restart. The other scoped conversation and library source were still available. Run with LOKLM_CHAT_DELETE=1 and LOKLM_ROUTE_PARITY=1 to reproduce. [Confirmation](evidence/native-parity-20261207/conversation-delete-confirmation.png) [Receipt](evidence/native-parity-20261207/cpu-conversation-delete.json)

The latest Windows CPU executable completed all 27 combined desktop phases in one isolated run, with zero page errors and zero external requests. Its SHA-256 is af80d3ffd727dc64e66f2989c4468026c558b865b2896a3562a863464c96b971. This combines v5 copy, DOCX and PDF OCR, speech and speaker naming, scoped chat regeneration, keyboard and deletion, library organization, automated folder import, module preferences and four isolated desktop launches. The app opened the existing encrypted account and persisted fixture changes across all three restarts. [Combined CPU receipt](evidence/native-parity-20261207/cpu-combined-acceptance.json)

The Profile section supports changing the stored display name. The normal desktop fixture rejected a blank name, accepted a trimmed name, and verified it after restart through the German profile label. The vault lifecycle test also confirms that an unsuccessful write leaves the live display name and authoritative vault unchanged. [Profile settings](evidence/native-parity-20261207/profile-name-de-restart.png) [Receipt](evidence/native-parity-20261207/cpu-profile-name.json)

## Quiz r11 integration

The integrated Quiz core and tests match ba709cc8d64da3bb88513b29a4f569dab755fbe4. The verified source-branch changes require each premise to come from the cited unit, ask about one explicit fact at a time, require an explanation in the selected deck language, and reject altered identifiers from source families such as BETA-62 in the question stem. Incorrect choices may still use similar identifiers. The source branch reviewed 10 of 10 questions as grounded and in the persisted deck language across automatic English, automatic German and explicit English-to-German cases. This receipt is source-branch GPU evidence. [r11 review](evidence/native-parity-20261207/quiz-r11-source-branch-review.json)

The integrated source passed 105 core tests with one ignored, six seeded Quiz desktop phases, and all 27 combined CPU desktop phases. The integrated CUDA candidate was relinked from e1babd72eaba667fd89d7d4d78885a72ba1b6500 with Rust 1.95.0 and CUDA 13.3. The executable is C:\nic\cuda-r11\loklm-native.exe, with SHA-256 bc9afd259379fb987250f0169be81bd79000cc5ca80a64d3c9972b58d40413d8. Its build manifest SHA-256 is 00f984418b91361630c1dfa2c8da9441d6f9255f2f14031ec9f6835d4894cd48. Real-model acceptance remains pending the shared GPU slot. [Seeded Quiz receipt](evidence/native-parity-20261207/cpu-integrated-quiz-r11.json) [Combined CPU receipt](evidence/native-parity-20261207/cpu-integrated-r11.json)

## Integrated real-model Windows desktop

The integrated run sampled shared-device activity and admitted models after Darner left the inventory, at least 12 GiB VRAM and 8 GiB host RAM were free, and three consecutive samples stayed at or below 25 percent GPU utilization. The normal app independently matched CUDA registry index 0 to the RTX 5090. The historical baseline hash still matches its original build receipt.

The integrated Quiz supervisor completed real generation, scoring, citations, cancellation and lock retirement using the relinked e1babd72 executable. All ten questions matched verified Quiz r11 in stem, options, keyed choice, explanation and citation IDs. The fact sets matched their source language or explicit target language. Some distractors were weak and the German lanes covered two facts each. The supervisor recorded zero owned processes after cleanup. [Quiz supervisor](evidence/native-parity-20261207/gpu-integrated-quiz-supervisor.json) [Quiz comparison](evidence/native-parity-20261207/gpu-integrated-quiz-comparison.json)

The pinned Qwen and BGE models loaded through actual Windows pickers. The model-backed German answer identified violet and opened the stored indexed passage from its citation. The English-to-German translation preserved Berlin, 10:30 and ALPHA-47. The standalone summary used the updated source and reopened from the encrypted cache after a clean restart without a model. The first run observed German Writing length and register problems. The second linked candidate corrected German Concise and preserved informal plural address in both German modes, while Expand still added unsupported report details. [First desktop receipt](evidence/native-parity-20261207/gpu-integrated-first-model-run.json) [Second desktop receipt](evidence/native-parity-20261207/gpu-integrated-second-model-run.json) [Cited answer](evidence/native-parity-20261207/cuda-cited-answer.png) [Translation](evidence/native-parity-20261207/cuda-translation.png) [Summary](evidence/native-parity-20261207/cuda-document-summary.png)

The final desktop rerun passed on 974660a49f2156684c8adf57c176e849f364fbc7. After a live German chat turn, English Concise stayed English and shortened the source. German Concise also shortened its source. Both German modes preserved informal plural address and the fixture facts. German Expand added only a small elaboration and avoided the previously invented report details. The formal sample preserved the facts and remained unchanged, so the run verifies readiness and output delivery for that sample, with limited evidence for a tone change. Retrieval, translation and cached summary also passed again, and all owned desktop GPU processes exited. [Final desktop receipt](evidence/native-parity-20261207/gpu-integrated-final-model-run.json) [German Concise](evidence/native-parity-20261207/cuda-writing-de-concise.png) [German Expand](evidence/native-parity-20261207/cuda-writing-de-expand.png)

The final staged application is C:\nic\cuda-r11-expand\loklm-native.exe, SHA-256 e9531cd0657fda8f7d570caba61e73b81980850078854222f391f56ab7122b28. The manifest SHA-256 is 7b14c508c76c51debd40a62ad669079f5c12185331b93585d91e12a91200f1ed. The Quiz runtime was verified on e1babd72 before the two Writing-only changes. Its executable and receipt remain at C:\nic\cuda-r11.

To reproduce the integrated desktop run in an assigned GPU window, set LOKLM_SHARED_GPU_PREFLIGHT=1 and run:

```powershell
node native/scripts/native-integration.mjs C:\nic\cuda-r11-expand\loklm-native.exe C:\nic\integrated-gpu-fresh ..\loklm-rust-release\node_modules\@playwright\test\index.mjs C:\nic\cuda-models.json
```

The remaining product gaps include advanced provider and on-demand model settings, follow-up query contextualization and broader retrieval calibration, codebase directory rules, v4 PGlite archive export, full PDF form and outline support, microphone capture and audio queuing, broader UI localization and Profile settings, installer sidecar provisioning and non-Windows acceptance. Broader real-model quality, more varied document and conversation fixtures, and speaker-label accuracy also need validation.

## Scoped follow-up retrieval

The native retrieval route now uses the original two-turn BM25 signal on the active source selection before lexical search, embedding and reranking. It keeps the typed question for the chat prompt and history, ignores assistant text as an anchor, and preserves standalone definitional queries. The normal Windows CPU fixture reached generation readiness for an otherwise unanchored follow-up and refused an unrelated standalone question. Model-backed quality on this changed route still needs an assigned device run. [Desktop receipt](evidence/native-parity-20261207/cpu-contextual-followup.json)

## PDF forms and outline import

The offline PDF importer now maps local bookmark destinations onto stored page headings and indexes filled text, choice and button widgets as inert label/value text. The importer skips password fields, scripts, external destinations and actions. Blank fields, interactive editing and XFA remain outside this path. The Windows desktop fixture imported a PDF with an outline and filled text field, then reopened the heading and value after restart. Raster, scanned PDF and embedded DOCX OCR also passed. [Reader screenshot](evidence/native-parity-20261207/pdf-form-outline.png) [Receipt](evidence/native-parity-20261207/cpu-pdf-form-outline.json)

## Audio file queue

The transcription screen accepts up to eight files in one native multiselect picker and processes them serially. Each result or error remains selectable when the batch finishes. The Windows CPU fixture selected a valid recording and a malformed WAV together, switched to the error, and returned to the successful transcript. The same run exercised ordinary single-file transcription, subtitle export and encrypted transcript persistence after restart. Queue entries and edits are session state until exported or saved. [Queue screenshot](evidence/native-parity-20261207/transcription-queue.png) [Receipt](evidence/native-parity-20261207/cpu-audio-queue.json)

## Legacy v4 PGlite archive export

The locked-account screen can now authenticate an original v4 vault and export the original archive bytes through a separate Save dialog. It creates a new unencrypted tar file without extracting the archive or updating the source vault. The Windows fixture verified wrong-password rejection, successful byte-exact export and an unchanged encrypted input. The same run exercised v5 conversion and normal restart. Opening the exported archive as a historic database or importing its tables into native SQLite requires a compatible PGlite runtime and an additional conversion step. [Export screenshot](evidence/native-parity-20261207/v4-archive-export.png) [Receipt](evidence/native-parity-20261207/cpu-v4-archive-export.json)

## Windows installer sidecar staging

The CPU Windows packager accepts an optional SidecarManifest. The JSON manifest uses schema 1, platform windows-x64, and files entries with path, bytes and SHA-256. Paths are relative to the manifest and start with ocr/ or speech/. The packager validates required runtime files and notices, rejects reparse points and escaping or duplicate paths, and maps the verified copies into those sibling directories beside the installed executable.

A disposable manifest verified admission, fresh staging and rejection of changed files and traversal. The normal Windows desktop also transcribed, diarized, queued and saved speech from the staged installation layout with no runtime environment override. This was a staged executable and verified resource layout. NSIS build and install are still unverified here because cargo-tauri is absent. A release build also needs a materialized OCR dependency tree and reviewed notices and redistribution rights for the chosen runtime payload. The current development OCR tree uses junctions, and an offline clean pnpm install lacked the sharp package metadata. [Staged desktop receipt](evidence/native-parity-20261207/cpu-speech-install-layout.json)

## Microphone capture

The native transcription screen records via WebView MediaRecorder and sends a bounded recording to the existing CPU transcription pipeline. Stop releases the input stream and starts transcription. Closing the account session retires pending capture. Recordings are limited to five minutes and 8 MiB.

The normal Windows desktop used the WebView synthetic microphone device with a disposable WAV, recognized the spoken words, saved the transcript, and reopened it after restart. Run with LOKLM_MIC_FIXTURE pointing to the fixture and the normal speech runtime configured. A physical microphone and the operating system permission-prompt variants still require hardware testing. [Recording screenshot](evidence/native-parity-20261207/microphone-recording.png) [Receipt](evidence/native-parity-20261207/cpu-microphone-recording.json)

## Profile password change

The Profile settings can change the password protecting the existing encrypted account. The current password must verify, repeated failures share the authentication rate limit, and the workspace and recovery keys are preserved. The Windows desktop fixture rejected mismatched confirmation and a wrong current password, accepted the new password, rejected the old password on restart, and reopened the existing document with the new one. The new Profile controls have English and German labels. [Profile receipt](evidence/native-parity-20261207/cpu-profile-password.json)

### Codebase folder rules

The Windows desktop test imported a disposable v6 codebase vault, selected a local folder through the native picker, and ran sync. Root ignore rules, a nested negation, build-directory and data-file exclusions produced the expected two documents, which were still visible after restart. The implementation uses preserved directory allowlists for existing codebase workspaces. Codebase creation, editing directory allowlists, and a separate code embedding model remain open. The smoke fixture uses Markdown with body text after an initial heading-only fixture was rejected by the existing import validator.

Evidence is in [the desktop receipt](evidence/native-parity-20261207/cpu-codebase-folder-rules.json) and [the library screenshot](evidence/native-parity-20261207/codebase-folder-rules.png).

## Remaining acceptance

The Windows CPU checks in this follow-up use Rust 1.95.0 and disposable vault copies. The prior pinned GPU receipts above remain the accepted GPU evidence. A new assigned device window is needed to exercise model-backed contextual retrieval and loaded reranker retirement on the changed code.

Provider selection beyond the bundled models and on-demand GPU reload still require implementation. Ollama parity needs a provider adapter with cancellation, the original loopback policy and password-confirmed opt-in for remote requests. The current native GPU inventory remains session-scoped, so on-demand reload needs durable model preferences and fresh admission against the selected device. Shared navigation, runtime results, the remaining Profile controls and About still have localization or implementation gaps.

A release packaging check still needs the Tauri CLI, NSIS, reviewed distributable sidecar notices and a materialized OCR dependency tree. Installing the resulting bundle per user and opening a fresh profile are the remaining installer checks. WSL exposed an X11 session, but the distro lacks Rust and Node. Linux desktop acceptance needs those tools plus the native GTK and WebKitGTK development stack. macOS desktop and installer checks need a macOS host.

Rebuild the Windows CPU desktop with the Rust 1.95.0 and Trunk procedure in [the integration acceptance guide](NATIVE_INTEGRATION_ACCEPTANCE_20261207.md). Run the Settings smoke with a new output directory and no model manifest.

```powershell
$env:LOKLM_SETTINGS_LOCALE = '1'
$env:LOKLM_RERANKER_PREFS = '1'
$env:LOKLM_MODULE_PREFS = '1'
$env:LOKLM_ROUTE_PARITY = '1'
node native/scripts/native-integration.mjs C:\nic\settings-reranker-build\loklm-native.exe C:\nic\settings-reranker-fresh ..\loklm-rust-release\node_modules\@playwright\test\index.mjs
```

The normal Windows desktop switched Settings and Profile between German and English, saved the original advanced reranker setting, reopened it disabled after restart, and verified module visibility and startup view through another restart. Turning off reranking releases the current native reranker and blocks a new load while disabled. The model-backed path still needs its assigned GPU run. [Desktop receipt](evidence/native-parity-20261207/cpu-settings-locale-reranker.json) [German Profile screenshot](evidence/native-parity-20261207/settings-profile-de.png)

## Windows recovery rotation and generation on demand

The Profile can replace its recovery phrase after verifying the current password. It uses the vault's existing recovery language, invalidates the previous phrase, and keeps the existing password and workspace encryption keys. Core tests verified German phrase generation and old-phrase rejection. The desktop rejected a wrong password, displayed and dismissed the replacement, then reopened the existing workspace after restart. The screenshot was taken after dismissing the phrase. [CPU desktop receipt](evidence/native-parity-20261207/cpu-profile-recovery.json)

System settings can remember a pinned Qwen generation model for on-demand use. After a restart the user finds and selects a GPU, then the first generation request verifies and loads the remembered model. The real CUDA desktop exercised restart and on-demand Writing, retired the loaded BGE reranker when disabled, re-enabled and reloaded it, and generated a cited follow-up. Writing, Translation and cached document summaries passed on the same candidate. [GPU receipt](evidence/native-parity-20261207/gpu-on-demand-reranker-followup.json)

The profile recovery German wordlist is the curated original copy from src/shared/passPhraseWords/wordlist-de.ts. It was generated from dys2p/wordlists-de, distributed under the original upstream choice of CC0, Unlicense, or BSD-3-Clause.

## Windows NSIS package build and installation check

The local Windows Rust build was packaged with Tauri CLI 2.11.2 and Tauri's verified NSIS 3.11 toolset. The unsigned installer contains a materialized OCR tree with no dependency junction. The admitted local installer SHA-256 is 7319dce4ecb41a2906b19bf0e543acddaf5fff6a16912eb67288c453b12dff1b. The first bundle attempt was discarded after Tauri normalized the two dependency declarations. The manifest now uses the equivalent explicit form, and the second package passed the source integrity check. [Local build report](evidence/native-parity-20261207/windows-nsis-local-build.json)

The pinned OCR runtime was also exercised as a sibling of the portable Windows executable. The regular desktop imported and reopened the raster, PDF and DOCX fixtures, including an outlined PDF with filled form fields. An independent portable smoke verified every staged sidecar file hash and recognized synthetic text from the OCR worker. [Desktop OCR receipt](evidence/native-parity-20261207/cpu-pinned-ocr-sidecar.json) [Portable smoke](evidence/native-parity-20261207/cpu-ocr-portable-smoke.json)

The separate Native NSIS acceptance workflow runs only on the integration branch. It rebuilds from the checkout, verifies the installer digest, and exercises per-user installation, fresh desktop startup and OCR on the disposable Windows runner. The existing installer-wizard jobs are separate. Complete dependency notice review is still required before release.

The final desktop rerun preserved the existing residency status contract and added readiness separately. It also checked the actual sidebar in German and English and verified on-demand loading from a local non-link model path. The Qwen and BGE desktop suite passed on candidate SHA-256 23038d26dc685f420ed7b0b9889d8f15a6a41b67ee5a36ee03d26ac417edab59. [Final desktop receipt](evidence/native-parity-20261207/gpu-on-demand-final.json) [German Settings and sidebar](evidence/native-parity-20261207/profile-recovery-german-navigation.png)

Ubuntu WSL ran the locked core and document suites with Rust 1.95.0. There were 121 passes and one opt-in test ignored. Linux desktop validation requires the WebKitGTK development packages on this distro, and macOS desktop validation requires an available macOS host. [Linux test log](evidence/native-parity-20261207/wsl-core-documents.log)

The real Quiz rerun used the same b3919791 CUDA executable. The supervisor passed generation, citation, publication, cancellation and lock retirement with zero surviving owned processes. All ten questions matched verified r11 content across English, German and explicit English-to-German decks. [Quiz supervisor](evidence/native-parity-20261207/gpu-on-demand-quiz-supervisor.json) [Quiz comparison](evidence/native-parity-20261207/gpu-on-demand-quiz-comparison.json)

The final b3919791 CPU package used the npm lockfile, the pinned Tesseract language data hashes and the reviewed staging rules. The admitted NSIS installer SHA-256 is d4feb6b5be13ca453dc97f2e0e492de0dac036873f765933df05aa28479a8b21. The final CPU desktop also exercised two-speaker transcription, the damaged-file queue, synthetic microphone capture with speaker detection set off, and both saved transcripts after restart. A physical microphone and its operating system permission dialog remain unverified. [Final local package receipt](evidence/native-parity-20261207/windows-nsis-final-build.json) [Final CPU desktop receipt](evidence/native-parity-20261207/cpu-final-synthetic-audio.json)

The hosted windows-2022 run compiled the native checkout and staged the OCR files. PowerShell propagated the notice collector's incomplete-inventory exit code, so that run stopped before NSIS installation. The workflow at 85632fe1 preserves the notice-gap report and explicitly allows this status for CI-only testing. The retry was queued when this note was written. [Hosted build and staging run](https://github.com/TwoD97/LokLM/actions/runs/47898526891) [Isolated installer retry](https://github.com/TwoD97/LokLM/actions/runs/47900354044)

On December 8, local acceptance verified the final installer digest, extracted its NSIS payload, and launched both the standalone executable and the extracted executable with separate fresh app and WebView2 profiles. Both showed the first-run Display name field and reported an unregistered, locked profile. Each matched all 1,915 pinned OCR file hashes and recognized the synthetic text “VIOLET LANTERN.” The extracted executable differs from the standalone build only in the three bytes that mark Tauri's NSIS bundle type. [Local acceptance receipt](evidence/native-parity-20261207/windows-nsis-local-acceptance.json) [Standalone first run](evidence/native-parity-20261207/windows-standalone-fresh-profile.png) [Extracted first run](evidence/native-parity-20261207/windows-extracted-fresh-profile.png)

Per-user installation remains pending. The generated NSIS script writes the product install path and Add/Remove Programs registration in HKCU even when a temporary destination is specified. A disposable Windows account or VM is needed to verify the registry entries, generated uninstaller, and launch after an actual install while preserving the owner's profile. The package still has 40 missing dependency license texts.
