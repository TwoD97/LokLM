# HTML source compatibility

The original `src/main/services/documents/parser.ts` treats `.html` as plain
source text: `TEXT_EXTS` includes it, `parseFile` calls `parsePlainText`, and
Node `readFile(..., 'utf-8')` decodes bytes with replacement for malformed UTF-8.
Exactly one initial U+FEFF is removed. It returns `kind: 'text'`, one logical
page numbered 1, and identical `fullText`/page text. It does not extract a DOM,
decode entities, strip scripts/styles, normalize whitespace, inspect charset
metadata, or produce title/heading metadata. `.HTML` is supported; `.htm` is not.
`DocumentService` owns the filename title, original-byte hash and `text/html`
MIME. The original worker uses plain page chunking, not Markdown chunking.

The native API follows that contract:

```rust
pub struct ParsedHtml { pub text: String }
pub fn parse_html_isolated(bytes: &[u8], ticket: &Ticket) -> Result<ParsedHtml>;
pub const HTML_WORKER_ARGUMENT: &str = "--loklm-html-worker-v1";
pub fn html_worker_main() -> i32;
```

`ParsedHtml` deliberately has no inferred title, sections or physical-page
metadata. The desktop owner must dispatch the worker argument before starting
Tauri, add `.html` to its picker/extension gate, retain original bytes and
metadata, and chunk the text as original logical page 1. It must display source
as escaped text, never `innerHTML` or Markdown reinterpretation. No `.htm`
extension broadening is included. HTML tags, scripts, entities and URLs remain
untrusted source content; the worker contains no DOM/script/network engine and
does not read linked files. This is content preservation, not sanitization or
a claim that document instructions can influence application permissions.

## Bounds and isolation

The existing generic worker supplies private pipes, no caller paths/keys,
cleared environment except Windows SystemRoot, fixed errors, a 512 MiB Job
Object, one-process limit, 30-second timeout and Ticket cancellation checks.
Job attachment precedes writing document bytes. Lock/cancel kills and reaps an
active worker; a final Ticket check rejects stale responses. It is resource
isolation, not a Windows security sandbox. Non-Windows isolated execution
remains explicitly unsupported in this preview.

Input and decoded output are each limited to 16 MiB. A malformed input can
expand to three UTF-8 bytes per replacement character; decoded expansion over
the limit fails the entire import, with no partial result. Even the temporary
lossy decoder allocation is bounded at 48 MiB by input length. Raw-byte storage
preserves the exact source when decoding replaces malformed sequences. Empty
and malformed HTML markup remain accepted source text, as in the original;
empty-document indexing policy belongs to the caller. No dependencies or
shared workspace lockfile changes are required.

## Original reference evidence

`tests/generate-html-fixtures.mts` called the actual original `parseFile` on
451 fresh synthetic `.HTML` inputs, with no OCR/model/DOM invocation. The
fixture records every single byte, multibyte UTF-8 boundary combinations,
truncated sequences, UTF-16-looking bytes, one/double/internal BOM, DE/EN,
emoji, entities, declared legacy charset, script/resource strings, malformed
tags, CRLF, NUL and literal Markdown-looking source. It captures exact original
kind/page/text output and extension support. The single temporary input file
was removed after capture; cleanup checks its resolved directory stays within
the intended temporary root. No personal files are used.

Original parser SHA256:
`6fdf958a714cb30697f0d9369598b31c99dcf2be262fd86f601d4f3a6c11f678`.
Generated `tests/fixtures/original-html-source.json` SHA256:
`389069eb5cfec212138a995aa577f866186844d478e70480d42b621de9051323`.
The generator output is evidence of original behavior. Native equality is
still pending unit-test execution in the next CPU window; it is not asserted
merely because both decoders use replacement characters.

## Manual testing

1. From repository root, regenerate the reference with
   `node_modules/.bin/tsx native/crates/documents/tests/generate-html-fixtures.mts`
   (`tsx.cmd` on Windows). Expect 451 cases and the parser/fixture hashes above.
2. After a build grant, use `CARGO_BUILD_JOBS=2`, `RUST_TEST_THREADS=2` and run
   `cargo test --locked -p loklm-documents --manifest-path native/Cargo.toml`.
   Expect exact equality for every captured case, single-BOM behavior, unchanged
   malformed markup, input/output expansion rejection and existing PDF/DOCX
   tests. Run strict all-target Clippy for the same package.
3. In the granted CPU window, run
   `cargo run --locked -p loklm-documents --example html_isolated --manifest-path native/Cargo.toml`.
   Expect ten original source cases through actual private worker pipes plus
   input/output bounds, pre-cancel and locked-session rejection. This example
   does not prove cancellation in the middle of HTML decoding; its cancellation
   cases explicitly exercise the initial Ticket gate.
4. After desktop-owner wiring, import synthetic `.html` with a script, remote
   URL, literal `#` text, entities and mismatched `<title>`. Expect filename
   title, preserved original bytes, page-1 source chunks, escaped source display
   and no fetched/executed content. Check lock/cancel/reopen in that executable.
   Real UI behavior and retrieval/cited-answer checks remain integration gates.

Current status: code and original-reference capture only. Native compilation,
worker tests and desktop integration are not yet validated for this slice.
