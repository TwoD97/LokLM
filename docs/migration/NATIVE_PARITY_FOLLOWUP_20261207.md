# Native parity follow-up on Windows

## Account copy, standalone summary, and chat settings

The normal Rust 1.95.0 CPU desktop executable exercised wrong-password rejection and successful account copy through the physical Windows picker, then opened the encrypted copy. The harness compared the original vault and workspace database with the committed fixture bytes after restart. The copy omits unrelated account-root files and temporary workspace vector work directories. It admits the v6 vault format and preserves encrypted workspace records for the native reader. Legacy v4 and v5 conversion and broader installed-user migration still need separate compatibility coverage.

The Library action menu opens a standalone document summary dialog. The CPU run checked the real model-unavailable error and keyboard focus return. Core tests used deterministic generated text to exercise large-passage splitting and reduction. The implementation uses the document language, preserves the original 512-token whole/partial/reduce prompts, and saves only against the source snapshot that supplied the text. Model-backed summary quality and summary-embedding retrieval are pending GPU and routing validation.

The normal app run created and renamed a conversation, assigned one document as its source scope, restored that scope after restart, and verified saved answer-language and calendar week-start preferences. The account preference supplies forced language or auto-detection for new questions, with a manual override available in the composer.

See the [desktop receipt](evidence/native-parity-20261207/account-summary-scope.json), [summary error](evidence/native-parity-20261207/summary-model-unavailable.png), and [conversation sources](evidence/native-parity-20261207/conversation-sources.png). The staged CUDA baseline remains at `C:\nic\cuda\loklm-native.exe`; set `LOKLM_INTEGRATION_BASELINE=1` when running the current desktop harness against that historical binary.

## Library organization and folder reconciliation

The normal desktop run created nested virtual folders, moved a document, pinned it, stored tags, filtered by tag and restored the folder and pin after restart. The folder sync panel connected a real directory through the Windows picker. Manual reconciliation imported a new source, ignored a dependency directory, refreshed changed source text, preserved stored passages when the file disappeared, and cleared the missing marker when the file returned. Disconnect removed indexed copies for the disconnected root and preserved the actual fixture source file.

See the [desktop receipt](evidence/native-parity-20261207/library-organization-sync.json), [organization controls](evidence/native-parity-20261207/library-organization.png), and [missing-source reader](evidence/native-parity-20261207/folder-sync-missing-source.png). Background watching and codebase-specific ignore and directory-selection rules remain open.
