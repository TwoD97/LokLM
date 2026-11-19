# Source-level plan for missing parity

This is a reviewable implementation design, not an applied upstream patch. The
upstream revision and links are in CAPABILITIES.md. Do not remove the request
admission prohibition alone: that would activate grammar during private thoughts
or allow unconstrained final text.

## Bounded128 then checked schema, same sequence

The existing LokLM contract samples at most 128 private tokens, commits each
sample exactly once, rejects EOG before closure, and commits either the natural
`</think>` or a verified `\n</think>` suffix. It includes private + natural/forced
closure + final envelope + EOG in ONE max-output/context budget. Only counts
leave the private phase. The existing model tokenizer proves closer identity,
attributes and suffix round-trip; the word "think" alone is not a boundary.

Proposed narrowly scoped upstream changes:

1. `mistralrs-core/src/request.rs`: introduce a dedicated, internal checked-phase
   request configuration carrying verified closer/suffix IDs, 128 allowance,
   ordered schema/compiled recognizer, and a single total cap. Keep the existing
   general `reasoning_max_tokens + Constraint` prohibition. Reject tools, multiple
   choices, adapters, speculative/MTP paths, raw logits and public streaming in
   the new mode. Do not pass an arbitrary user-owned schema into this path.
2. `engine/add_request.rs`: tokenize the exact immutable ContextPlan messages;
   prove role delimiters in untrusted content cannot become special tokens;
   verify Qwen ChatML opening and closing IDs against the actual pinned GGUF.
   Enforce actual prompt + total output + existing margin <= selected window.
   Compile the original ordered schema before any sampling, but keep its
   recognizer inactive. Compilation failure must stop admission, never weaken
   constraints. Reserve at least one envelope/EOG token beyond worst-case private
   and closure allowance. Reject incompatible tokenizer/template metadata.
3. `sequence.rs`: store `Private { count }`, `Closing { cursor }`,
   `Envelope { recognizer }`, `Complete` states and counts separately. Retain the
   SAME sequence/KV/recurrent-state/cache position throughout. Count the natural
   closer separately from the 128 thought allowance; forced closure starts only
   after the 128th thought has actually committed. Return errors rather than
   saturating counters. Keep canceled/completed state terminal.
4. `pipeline/sampling.rs`: before sampling, select unmasked deterministic private
   logits, exact forced closure IDs, or final grammar-masked logits according to
   phase. After decode/commit acknowledges the closing token, activate the
   precompiled llguidance recognizer at its initial state; never feed private or
   closing tokens into it. The existing tool-call grammar activation code shows
   an internal activation mechanism, but is not reusable as checked semantics.
   Keep the phase mode out of batch/speculative fast paths until they honor the
   same state transitions and commit counts.
5. `reasoning_parsers/budget.rs`, `pipeline/sampling.rs`, `response.rs`: bypass
   detokenization, completion byte accumulation, logprobs, reasoning_content,
   callbacks and prefix-cache export for private tokens in this dedicated mode.
   Current generic reasoning parsing decodes bytes and can return private strings;
   stripping those in the application does not meet counts-only isolation.
   Zeroize envelope buffers after ComparisonPlan parsing and on every error.
6. Expose a buffered checked result with exact private/natural/forced/envelope/EOG
   counts and terminal reason. Adapter runs the existing ComparisonPlan::parse
   with the same language, catalog, ordering/duplicate-key rejection, citation
   grounding and answer limit. Grammar-valid JSON alone is insufficient.

A two-request SDK solution is NOT equivalent: it drops/rehydrates model state,
can retokenize or duplicate closure, serializes private text, consumes independent
budgets and cannot establish identical recurrent state. A permissible two-phase
API must transfer an opaque in-engine sequence lease, retain KV/recurrent state,
never return private text, and accept a recognizer switch only at a verified
committed token boundary. The published SDK has no such checked lease API at the
pin. The single-sequence internal patch above is the narrower proposed route.

JSON Schema order is an additional compatibility issue: the current core retains
ordered keys and rejects duplicate decoded keys. Do not turn the schema into a
generic serde_json::Value and assume property order survives; use an ordered
serialization/grammar bridge and prove generated member order in tests. Avoid a
global serde_json preserve_order feature change to the application.

Required tests before enabling: natural closure at first/128th sample; forced
multi-token closure after 128 commits; EOG before closure; exact budget exhaustion;
cancel at sampling, commit and switch boundaries; callback/log capture proving no
private bytes; multi-byte output splits; malformed/duplicate/reordered schema
members; forged/missing citations; no partial publication; same catalog after
caller mutation; actual baseline GGUF close-token and template fixtures; actual
GPU execution and complete-process peak memory. Tests must compare against the
existing llama bounded-count contract, not merely against new implementation.

## Baseline embedding and ranking ports

These are model-format implementations, not loader aliases. The pinned embedding
loader supports original Qwen3/Gemma checkpoints; the documented GGUF route does
not load embedding models. No BGE GGUF classifier/ranking implementation was
identified in the pinned dispatch.

- Qwen embedding: extend GGUF architecture/loader dispatch with an explicitly
  typed embedding pipeline that maps the **actual baseline** metadata/tensor
  names, keeps Q8_0 weights, returns correct last-token hidden state, and preserves
  the core 4096-token/1024-dimension/preprocessing/query-prefix/L2 contract. Verify
  baseline GGUF tensor inventory in a separately authorized bounded metadata
  phase first. Do not load the causal-LM path and call its logits embeddings.
- BGE embedding and reranker: inventory the exact two GGUFs, tokenizer vocabulary,
  positions/segments/attention masks and tensors; implement the needed encoder
  and classification head in Candle with supported quantized GPU operations.
  Preserve mean pooling for BGE embeddings; rank uses the exact existing pair
  framing, 1024 context, 2800 UTF-16 cap and sigmoid scalar output. Reject missing
  heads/dimensions/unsupported quant kernels. Architecture is unverified until
  metadata is inspected; don't infer it solely from model names.
- Add GPU device/placement and kernel telemetry for every operation; ensure
  quantized kernels don't silently execute the model on CPU. Compare finite
  normalized vectors and retrieval/rank ordering on synthetic multilingual/code
  fixtures, with published tolerance and exact artifact identity. Keep a new
  backend/precision/runtime fingerprint even if values are numerically close.
- Preserve baseline files and never convert, download replacements, train or
  re-label existing indexes to make tests pass. These ports are substantial
  unfinished work and need a separate implementation scope/runtime slot.
