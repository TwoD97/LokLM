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
lossy decoder allocation is bounded at 48 MiB by input length. The desktop hashes
the original bytes and preserves the original source file/path/size; it does not
claim an archived raw-byte copy inside the vault. Decoded chunks cannot reconstruct
malformed original bytes. Empty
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
The generator output records original behavior. Native unit tests compared
the exact decoded text against every one of these 451 captured cases and
passed with no mismatches. Hashes above describe generated LF fixture bytes
and the exact original-parser bytes read during capture; Git line-ending
conversion can change checkout file hashes without changing these values.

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
   input/output bounds, pre-cancel and locked-session rejection, then concurrent
   cancel and lock during two admitted 16 MiB synthetic source requests. Both
   must return `Revoked` within two seconds and a subsequent worker must succeed.
   These exercise the request lifecycle; timing does not locate cancellation
   within decoding versus private pipe transport or worker startup.
4. After desktop-owner wiring, import synthetic `.html` with a script, remote
   URL, literal `#` text, entities and mismatched `<title>`. Expect filename
   title, preserved original bytes, page-1 source chunks, escaped source display
   and no fetched/executed content. Check lock/cancel/reopen in that executable.
   Real UI behavior and retrieval/cited-answer checks remain integration gates.

## Recorded Windows validation

Production HTML code at `aa05042` passed **10 document unit tests** (including
all 451 HTML reference cases and the existing PDF/DOCX tests) and strict
all-target Clippy. The extended debug `html_isolated` harness passed ten
reference subprocess cases, both bounds, pre-cancel/lock, concurrent
cancel/lock and a clean subsequent request. Concurrent requests returned in
260/258 ms from entry, with cancellation/revocation requested after 25 ms.
This is a functional smoke observation, not a comparative latency benchmark.
After completion, an exact executable-path process inventory found zero own
`html_isolated.exe` processes. The parent API waits/reaps and closes its Job
Object before returning. No content was printed by the worker harness.

Debug harness executable SHA256:
`21d0e5729c450d3d113d7b55569b248be3e62cca3d7410b5bc17a2f6fb18d67b`.
Ignored local evidence: `native/artifacts/html-documents-tests.log`,
`html-documents-clippy.log`, `html-isolated.log`.

The CPU slot was released. No models, GPU, browser/UI, real vaults or shared
services were used. Desktop integration, actual cited-answer/source UI and
other-platform worker behavior remain separate validation gates.
