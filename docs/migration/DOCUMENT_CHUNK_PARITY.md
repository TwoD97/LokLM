# Original document chunking differential

The frozen pre-repair Rust chunker disagrees with the actual original implementation on
28 of 47 synthetic cases. This is a reproduced parity gap, not a performance
optimization. Existing user documents, source files and indexes were not opened
or rewritten.

`native/scripts/capture-document-chunks.mts` executes the original page/Markdown
chunkers, Markdown parser and `WorkspaceDb.persistChunks` against one disposable
encrypted database with a synthetic key. It captures pre-storage UTF-16 units,
section metadata and actual SQLite text/hex/token counts. The 47 cases produce
73 original chunks, including 22 unpaired UTF-16 units at split boundaries.
The fixture SHA256 is
`779b092695b9c7c8129d5e6603237a8f7f3e969b831c4ebe4ebba1be7f949b9d`.
Original source hashes are embedded in the fixture; no native module rebuild,
model access, browser or network was needed. Targeted generator ESLint passes.

The cached CPU2 release diagnostic
`cargo run --offline --locked --release --manifest-path native/Cargo.toml -p loklm-core --example document_chunk_audit -j 2`
compiled and exited 0 in 8.73 seconds. Exit zero means the diagnostic completed;
the JSON reports `all_passed: false`. See
[the captured audit](evidence/document-chunk-audit.json).
Differences overlap: 10 chunk-count, 27 text-unit, 6 Markdown-section and 2
chunk-provenance mismatches. They include astral boundaries, overlap, JavaScript
whitespace/BOM semantics, frontmatter at EOF, fence closing whitespace and empty
heading handling. NUL-only storage and original token-count behavior are retained
in the fixture; the pre-repair diagnostic did not evaluate that boundary.

The repair must preserve both lossless pre-storage units and the observed SQLite
conversion, version new import provenance, and keep old chunks/citations/indexes
unchanged. Simply using UTF-16 lengths while slicing Rust strings cannot represent
split surrogate halves. Original fresh embedding input can differ from stored
text on these boundaries; do not silently substitute one for the other or claim
model-tokenizer parity from this capture.

## Code-only repair checkpoint (validation pending)

The prepared core implementation uses original UTF-16 units for split/overlap,
ECMAScript trimming and original Markdown frontmatter/heading/fence/table rules.
`DocumentChunk.text` is the captured SQLite representation (NUL removed before
UTF-16 replacement); `pre_storage_utf16` remains lossless, with explicit storage
change counts. Fresh token counts use the original `ceil(utf16.length / 3.5)`.
No language detection, PDF bookmark extraction or DOCX parser equivalence is
claimed by this chunker repair.

New imports atomically insert `native_chunk_provenance_v1` alongside document and
chunk rows, versioned `original-document-utf16-sqlite-v2`. Raw text imports now
hash original bytes, decode Node-compatible lossy UTF-8, strip one leading BOM
for plain text, and retain Markdown MIME. Existing same-path/same-hash imports
return their old ID without rewriting any chunk, vector or citation. Opening a
workspace never backfills or reindexes old data. Original source bytes remain
external; an immutable source archive is still a separate gap.

`Store::embedding_input` returns a private, connection-owned snapshot, including
version, lossless units and a domain-separated digest. `model_text()` explicitly
rejects NUL and isolated surrogate units; it never embeds stored replacements in
place of the original fresh input. Imports with these units remain available for
lexical search/reading and report their embedding limitation immediately. Index
preflights the entire pending set before its first embedding/vector write, then
`put_vector_for_input` verifies ownership and unchanged input in the vector write
transaction. `native_vector_inputs_v1` binds each saved vector to that digest;
new-provenance dense results require that binding. Legacy `put_vector` is limited
to legacy chunks, and existing vectors are not retroactively blessed with a new
input identity. The root's pre-limit retrieval scopes remain unchanged.

