# Code parser and storage compatibility

This is the first documents-only codebase slice: a bounded pure byte-input
parser/chunker. It is not a folder importer or AST parser. No filesystem,
scripts, dependencies from imported projects, models or network are invoked.
The API is `loklm_documents::code::parse_code(bytes, &options, &ticket)`.
`CodeParseOptions` contains optional `rel_path` and `max_chars`; the default
UTF-16 budget is 2000 (also for explicit zero), with supported positive integer
budgets up to 8000. These include the original settings range 500–8000 and
small original-test budgets. Negative/fractional/nonfinite JavaScript options
are not representable in the typed native API.

`ParsedCode` returns original Node-compatible UTF-8 `source_text` (BOM/NUL
preserved), chunks, and `loklm-code-utf16-storage-v1` provenance. Caller retains
raw bytes/hash; no existing index is rewritten. Declaration patterns, JS
whitespace, UTF-16 budgets, original 0.35 declaration threshold, ordinal,
scope, heading path and camel/snake context prefix follow the actual original
`codeChunker.ts`. Scope is the original heuristic's last recognized declaration,
not a certified enclosing AST symbol. Null versus empty path behavior is
preserved; code language tagging remains null in the original and belongs to
caller integration. No path/context prefix is prepended to citable chunk text.

## Two actual original boundaries

The original `DocumentService` embeds `contextPrefix + LF + chunk.text`, then
`WorkspaceDb.persistChunks` removes NUL characters before binding text to
SQLite. Original JS hard-splitting can separate UTF-16 surrogate halves. The
actual SQLite binding converts each resulting unpaired half to U+FFFD; JSON
serialization alone retains it as an escape. These are different observable
contracts, not grounds to silently replace source or embedding input.

Each `CodeChunk` therefore carries:

- `text`: exact original post-storage text, including the observed replacement
  behavior. A NUL-only chunk can have empty stored text; it is not dropped.
- `pre_storage_utf16: Vec<u16>`: lossless original chunk units, including NUL
  and any split surrogate. Prefix/LF is separate in `context_prefix`.
- `storage_changes`: counts of removed NUL units and unpaired-surrogate
  replacements, so the transformation is explicit.
- `scope`, `heading_path`, `context_prefix` and `ordinal`: original metadata.
- `legacy_page_from/to`: original 1-based **virtual** line indices after
  hard-splitting long lines. These must never be labeled physical source lines.
- `physical_line_from/to: Option<u32>`: independently mapped inclusive original
  source lines. Each hard-split piece keeps its raw source line ID. These ranges
  can cover leading/trailing whitespace trimmed from chunk text; they are not
  byte spans or a claim of verbatim substring identity across inserted breaks.

The desktop/core integration owner must explicitly select the original
pre-storage representation for fresh embedding, or reject an unsupported lone
surrogate case. It must not silently embed `text` instead. This slice does not
certify the model tokenizer's handling of unpaired UTF-16. Original deferred
backfill uses already stored text and thus differs from fresh input on these
edge cases; no embedding fingerprint or reindex rule is silently changed here.

## Evidence and bounds

`tests/capture-code-storage.mts` runs the real original chunker, embedding-input
formatter and `WorkspaceDb.persistChunks` against a fresh synthetic encrypted
SQLite database with a synthetic fixed key. No AuthService, Argon2, user vault
or model is used. The existing Node SQLite ABI loaded without rebuilding any
module. Exact original UTF-16 units, JSON bytes, SQLite text/hex, metadata and
physical mapping are captured. Temporary cleanup verifies the resolved path
stays within its newly created synthetic temp directory.

The expanded capture has **110 cases**: declaration patterns, code languages,
indentation, BOM versus NEL/JS whitespace, CRLF, trailing empty lines, path
prefixes, null/empty path, NUL-only text, malformed UTF-8, long lines, and astral
cut positions at budgets 1–8. Its final generated LF-byte SHA256 is
`fd546f4b78344bfc01beed3c2bcefddf54f395677f5a4debc961ff99f40f78b2`.
Per-source SHA256 values are inside the fixture. Git newline conversion can
alter checkout file hashes. The original eight-case probe had hash
`84af54c4ddd08614c2b18055282449c8a40d0a08644bdfdae707dd9d350e9975`;
that earlier measurement is superseded by the broader capture, not reused as
the new fixture's identity.

