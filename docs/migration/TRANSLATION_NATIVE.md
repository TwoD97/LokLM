# Translation boundary preparation

Core reference validation passed on 2026-12-01; native integration remains pending.
No model, GPU, training or dependency change is included in this slice.

`capture-translation-reference.mjs` ran the actual original TranslationService,
segmenter and detector with a deterministic synthetic provider. It verified the
four reference source hashes against the current original-app checkout and
captured all supported targets, the Hebrew alias, blank input, the 200,000 UTF16
unit limit, readiness/provider/abort errors, context bounds, prompts and progress.
There are 120 chunk cases and 87 service cases. The fixture retains UTF16 arrays,
including unpaired units, rather than losing them through JSON string decoding.
Its compact JSON is 2,220,228 bytes with SHA256
`a2b152f7a09dabd524b13edbf15266f499332dccb00d6f63a55c8ca3a340b70e`.
The first pretty-printed capture exceeded the 8 MiB serialization bound and wrote
no output. Compact serialization preserves every input/result unit within the
same bound; no cases or expected outcomes were removed.

The prepared Rust core uses the already pinned ICU segmenter, original target
table and system prompt. It preserves byte-bounded code-point chunking, original
paragraph/sentence/whitespace boundary preference, ECMAScript trimming and exact
outer whitespace reconstruction. The original captured sentence locale is
recorded as de-AT. The first test run exposed an incorrect English-only test/API
assumption. The fixture was preserved; the API now accepts an explicit resolved
sentence locale, and the original 120 chunk/count/reassembly cases pass with the
captured de-AT locale. The desktop caller must forward its resolved Intl locale;
the convenience core entry point is explicitly locale-neutral (und). This does
not establish cross-version ICU parity for every host locale.
Preparation uses the original maximum 4096 utility context, minimum 1536,
1024-byte input ceiling and per-chunk output budget. Successful output must cover
every chunk; empty output is an error. Empty source bypasses model readiness.

The native view/caller described below is implemented but not yet compiled or
accepted. On-demand selected-provider readiness and automatic semantic indexing
remain missing. Actual translation quality, live GPU cancellation and clipboard
acceptance remain untested. Core reference tests do not establish native provider
lifecycle, runtime abort or status notification behavior.

Three release test groups and strict target Clippy passed after the locale fix.
The first failed test log and final passing logs are preserved separately in
`evidence/translation-core-20261201`. All fixture bytes and dependency pins are
unchanged. No native Translation view or generated translation is claimed tested.

## Manual testing

1. With the original checkout's existing Node/tsx loader, run
   `capture-translation-reference.mjs <original-checkout> <new-json>`. Expect
   120 chunk cases, 87 service cases, `modelExecution:false` and the hash above.
   Changed source hashes or an existing output file must be rejected.
2. After the current Writing compiler/native window releases, use the pinned
   Rust 1.95 toolchain and one build/test worker to run locked offline
   `loklm-core --no-default-features --test translation`, then strict Clippy for
   that target. Check literal reassembly, surrogate boundaries, sentence counts,
   all language names/prompts and the original size/empty/context negatives.
3. Keep Translation dimmed in the released app until its actual caller and UI
   are implemented and tested. Future acceptance must translate DE/EN/CJK text,
   preserve names/numbers/URLs/Markdown, cancel a multichunk request, reject late
   progress on lock/navigation and save a separate document without changing
   its source. Synthetic provider text is not generated-quality evidence.

## Native integration snapshot (not yet compiled)

The native caller and original-style view are now prepared: text/document modes,
all target languages, explicit Intl sentence locale, actual IPC progress, stop,
literal output, clipboard retirement, linked scrolling and a separate generated
Markdown document. The document selector uses the active native workspace and
switches that workspace explicitly. Settings currently has no complete original
language/provider selection; English is the UI/default target until that parity
slice. Model readiness currently requires a generator loaded through Settings.

`create_generated_markdown` commits encrypted source before any parsing/indexing.
The existing guarded reindex transaction then adds passages; a failure leaves the
source recoverable through Reindex. Semantic indexing still uses the native
Index action. It does not claim the original automatic embedding queue yet.
Translation generation uses the original 4096 utility context and permits the
actual 2176-token ceiling with complete-output and observed GPU checks; Writing's
8192/2048 behaviour is unchanged.

