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