Production checked chunking admits at most 16 MiB decoded input, 50,000 chunks,
8,192 Markdown sections, 4,096 UTF-16 units per heading breadcrumb and 32 MiB
combined chunk text/units/heading output. A model conversion admits at most 2,000
units for new chunks (legacy stored text separately capped at 32 KiB). Boundary
rejection is explicit, not truncation. Source equality proves the admitted
fixture contract; no model/tokenization or GPU evidence is implied.

Prepared tests compare all 47 cases / 73 chunks / 22 isolated units, original
stored text/hex/token counts and provenance after encrypted reopen; exercise
transaction rollback, active-write cancellation, legacy preservation, raw-byte
hashes, strict input admission, stale/foreign snapshot rejection, missing/forged
sidecars and cascading deletion. The four existing vector tests use explicit
snapshots for newly imported records; the real Qwen vector fixture also asserts
that its captured input text is unchanged.

Validated source `34958e1c0d6867272108a2b0ba307083020cc880` passes 55 core
release tests, 3 desktop tests, strict core/desktop and WASM UI Clippy, and all
47 original diagnostic cases. Root additionally connected the existing vector
binding schema validator and tested rejection/rollback for malformed composite
keys and foreign keys. WASM rebuilt with the existing pinned wasm-bindgen
0.2.130; its output assets remain byte-identical to the accepted Copy UI.

Normal executable SHA256
`2088aed624c6d366913d24a0f5737472552c657338202d66b925e9dce5a2054a`
passes 19 parser dispatch cases. The distinct picker-adapter executable imports
five original Unicode/NUL/Markdown cases; the normal executable then passes
encrypted reopen, exact stored passage/hash/page/heading checks, lexical search
and locked-read rejection. The reader screenshot was inspected after disabling
capture-time animations: text is readable and the modal is opaque. No UI styling
changed. The first harness attempt used the stale label `Lock vault`; the final
check uses the actual `Lock` button and waits for the password form. Both the
initial failure and final success are retained separately.

See `evidence/windows-document-chunks-executable.json` and
`evidence/native-document-chunks.json` for exact source/artifact hashes and
validation evidence. The earlier 28-failure JSON and all frozen executable
manifests remain intact. Real OS picker, unsupported-unit tokenizer equivalence,
GPU inference, installer and full parity remain unvalidated.

## Manual testing

1. Preserve the committed original fixture and its hash above. Recapture with
   `node node_modules/tsx/dist/cli.mjs native/scripts/capture-document-chunks.mts`
   only if adding original boundary cases; never rebuild shared native modules.
2. In the granted CPU2 window, run core release tests and strict core/desktop
   Clippy, then `document_chunk_audit`. Require `all_passed: true` and zero
   differences; exit zero alone is insufficient. Keep the pre-repair evidence.
3. Build normal and `ui-test` Windows binaries from the same reviewed source,
   freeze each separately, and record path/hash/size under `normal` and `uiTest`
   in a new build manifest. Set `LOKLM_CHUNK_BUILD_MANIFEST` to that manifest and
   run `node native/scripts/native-document-chunks.mjs` in the granted no-model
   native slot. It uses copied original synthetic vault credentials, five
   captured inputs and the existing bounded picker adapter only in `ui-test`.
   Expect exact stored passages/hash/page/headings, idempotent imports, explicit
   unsupported embedding notices, normal-executable reopen/read/search, locked
   read rejection and unchanged fixture/source files. Inspect the screenshot.
4. Separately check a normal executable's real OS picker on those synthetic
   files. The scripted `ui-test` picker is not OS picker acceptance. Do not load
   models to test the warning. Original app/install/user data remain untouched.
5. Actual fresh-tokenizer equivalence for isolated UTF-16/NUL, GPU inference,
   performance comparisons, source archives and full application parity remain
   separate gates. Do not unlock unsupported inputs by replacing stored text.
