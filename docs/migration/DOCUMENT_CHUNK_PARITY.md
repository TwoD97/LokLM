# Original document chunking differential

The current Rust chunker disagrees with the actual original implementation on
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
in the fixture but are not yet evaluated by the pure chunker diagnostic.

The repair must preserve both lossless pre-storage units and the observed SQLite
conversion, version new import provenance, and keep old chunks/citations/indexes
unchanged. Simply using UTF-16 lengths while slicing Rust strings cannot represent
split surrogate halves. Original fresh embedding input can differ from stored
text on these boundaries; do not silently substitute one for the other or claim
model-tokenizer parity from this capture.

## Manual testing

1. From the release worktree run
   `node node_modules/tsx/dist/cli.mjs native/scripts/capture-document-chunks.mts`.
   Expect 47 synthetic cases and the fixture hash above; no personal vault or
   file is accessed. Stop on SQLite ABI mismatch rather than rebuilding shared
   modules. Cleanup verifies the owned temporary directory before removing it.
2. Run the diagnostic command above in a CPU2 window. Inspect `all_passed` and
   the per-case mismatch categories, not just the process exit code. The current
   implementation reports 28 failed cases.
3. After repair, compare every original UTF-16 array, stored text/hex and source
   metadata; verify old imported records/citations remain identical on reopen.
   New-import provenance must identify the actual parser/chunker contract.
4. Run actual desktop import/search/source workflows on synthetic astral, NUL,
   Markdown-table and fence cases after a separately recorded normal build.
   GPU embedding and final model evidence remain separate release gates.