Input is capped at 16 MiB, decoded and serialized output at 16 MiB, chunks at
8192, physical/virtual lines at one million, and relative-path metadata at
4096 UTF-16 units with no NUL. These are explicit native admission bounds, not
claims that the original importer imposed the same limits. Serialized quotas
include both text forms, numeric-array expansion, escaping and repeated
path/scope metadata. Each chunk is counted before accumulation, preventing a
small source with a repeated long scope/path from consuming unbounded memory.
Quota or Ticket failure returns no partial result. Checks run around decoding,
per raw/virtual line, per flush, during serialized counting and before return.

The only dependency change is a direct `regex = "=1.13.2"` edge and the matching
existing lockfile edge; no version/feature upgrades. The four declaration
patterns use an explicit JS whitespace class, not Rust's broader Unicode `\s`.
Regex is MIT OR Apache-2.0 and already present in the locked workspace.

## Explicit next slices

Directory walking, nested ignore rules, classification, file roles, file
admission and source opening remain separate. The audit found the original
walker cap of 1,000,000 bytes, case-sensitive default ignored directories,
case-insensitive `ignore` 7.0.5 globs, nested precedence/parent pruning, root
`.git/info/exclude`, and a top-level directory selection only without root
`.gitignore`. It does not load `.lokignore` or sort traversal explicitly. It
skips symlinks but does not fully protect against concurrent path replacement.
Classification has a separate 5000-file cap and sees a broader path set.

The walker can select extensions such as `.mts`, `.pyi` and `.mdx` which the
later `DocumentService.isSupported` gate rejects. This inconsistency is
recorded, not silently broadened by this parser. There is no content-based
binary/NUL detector in the original code path. No production directory is
scanned by these reference captures. The release owner retains all desktop,
core, UI, worker-dispatch, embedding and sync integration.

## Manual testing

1. Run `node_modules/.bin/tsx native/crates/documents/tests/capture-code-storage.mts`
   (`tsx.cmd` on Windows). Expect 110 original cases, no logged key/source, and
   the expanded fixture hash above. An ABI mismatch is a blocker: do not rebuild
   shared native modules just for this capture.
2. In a separately granted CPU2 window, set `CARGO_BUILD_JOBS=2` and
   `RUST_TEST_THREADS=2`, then run documents tests and strict all-target Clippy
   with `--locked --manifest-path native/Cargo.toml`. Expect exact fixture text,
   UTF-16 arrays, metadata and physical mappings, plus quota/revocation tests.
3. Run `cargo run --locked -p loklm-documents --example code_cancel --manifest-path native/Cargo.toml`
   in that window. Expect concurrent cancel/lock to return Revoked within two
   seconds, then a successful fresh request. It logs counts/times, not source.
4. After release-owner integration, use a synthetic code file with declarations,
   a long astral line and NUL. Verify source retention, displayed physical line
   identity, explicit transformation handling and intended embedding admission.
   Do not infer directory-import, real-model or UI parity from parser fixtures.

## Recorded Windows validation

The granted CPU2 window passed **14 document unit tests**, including exact
comparison of all 110 original code cases / 254 chunks and the prior 451 HTML
reference cases. Code comparisons cover pre-storage units, stored text,
transformation counts, context prefixes, headings/scope, legacy virtual indices
and mapped physical ranges. All-target Clippy with `-D warnings` passed.
The first compile required an explicit `usize` annotation on the virtual-line
counter; this type-only correction is the sole production change after the
code-only `96c8a99` snapshot. No fixture values changed to obtain a passing run.

The debug cancellation example returned `Revoked` for concurrent cancel and
lock in 82/81 ms from entry, with revocation requested after 5 ms. A subsequent
fresh request succeeded. These are functional smoke observations, not a speed
comparison or proof of the exact internal point at which cancellation arrived.
The exact debug executable SHA256 is
`e322e6420dcc8342a30e81a93ad3845b61ad6ee698c7132b54a89f531d9f5ca6`.
Ignored logs: `native/artifacts/code-documents-tests.log`,
`code-documents-clippy.log`, `code-cancel.log`. Tests took 1.38 seconds after
incremental compilation; Clippy took 2.74 seconds. CPU slot released explicitly.

No model/GPU/browser work, benchmark or training was run. GPU-only model
acceptance remains independent of CPU parser validation. Native desktop
integration, filesystem selection/sync and actual embedding behavior remain
separate gates; this is not a complete codebase-import acceptance result.
