# Quiz schema compiler boundary

The original node-llama-cpp `GbnfJsonSchema` dialect requires every declared
object property. The captured Quiz schema therefore has no JSON Schema
`required` array. Forwarding it unchanged to the pinned native JSON Schema
compiler made every question field optional and allowed `[{}]` through the
grammar, although question validation correctly rejects that result.

`quiz_compiler_schema` adds the five required field names and explicitly
disallows additional fields only for the native compiler input. The original
core schema, prompts, parser, citations, fixtures and output budget remain
unchanged. This is a dialect translation, not relaxed question validation.

Independent source evidence is retained in
`evidence/quiz-gpu-20261202/grammar-source-review.json`. It distinguishes the
workspace-pinned node-llama-cpp 3.21.1 source from the installed 3.18.1 package:
the latter's pure grammar/validator capture is corroborating evidence, not an
exact-version execution claim. Neither needed a model. Native source confirms
that absence of `required` makes the properties optional; its existing default
already disallows extra properties for this object schema.

The new unit test verifies that removing the two adapter fields recovers the
unchanged original schema and that the actual native compiler's item production
requires all five key/value rules without an optional group. Compiler and
runtime results must be recorded separately after execution.

The failed r4 actual-model output was not retained as raw text. This confirmed
compiler mismatch does not establish that r4 literally emitted `[{}]`.
Factual question quality, useful distractors and valid source grounding remain
separate checks after syntactically valid generation.

## Property order follow-up

The r10 compiler input used serde_json's sorted object keys, so its native
question grammar emitted correct_index before the stem and options. The
original grammar declares stem, options, correct_index, explanation, then
source_chunk_ids. The follow-up serializer preserves every schema value but
writes these five properties in that original order; it rejects property-set
drift. The native compiler test now checks both value equivalence and emitted
rule order. An independent source review found no blocker. The r11 compiler checks and r6 runtime phases passed; r10 and r5 remain
historical artifacts. The separate factual result is recorded in
QUIZ_GPU_RESULTS_20261202.md.

The r5 actual model run produced eleven questions, but independent review found
only five correct answer keys. Changing emission order restores original
conditioning; it is not evidence that ordering caused or fixes those errors.

## Manual testing

1. In the reviewed offline native build environment, run the inference Quiz
   tests, including the compiler translation test. Check the original core
   fixture remains unchanged and both tests pass.
2. Rebuild a new normal CUDA executable and retain its source/executable hashes.
   Do not relabel the old r9 binary as containing this fix.
3. Use a fresh synthetic fixture and supervised GPU output directory. Generate
   English and German quizzes; expect nonempty validated questions and actual
   source links before scoring/history checks.
4. Repeat cancellation/lock tests and independently inspect generated questions.
   No partial questions may be published on failure or cancellation. Keep any
   failure separate from the prior normal no-model acceptance.