New storage tests cover restart, failed index retaining the source, separate IDs,
unchanged original revision, cancellation, encrypted bytes and oversized indexed
text rejection. The document-text reader joins all stored chunks in original
ordinal order, retains overlap and rejects oversized input rather than truncating.
Native no-model acceptance is prepared in `normal-translation.mjs`: real boundary,
channel, document read/save/restart checks plus explicitly synthetic translations
and clipboard responses. No positive model/UI or OS clipboard result is claimed.
These integration tests, the new normal build and screenshots are pending.

### Additional manual testing

4. After the Mistral compiler lease is released, run the pinned bounded
   `build-translation-preview.py --output native/artifacts/<fresh-build>`.
   Expect core storage/reference tests, inference/desktop tests, strict Clippy,
   WASM and normal CUDA build; no model is loaded during this command.
5. Run `supervise-translation.py --build <build> --output <fresh-output>`.
   Verify both Text and Document modes, exact literal output, source preservation,
   saved new document after restart, cancellation and lock, and inspect both theme
   screenshots. Positive translation/copy are explicitly in-page adapters.
6. Separately load the pinned Qwen4B on an explicitly selected GPU in Settings.
   Translate DE/EN/CJK text with names, numbers, links and multiple paragraphs.
   Check every actual output, progress, stop, lock and a clean subsequent request.
   Save a translation, restart and reindex it; its source document must not change.

## Cancellation review and prepared GPU check

Read-only review found two renderer retirement gaps before compilation. A cancelled
document read now resets its selection so the same document can be selected again.
An interrupted save retains a visible uncertainty notice and labels a subsequent
request “Save another copy”; global cancellation refreshes the durable library.
The native harness delays publication of actual completed backend reads/saves to
exercise both cases. This deliberately does not pretend cancellation rolls back
an encrypted source that already committed.

The `translation` inference example and `validate-translation-gpu.py` are prepared,
not executed. They require the exact existing Qwen4B hash and explicit GPU index,
perform five DE/EN/JA cases including multichunk reassembly, preserve raw output,
check identifiers/URL/time/outer whitespace, then test cancellation, lock and a
clean subsequent request. Passing these smoke checks would still require human
translation-quality review and would not establish actual native GUI model IPC.
The runtime is bounded to ten minutes, the whole supervisor to thirty minutes;
it refuses known overlapping model workloads and requires 12 GiB free GPU memory.
It is not a GPU performance benchmark or GTX 1080 Ti acceptance.

## First native compile and original wording (2026-12-04)

The reinstalled machine (user `2D-Base`) compiled the native Translation line
for the first time with the pinned Rust 1.95.0 toolchain, CPU-only features and
the committed Cargo.lock. The deleted vendored BERT vocabulary fixture and the
organizer build logs were restored from git before any change.

The first UI compile failed: the document selector moved its editor handle into
a `Show` child, which Leptos requires to be `Fn`. The handle is now cloned per
render. The view then adopted the original English strings: title
“Translation” and subtitle, “Detected: {lang}”, “Translation ({lang})”,
“{s} s · {n} sentences”, “{n} of {total} sections translated” (shown only after
the first progress report, as the original), “Choose a document…”/“No
documents”, “Loading document…”, “Saved as “{title}”” and the stopped notice.
The Stop button is labelled “Stop” and becomes a disabled “Stopping…” until the
shared busy state settles, as the original `stopping` flag. A status notice now
tells the user when no generation model is loaded; unlike the original
`not_installed` gate it keeps the workbench usable, because the native app has
no persisted installed-but-unloaded provider state and loads models explicitly
through Settings. German UI strings still wait for the Settings language slice.

Passed on this machine (debug profile, `--locked`, no model, no GPU feature):
`loklm-core --test translation --test translation_documents` (6 tests),
`loklm-inference` lib (31 tests), `loklm-native` bin (14 tests including a new
Translation request-parsing test), strict Clippy for the UI crate on
wasm32-unknown-unknown and for the desktop/inference crates, a `cargo check` of
the `translation` inference example, and an offline release `trunk build`.
The desktop test binary requires `native/dist` to exist, so the trunk bundle
must precede it; `build-translation-preview.py` orders the phases the other way
and will need the bundle from a previous run or a reordered phase list.
`normal-translation.mjs`, `supervise-translation.py` and the GPU validator were
re-pinned to the new profile but have not been executed. No acceptance of the
native view, clipboard, cancellation or translation quality is claimed here.
