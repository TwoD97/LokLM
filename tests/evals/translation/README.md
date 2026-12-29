<a id="translation-eval--wo-ist-der-sprach-cliff-der-ship-modelle"></a>

# translation-eval — Where does language quality drop for the shipped models?

Does quantized Qwen3.5 perform poorly enough in language X to justify downloading a second model (Gemma-3-4B as a fallback)? For which tier (lite/standard/pro)?

The evaluation tests translation in both directions on FLORES-200 devtest across 35 languages, covering all available official EU languages, Nordic and Baltic languages, and major community and world languages.

- **en→xx** tests whether the model can _write_ in X. In LokLM, a user asking in Polish should receive a Polish answer.
- **xx→en** tests whether the model _understands_ X when the corpus contains documents in X.

Models run exactly as shipped, with the same GGUF files (Q4_K_M, identical to the installer buckets), node-llama-cpp and noThink via the production chat path's thought budget. Translation serves as a proxy. A model that cannot translate FLORES sentences into Hungarian is unlikely to produce a RAG answer in Hungarian.

<a id="ablauf"></a>

## Workflow

```
pnpm models:translation        # Shipped trio + Gemma Q4/Q6 (about 16 GB, skips existing files)
pnpm evals:translation:data    # Fetch the FLORES subset (about 20 s, 35×100 sentence pairs)
pnpm evals:translation         # Run one subprocess per model
```

Output goes to `tests/evals/report/translation-runs/<stamp>_<sha>/`. See `summary.md` for the matrix and verdicts, `configs/<label>/per-question.jsonl` for individual translations to analyze errors, and `result.json` for chrF++.

Resume as with the answer pack by specifying the same `--run-dir` again. The runner skips completed models and resumes partially completed ones at the segment level.

Run a smoke test before a long evaluation.

```
pnpm evals:translation -- --limit 3 --langs de,tr
```

<a id="scoring--zwei-stufen"></a>

## Two stages of scoring

1. **chrF++** (built into TypeScript, immediate) is a character n-gram F-score. Use it to rank models within a run and spot outright failures. As a rule of thumb, < 30 indicates failure, 45+ is solid and differences of about 3 points or more are meaningful.
2. **COMET** (`Unbabel/wmt22-comet-da`, optional but recommended) is a neural metric that correlates much better with human judgment. It requires Python.

```
py -3.12 -m venv .venv-comet
.venv-comet\Scripts\pip install torch --index-url https://download.pytorch.org/whl/cu128
.venv-comet\Scripts\pip install -r tests/evals/translation/comet/requirements.txt
.venv-comet\Scripts\python tests/evals/translation/comet/score_comet.py --run-dir <run-dir>
pnpm evals:translation:report -- --run-dir <run-dir>     # Rebuild the summary with COMET
```

The cu128 build of torch supports the 5090/Blackwell. `--cpu` also works but takes longer.

<a id="verdicts-lesen"></a>

## Reading verdicts

In `summary.md`, each shipped tier has a “vs gemma-baseline” block. A fallback is worthwhile for languages where Gemma leads by more than the threshold (COMET 0.03 / chrF 3, with constants and rationale in `report.ts`). Languages below the absolute floor are unusable regardless of the comparison. Gemma runs in both Q4 (already in the evaluation pool) and Q6 (the download candidate). If Q6≈Q4, the model itself accounts for the drop more than quantization.

<a id="grenzen--bewusste-entscheidungen"></a>

## Limitations and design decisions

- **Source** — The `haoranxu/FLORES-200` mirror (ALMA paper) is public. The original Meta tarball is unavailable and FLORES+ requires a token. The mirror lacks sk/hr/sl. To add them, supply the same format from `openlanguagedata/flores_plus` (HF token) and extend `languages.ts`.
- **Sample** — Take 100 of 1012 devtest sentences at deterministic intervals, using identical indices across languages and runs. This gives ±1–2 points on the corpus mean. For tighter estimates use `--n 300` in `evals:translation:data`.
- **chrF++ differs slightly from sacrebleu** because word tokenization is simplified (see `chrf.ts`). Comparisons within a run are valid. Use COMET for comparisons with published results.
- **Placement defaults to auto (GPU)**. Placement affects timing alone. Avoid presenting `meanMs` from this run as end-user latency. Use `--placement cpu` for CPU measurements.
- Serbian prompts specify "(Cyrillic script)" to match the FLORES reference. Otherwise a small model may write Serbian in Latin script and the metric may score a correct translation as a complete failure.
