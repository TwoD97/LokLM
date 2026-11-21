# Isolated note enrollment primitive

This is the first bounded implementation from `../NOTE_IDENTITY_PLAN.md`. It is **not installed in the daemon**, does not open a database, and does not make ordinary Obsidian enrollment a completed feature. Only synthetic injected-service tests have run.

`identity.mjs` exports a lossless bytes transformer and `enrollNote(request, service, options)`. The request binds an ordinary human-readable `.md` path, expected revision, and SHA-256 of the exact original bytes. Enrollment requires `options.enabled === true`. Source and output are bounded to 4 MiB; frontmatter to 16 KiB; path to 4096 UTF-8 bytes. Results contain bounded identity/revision/hash/count/insertion metadata, never body text or a file path.

## Supported text boundary

The dependency-free path supports plain notes and conservative flat frontmatter. The reviewed `yaml-header.mjs` extension adds common Obsidian YAML arrays, nested properties, quoted unrelated keys, comments and block strings through the actual installed `yaml` 2.9.0 parser. Load it with `await loadYamlHeaderValidator(explicitPackageRoot)` and pass it as `options.headerValidator` to `enrollNote`, or the fourth argument to `enrollBytes`. No host package discovery/fallback occurs. The future owner integration must select this extension for ordinary YAML support.

The transformer inserts one field or frontmatter block without reserializing existing bytes. BOM, LF/CRLF, Unicode, whitespace and body bytes remain exact. Existing canonical IDs with unrelated complex properties are byte-identical no-ops when the extension is selected. Recorded insertion offset/length permits exact reconstruction of original bytes. The original flat tests remain to prove the dependency-free path rejects unsupported input rather than accepting it accidentally.

The AST validator requires one root mapping (or empty header), unique string keys in all maps, and a direct scalar UUID. It rejects aliases, anchors, merge keys, explicit/custom tags, malformed YAML, duplicate/invalid IDs, non-string mapping keys and ambiguous identity. Header input is bounded before parsing; the resulting AST is then limited to 1024 nodes and depth 16. No `toJS`, alias expansion or YAML serialization runs. Original delimiter/encoding/output limits also apply. The prior identity port prevents silently recreating a removed/changed ID.

Rust `files.rs::source_id` remains unchanged: it recognizes literal column-zero `loklm_id:` and an uncommented UUID value. A quoted identity key, space before its colon, indentation, block UUID, escaped UUID spelling, or inline ID comment therefore raises `identity_reader_incompatible`; unrelated quoted keys and property comments work. Existing reader-incompatible notes are not silently rewritten. New IDs always use canonical unquoted syntax.

## Injected owner contract

Only `storeWithLiveBaseRevision` below is an actual upstream method. Other names are explicit new adapter ports that the future single owner must implement; they are not claimed existing CLI commands or HTTP APIs.

| Port | Required semantics |
| --- | --- |
| `readRevision(path, revision)` | Exact revision, reconstructed byte array, `deleted` boolean covering both deletion flags, current conflict revision array, source `ctime`/`mtime`. Never replace an unavailable revision with latest. |
| `readHead(path)` | Current winner revision, both deletion states, current conflicts; bounded metadata. |
| `knownIdentity(path)` | Previously enrolled identity for this tracked document, or `null`; use durable owner state, not a guessed UUID or content match. Unknown rename lineage remains an integration gate. |
| `identityOwner(id)` | Currently registered owner path or `null`; an existing different owner is rejected. This lookup is not a distributed uniqueness lease. |
| `storeWithLiveBaseRevision(file, revision, false)` | Bound actual upstream method, returning new revision or false; checks stay enabled. No force/base substitution. |

Actual cached declarations confirm `UXFileInfo` has `name`, branded path, `stat {size,mtime,ctime,type}`, optional deletion flags, and `body: Blob`. The operation supplies that body/stat shape with byte-backed Blob, preserved `ctime`, bounded edit time, and correct byte size. The future mapper must use upstream path branding/validation and bind the actual service method to its owner. It must obtain bytes from the exact revision, not reread the mirrored file.

Read/head/hash/identity/conflict failures occur before writing. A false write result raises `revision_not_written`, with no automatic retry. A thrown write error or invalid receipt raises `write_unconfirmed` and sets `writeMayHaveSucceeded=true`; it is not safe to label this no-effect. A successful receipt must then be read back by its exact new revision, compare byte-for-byte, and remain current and conflict-free before success. Readback failure/changed head yields `readback_unconfirmed` with the same uncertainty flag. Error messages expose only fixed codes. Restart/replay of an observed existing ID performs no second write.

