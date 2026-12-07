# Quiz desktop GPU reruns on 7 December 2026

The reruns use the pinned Qwen3.5-4B Q4_K_M model, RTX 5090 at CUDA registry
index zero, Rust 1.95.0, and a German application fixture. Synthetic English
and German source text matches the r7 text byte-for-byte. The automatic
English and German cases and explicit English-to-German case each begin
with fresh copies of the encrypted fixture.

The [4 December report](QUIZ_GPU_RESULTS_20261204.md) recorded r7 passing
runtime checks with one of six questions satisfying both language and factual
grounding. The English deck had German output, and a German stem referred to
BETA-2 where the source named BETA-62.

## Runtime and evidence

Release builds ran under the owned Windows Job supervisor with bounded RAM,
time and process cleanup. Before model admission and after desktop exit,
the runtime checks required at least 12 GiB free VRAM and 8 GiB free host RAM,
sampled device utilization, and checked Windows, WSL and NVIDIA process
inventories for competing model workloads. The Ollama service stayed running
with an empty loaded-model inventory and no observed GPU activity. Admission
waited for the Macro evaluator queue to release the GPU.

Build r15 and the six no-model desktop phases passed. The desktop receipt
shows German app language with an automatic English deck and an explicitly
translated German deck. All real-model runs used the real owned file picker
and CUDA load, captured cited sources and persisted scored attempts, exercised
cancellation and lock retirement, and verified the desktop child exited
cleanly. The model loader reported 2,729,969,664 weight bytes placed on CUDA0
and 33 layers requested. Full offload and per-kernel execution remain
unmeasured.

- [Build r15 receipt](evidence/quiz-gpu-20261207/build-r15/result.json) and
  [no-model desktop r5](evidence/quiz-gpu-20261207/normal-r5/ui/result.json)
- [Build r16 receipt](evidence/quiz-gpu-20261207/build-r16/result.json)
- [r8 supervisor](evidence/quiz-gpu-20261207/r8/supervisor.json) and
  [item review](evidence/quiz-gpu-20261207/r8/independent-quality-review.json)
- [r9 supervisor](evidence/quiz-gpu-20261207/r9/supervisor.json) and
  [item review](evidence/quiz-gpu-20261207/r9/independent-quality-review.json)

## Changes after review

R8 selected both prompts from the persisted deck language. All seven items
used the requested languages. The two failures were an automatic English
stem that described a team review meeting where the source only named a
review, and the repeated BETA-2 identifier in the automatic German deck.

R9 added a bilingual system instruction to copy names and identifiers
exactly and ground every premise in its citation. The German identifier was
correct. An English question nevertheless asked for the inferred *purpose*
of a review whose source only stated the day. Its keyed explanation also
ended mid-word. The translated deck gave German stems and choices, with
English source quotations in all three explanations. The stricter review
here requires localized explanations as well as localized stems and choices.

R10 kept the system instruction and changed the unit requirements to ask
about directly stated facts, use comparable distractors and explain the
answer in one complete sentence in the target language.
The six automatic English questions covered all six English facts. Both
translated items used German throughout. The automatic German deck again
produced a BETA-2 stem, this time about the project start.

R11 adds a parser check for stems that alter a numeric identifier from a
family present in the unit source, such as uppercase letters followed by a
hyphen and digits. It rejects the affected candidate and keeps valid siblings
and deliberate distractors. A regression test verifies the exact BETA-2
failure mode, its rejection index, and that BETA-2 remains permissible as an
incorrect choice. This check is limited to that identifier pattern.

- [Build r17 receipt](evidence/quiz-gpu-20261207/build-r17/result.json) and
  [r10 item review](evidence/quiz-gpu-20261207/r10/independent-quality-review.json)


## Final r11 result

| Run | Automatic English accepted | Automatic German accepted | English-to-German accepted | All accepted |
| --- | ---: | ---: | ---: | ---: |
| r7 baseline | 0/4 | 1/2 | | 1/6 |
| r8 | 2/3 | 1/2 | 2/2 | 5/7 |
| r9 | 1/2 | 1/1 | 0/3 | 2/6 |
| r10 | 6/6 | 2/3 | 2/2 | 10/11 |
| r11 | 6/6 | 2/2 | 2/2 | 10/10 |

Acceptance means the stem, uniquely supported keyed choice and explanation
are grounded in the cited source and use the persisted deck language.
The review checked each choice and read the complete citations. Some
coordinator distractors remain weak, although they are unambiguous. R11
preserved all ten accepted r10 items field-for-field and omitted the erroneous
BETA-2 item. The German deck covers the coordinator and meeting room, and
the explicit translation covers the coordinator and start day. Wider-source
quality and coverage remain open.

Build r18 completed in 346.172 seconds with 62 core tests passed and one
fixture export ignored, two UI-order tests, 33 inference tests, 17 desktop
tests, strict Clippy and the release WASM build. In r11 the real-model phase
completed in 68.750 seconds, with a clean desktop exit and zero owned
processes. Postflight found 30,051 MiB free VRAM and zero active model
workloads or loaded Ollama models. The GPU reservation was released.

- [Build r18 receipt](evidence/quiz-gpu-20261207/build-r18/result.json)
- [r11 supervisor](evidence/quiz-gpu-20261207/r11/supervisor.json)
- [r11 item review](evidence/quiz-gpu-20261207/r11/independent-quality-review.json)
- [r11 GPU release check](evidence/quiz-gpu-20261207/r11/release.json)

Only the synthetic sources and receipts are included in the evidence.