The owner must serialize its enrollment proposals, enforce single authority, set I/O deadlines/cancellation before admission, and durably acknowledge metadata only after confirmation. A cancellation/timeout after write dispatch is likewise uncertain; do not retry the stale payload or cancel the underlying write then report no effect. No timeout/abort API is invented in this primitive. Local MVCC cannot prevent later arrival of offline conflict branches; conflict publication/index policy remains required.

## Cached source evidence

`upstream-contract.json` records the exact existing image, package version, installed lock SRI, inspected file hashes and method/body declarations. Extraction used a uniquely labeled **stopped** container, copied only the approved commonlib package and installed lock, and removed the container without starting it. Initial WSL temporary scratch later disappeared; the same scoped extraction was repeated into Windows task TEMP. Both containers reported `created`, zero start time, and were removed; a final label-filtered inventory found none. No image pull, network, service or upstream module execution occurred.

The copied installed lock and five selected commonlib files were hash-verified by `verify-upstream.mjs`. A third stopped-only extraction copied the exact image's `yaml` package, then removed its never-started container. `yaml-provenance.json` records version 2.9.0, ISC license, the declared SRI, and 76 package/license/runtime-JavaScript hashes. Its loader verifies those hashes before importing the actual cached parser. The declared SRIs are provenance, **not independently recomputed archive integrity**: no cached tarballs were available. Installed commonlib inspection confirms ordinary `put(newDoc)` with supplied `_rev` in live-base mode and 409-to-false conversion. Both full packages are retained in task TEMP, not committed.

## Validation and manual testing

From the repository root, run one worker:

```text
$env:LOKLM_NOTE_IDENTITY_YAML_ROOT = 'C:/Users/denys/AppData/Local/Temp/loklm-note-identity-20261121-audit/yaml'
node --test --test-concurrency=1 deploy/knowledge/note-identity/identity.test.mjs deploy/knowledge/note-identity/yaml-header.test.mjs
node deploy/knowledge/note-identity/verify-upstream.mjs C:/Users/denys/AppData/Local/Temp/loklm-note-identity-20261121-audit/commonlib C:/Users/denys/AppData/Local/Temp/loklm-note-identity-20261121-audit/installed-lock.json
```

Recorded 2026-11-21: final **27 tests passed** in 0.24 seconds with one test worker. This retains the original flat/service coverage, adds exact output-header boundary rejection before writing, and includes nine groups using the real pinned YAML parser. Available host physical memory was approximately 20.8 GiB before the parser validation window. Commonlib source/installed-lock verification also passed, with archive verification and upstream database execution explicitly false. Ordinary `--- explanation` and `...` Markdown first lines are preserved as plain text; only an exact frontmatter opener with a missing close is rejected. The 16-KiB output-header limit also keeps Rust's closing-marker offset below its 16384-byte bound.

1. Run the tests with synthetic data only. Ordinary no-ID notes should receive one insertion; removing it should recover every original byte, including BOM/CRLF/Unicode.
2. Inspect the CAS tests: concurrent edit/delete must produce one failed proposal without overwrite, retry, or resurrection. Failed readback must remain unconfirmed rather than success.
3. Inspect disabled, duplicate/removed ID, malformed/ambiguous YAML and reader-incompatible ID cases: there must be no write. With the AST extension, common properties must preserve bytes and replay must reuse an existing ID without a second write. Without it, the original flat path must reject complex YAML.
4. Run the verifier only against the explicitly extracted source location. It must report five source files and the installed lock verified, while keeping independent archive verification and upstream execution false.

No actual database-write or encrypted two-peer fixture has run for this primitive. Before wiring the daemon, review the precise accepted-change hook, file/reflection locking, pending readiness, persistent authority/identity state, cancellation, and verified parser installation. Then run the proposed fixture in `NOTE_IDENTITY_PLAN.md`: create a genuine ordinary note without pre-seeded frontmatter, automatic enrollment, encrypted replication, exact bytes, edits/rename/delete, restart and real revision conflicts. No production lifecycle, Compose, authentication patch, user vault or Rust file was changed here.
