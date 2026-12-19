<a id="offline-übersetzung-sprach-cliff-der-ship-modelle-auf-flores-200"></a>

# Offline translation — where shipped models fall short on FLORES-200

**Abstract.** We measure where the shipped Qwen3.5 models (2B/4B/9B, Q4_K_M) struggle to *write* in another language and whether downloading Gemma-3-4B as a fallback is worthwhile. The FLORES-200 devtest run (`2026-06-13T11-05-30_04b318d_dirty`) sampled 100 sentences by stride per direction across 17 languages. All decisions use chrF++ because COMET did not run. **Standard (Qwen3.5-4B) needs no fallback** (no language > 3 chrF behind Gemma-Q6, none below the floor). **Lite (Qwen3.5-2B) shows a sharp drop** (Gemma-Q6 leads by > 3 chrF in 15 of 17 en→xx directions, Serbian below the floor at 24.0). **Pro (Qwen3.5-9B) leads except in Serbian** (31.6, a script-specific outlier behind its own 4B counterpart). Comprehension (xx→en) holds up across tiers. The weakness is writing. Major caveats include missing COMET scores, only 17 of 35 defined languages tested, dirty Git state and anomalous totalMs for 2B/4B.

---

<a id="1-einleitung--motivation"></a>

## 1 Introduction and motivation

LokLM answers locally in the user’s language and reads foreign-language documents. Both depend on the shipped model’s command of the target language. Translation serves as a **proxy**. We assume a model unable to translate a FLORES sentence into Hungarian also cannot formulate a Hungarian RAG answer (`tests/evals/translation/README.md` lines 16–18).

The installer offers lite / standard / pro tiers corresponding to Qwen3.5 2B / 4B / 9B in Q4_K_M. An extra ~3 GB download (Gemma-3-4B) is justified only by measurable weaknesses in relevant languages. **Where does performance drop for each tier, and which tiers warrant the fallback download?** Sections 2 and 4 reproduce the harness decision constants (`tests/evals/translation/report.ts`).

<a id="2-aufbau--methodik"></a>

## 2 Setup and methods

### 2.1 Hardware

The run’s `env.json` records Intel i9-9900K, 16 CPUs, 31.9 GB RAM, win32 release 10.0.26200 and Node v22.15.1. Shipped and baseline models use `placement: "auto"` (GPU), here an RTX 5090 (32 GB VRAM, `papers/_evidence/methodology.md` section 2). **Important.** GPU runs check quality and correctness. Neither `meanMs` nor `totalMs` represents production CPU user latency (`tests/evals/translation/README.md` lines 81–83).

### 2.2 Harness

- **Model execution.** Shipped GGUF (Q4_K_M matching installer tiers), node-llama-cpp, `noThink: true` via thought budget as in production chat, default greedy sampling and `contextSize: 4096`. See `tests/evals/translation/README.md` lines 15–18 and each configuration’s `result.json` header.
- **Run structure.** One subprocess per model with segment-level resume using the same `--run-dir` (`README.md` lines 25, 32–33). Output in `tests/evals/report/translation-runs/<stamp>_<sha>/` includes `summary.md` (matrix and decisions), `configs/<label>/result.json` (chrF++) and `per-question.jsonl` (individual translations, deliberately skipped due to size).
- **Serbian prompt.** The explicit “(Cyrillic script)” matches the Cyrillic FLORES reference `srp_Cyrl`. Otherwise a small model may write Serbian in Latin script and chrF++ may score a correct translation as a complete failure (`README.md` lines 84–86, `languages.ts` lines 16–20 and 57).

<a id="23-metrik-definitionen"></a>

### 2.3 Metric definitions

Thresholds come from `tests/evals/translation/report.ts` lines 28–35 and rules of thumb from `README.md` lines 43–45.

- **chrF++** (custom TypeScript, immediate) measures character n-gram F-score. Rules of thumb are `< 30 broken`, `45+ solid` and differences `meaningful from ~3 points`. Simplified word tokenization in `chrf.ts` means **results differ at bit level from sacrebleu**. Within-run comparisons are sound, but absolute scores cannot be compared directly with external FLORES tables (`README.md` lines 78–80).
- **COMET** (`Unbabel/wmt22-comet-da`, neural and correlated with human judgments) **did not run**. No configuration contains `comet-scores.json` and the summary confirms the pass is pending. All decisions therefore use chrF++ (`papers/_evidence/translation.md` section 1, `summary.md` lines 5 and 97).
- **Decision constants** (`report.ts`)

| Constant      | Value | Meaning                                                  |
| ------------- | ----: | -------------------------------------------------------- |
| `COMET_DELTA` |  0.03 | Baseline lead required to justify fallback (COMET)       |
| `CHRF_DELTA`  |     3 | Same for chrF++                                          |
| `COMET_FLOOR` |  0.75 | Absolute failure floor independent of comparison (COMET) |
| `CHRF_FLOOR`  |    30 | Same for chrF++                                          |

- **Decision rule.** Compare each shipped tier with the best baseline (Gemma, **Q6 preferred**) for **en→xx only**. A baseline lead > `CHRF_DELTA` warrants fallback. A tier score below `CHRF_FLOOR` indicates failure. The rule excludes xx→en (`report.ts` lines 9–13 and 214–251).

<a id="24-konfigurationen--modelle"></a>

### 2.4 Configurations and models

See `pack.json` and `summary.md` lines 9–15.

| Label         | Tier     | GGUF file                      | Runtime (summary) | totalMs (result.json) |
| ------------- | -------- | ------------------------------ | ----------------: | --------------------: |
| qwen3.5-2b    | lite     | Qwen3.5-2B-Q4_K_M.gguf         |             0 min |                 733\* |
| qwen3.5-4b    | standard | Qwen3.5-4B-Q4_K_M.gguf         |             0 min |                 764\* |
| qwen3.5-9b    | pro      | Qwen3.5-9B-Q4_K_M.gguf         |            21 min |               1246914 |
| gemma-3-4b-q4 | baseline | gemma-3-4b-it-Q4_K_M.gguf      |            14 min |                822691 |
| gemma-3-4b-q6 | baseline | google_gemma-3-4b-it-Q6_K.gguf |            14 min |                837105 |

\* For identical 3400-segment workloads, totalMs for 2B (733 ms) and 4B (764 ms) look implausibly low relative to 9B/Gemma (≈14–21 min), likely a resume/skip artifact of the restarted run. The chrF scores are complete (n=100 per direction). We retain the recorded values with this caveat (`papers/_evidence/translation.md` section 2).

<a id="3-datensatz"></a>

## 3 Dataset

- **Source.** FLORES-200 **devtest**, mirror `haoranxu/FLORES-200` (ALMA paper, ungated). The original Meta tarball is unavailable and FLORES+ requires a token (`tests/evals/translation/README.md` lines 70–74, `languages.ts`).
- **Sample.** Deterministic stride sampling selects 100 of 1012 devtest sentences per direction at identical indices across languages and runs, `DEFAULT_SAMPLE_SIZE = 100` (`languages.ts` lines 90–103). The corpus mean has precision ±1–2 points, hence `CHRF_DELTA = 3` (`README.md` lines 75–77).
- **Directions.** Each language uses `en→xx` (can the model write in language X, as required for LokLM answers?) and `xx→en` (does it understand language X?) (`languages.ts` lines 74–81, `README.md` lines 11–13).
- **Languages.** `languages.ts` defines 35 languages. This run covers **17 languages** (de fr it es pt nl pl cs hu ro bg el tr sr uk ru ar), see section 6.
- **Run slice (`dataset.json`)** uses `flores200-slice.json`, generator `haoranxu/FLORES-200`, generatedAt `2026-06-12T19:43:41Z`, **numQuestions 3400** (= 17 languages × 100 sentences × 2 directions), numChunks 17.
- **License.** FLORES-200 uses **CC BY-SA 4.0**. The mirror follows the ALMA paper (Xu et al.). Qwen3.5 and Gemma-3 use their respective model licenses (see references).

<a id="4-ergebnisse"></a>

## 4 Results

> Figures come directly from run `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/`. For en→xx see `result.json` keys `en-<code>` / `summary.md` lines 17–37, for xx→en see `<code>-en` / `summary.md` lines 39–59. **Bold** marks the best score per row as in the summary. We skipped `per-question.jsonl`.

<a id="41-chrf--enxx-antwort-sprache-des-users--loklm-fall"></a>

### 4.1 chrF++ — en→xx (answering in the user’s language in LokLM)

See `.../summary.md` lines 17–37, cross-checked against `configs/*/result.json`.

| Language        | qwen3.5-2b (lite) | qwen3.5-4b (std) | qwen3.5-9b (pro) | gemma-3-4b-q4 | gemma-3-4b-q6 |
| --------------- | ----------------: | ---------------: | ---------------: | ------------: | ------------: |
| German (de)     |              52.1 |             57.8 |         **59.7** |          56.1 |          57.1 |
| French (fr)     |              59.2 |             63.5 |         **65.3** |          63.0 |          63.4 |
| Italian (it)    |              49.5 |             55.1 |         **56.5** |          54.3 |          54.4 |
| Spanish (es)    |              50.2 |             53.3 |         **54.0** |          52.2 |          51.7 |
| Portuguese (pt) |              59.8 |             64.6 |         **65.2** |          64.1 |          64.3 |
| Dutch (nl)      |              48.1 |             52.7 |         **52.8** |          51.4 |          51.0 |
| Polish (pl)     |              36.4 |             44.7 |         **47.4** |          45.0 |          45.0 |
| Czech (cs)      |              40.5 |             48.4 |         **48.5** |          48.3 |          47.2 |
| Hungarian (hu)  |              35.5 |             45.1 |         **47.4** |          40.9 |          41.0 |
| Romanian (ro)   |              46.6 |             54.7 |         **57.4** |          56.5 |          55.7 |
| Bulgarian (bg)  |              47.3 |             56.6 |         **59.0** |          56.3 |          57.8 |
| Greek (el)      |              38.0 |             45.7 |         **48.2** |          47.9 |          47.8 |
| Turkish (tr)    |              36.1 |             48.3 |         **50.6** |          47.6 |          48.6 |
| Serbian (sr)    |              24.0 |         **45.6** |             31.6 |          42.8 |          44.1 |
| Ukrainian (uk)  |              43.2 |             48.0 |         **50.9** |          48.8 |          48.8 |
| Russian (ru)    |              46.0 |             49.5 |         **52.7** |          49.0 |          49.1 |
| Arabic (ar)     |              39.5 |             48.7 |         **48.7** |          46.2 |          47.6 |

Full precision from `result.json` where needed includes en-de 9B=59.74 / 2b=52.13 / 4b=57.84 / q4=56.06 / q6=57.06, en-sr 2b=24.0 / 4b=45.59 / 9B=31.61 / q4=42.79 / q6=44.13 and en-ar 4b=48.69 / 9B=48.72.

<a id="42-chrf--xxen-verständnis"></a>

### 4.2 chrF++ — xx→en (comprehension)

See `.../summary.md` lines 39–59, cross-checked against `configs/*/result.json`.

| Language        | qwen3.5-2b (lite) | qwen3.5-4b (std) | qwen3.5-9b (pro) | gemma-3-4b-q4 | gemma-3-4b-q6 |
| --------------- | ----------------: | ---------------: | ---------------: | ------------: | ------------: |
| German (de)     |              61.3 |             64.2 |         **65.5** |          63.6 |          62.2 |
| French (fr)     |              61.1 |             63.3 |         **63.7** |          62.0 |          63.2 |
| Italian (it)    |              56.7 |             58.9 |         **59.3** |          57.4 |          57.3 |
| Spanish (es)    |              53.6 |             57.6 |         **58.1** |          55.7 |          56.1 |
| Portuguese (pt) |              61.3 |             67.0 |         **67.8** |          65.2 |          65.3 |
| Dutch (nl)      |              51.4 |             56.5 |         **56.7** |          56.3 |          56.6 |
| Polish (pl)     |              49.8 |             52.4 |         **53.2** |          51.5 |          52.1 |
| Czech (cs)      |              56.6 |             60.4 |         **61.8** |          60.2 |          60.0 |
| Hungarian (hu)  |              50.1 |             55.0 |         **56.6** |          53.9 |          53.0 |
| Romanian (ro)   |              57.5 |             61.7 |         **62.7** |          61.7 |          60.8 |
| Bulgarian (bg)  |              55.5 |             61.0 |         **61.8** |          59.4 |          60.2 |
| Greek (el)      |              53.5 |             57.8 |         **59.1** |          56.5 |          57.6 |
| Turkish (tr)    |              50.2 |             57.0 |         **58.9** |          55.0 |          55.4 |
| Serbian (sr)    |              56.4 |             62.1 |         **62.7** |          58.5 |          59.9 |
| Ukrainian (uk)  |              55.4 |             59.9 |         **61.2** |          59.1 |          59.5 |
| Russian (ru)    |              53.7 |             55.9 |         **57.0** |          55.5 |          56.3 |
| Arabic (ar)     |              54.2 |             58.4 |         **61.4** |          59.2 |          59.3 |

Full precision from `result.json` includes pt-en 9B=67.85 / 4b=66.97, sr-en 9B=62.70 / 2b=56.35 and ar-en 9B=61.44.

<a id="43-verdicts-chrf--enxx--vs-gemma-3-4b-q6"></a>

### 4.3 Verdicts (chrF++, en→xx, vs gemma-3-4b-q6)

Translated from `summary.md` lines 61–97. Threshold `CHRF_DELTA = 3`, floor `CHRF_FLOOR = 30`.

**Lite (qwen3.5-2b)** warrants fallback. The baseline leads by > 3 for **15 languages**. Only Spanish and Dutch fall below CHRF_DELTA of 3 with differences of 1.5 / 2.9. We calculated differences from the table.

| Language        | qwen3.5-2b | gemma-q6 | delta |
| --------------- | ---------: | -------: | ----: |
| German (de)     |       52.1 |     57.1 |   5.0 |
| French (fr)     |       59.2 |     63.4 |   4.2 |
| Italian (it)    |       49.5 |     54.4 |   4.9 |
| Portuguese (pt) |       59.8 |     64.3 |   4.5 |
| Polish (pl)     |       36.4 |     45.0 |   8.6 |
| Czech (cs)      |       40.5 |     47.2 |   6.7 |
| Hungarian (hu)  |       35.5 |     41.0 |   5.5 |
| Romanian (ro)   |       46.6 |     55.7 |   9.1 |
| Bulgarian (bg)  |       47.3 |     57.8 |  10.5 |
| Greek (el)      |       38.0 |     47.8 |   9.8 |
| Turkish (tr)    |       36.1 |     48.6 |  12.5 |
| Serbian (sr)    |       24.0 |     44.1 |  20.1 |
| Ukrainian (uk)  |       43.2 |     48.8 |   5.6 |
| Russian (ru)\*  |       46.0 |     49.1 |   3.1 |
| Arabic (ar)     |       39.5 |     47.6 |   8.1 |

All differences are calculated from table values because the summary gives only raw scores. \* Russian (ru) at Δ3.1 is the only borderline case, just above CHRF_DELTA and close to noise (section 6). **Serbian (sr) scores 24.0 on lite, below the floor (30) and effectively unusable** (`summary.md` lines 83–85).

**Standard (qwen3.5-4b)** — translated from `summary.md` lines 87–89

> No fallback needed. No language has a delta > 3 or falls below the floor.

**Pro (qwen3.5-9b)** — `summary.md` lines 91–96 recommend fallback only for **Serbian (sr), 31.6 vs 44.1 (baseline)**, delta 12.5. It stays above the floor (31.6 > 30). This known 9B outlier (script/Cyrillic effect, `languages.ts` lines 16–20) leaves 9B at 31.6 well behind 4B at 45.6.

<a id="5-diskussion--befunde"></a>

## 5 Discussion and findings

From `papers/_evidence/translation.md` section 5, supported by sections 4.1–4.3.

1. **Standard (Qwen3.5-4B) needs no Gemma fallback.** Across 17 languages no Gemma-Q6 advantage exceeds 3 and no score falls below the floor (`summary.md` lines 87–89). The evidence **does not justify** another ~3 GB download for standard.
2. **Lite (Qwen3.5-2B) shows the sharpest drop.** Gemma-Q6 leads by > 3 chrF in 15 of 17 en→xx directions. Gaps grow with linguistic distance and morphology, peaking at sr (Δ20.1), tr (Δ12.5), bg (Δ10.5), el (Δ9.8), ro (Δ9.1), pl (Δ8.6) and ar (Δ8.1). Serbian falls below the floor (24.0). Lite has the strongest case for downloading Gemma-3-4B, particularly for Slavic languages, Cyrillic scripts, Turkish, Arabic and Greek.
3. **Pro (Qwen3.5-9B) leads except in Serbian.** It wins almost every row in both directions. Only sr (31.6) warrants fallback, trailing even the related 4B (45.6). This outlier appears model- and script-specific.
4. **xx→en is consistently sound.** All languages and tiers comfortably clear the floor for comprehension (minimum lite pl-en = 49.8). There is no xx→en verdict block because the rule checks only en→xx. Even lite appears robust at understanding documents. The difficulty lies in _writing_ in the target language.
5. **Gemma Q6 ≈ Q4.** The lite drop appears model-specific and independent of quantization. Examples include en-pl Q4=45.03 / Q6=45.03 (identical), en-de Q4=56.06 / Q6=57.06, en-bg Q4=56.34 / Q6=57.83 and en-sr Q4=42.79 / Q6=44.13. Differences are usually < 1.5 chrF and Q4 sometimes leads slightly (de-en Q4=63.65 / Q6=62.24). The **existing evaluation Q4 model would work nearly as well for fallback**. Q6 offers no decisive tier advantage (`gemma-3-4b-q4/result.json` and `gemma-3-4b-q6/result.json`).

**Product decision.** Only **lite** clearly warrants downloading a fallback (15 languages, sr below floor). **Standard** suffices alone. **Pro** needs help only for Serbian, where correcting the script or using its own 4B would cost less than a second model.

<a id="6-limitationen--threats-to-validity"></a>

## 6 Limitations and threats to validity

From `papers/_evidence/translation.md` section 6 and run metadata.

- **COMET missing entirely.** All decisions rely on coarser chrF++ without a neural score correlated with human ratings. The README/report recommend COMET for the _final_ decision. Scores indicate ranks and sharp drops reliably but cannot establish absolute quality (`summary.md` lines 5 and 97, `report.ts` lines 143–148). **TODO: COMET run needed** (command in section 7).
- **Only 17 of 35 languages tested.** `languages.ts` defines 35. The remaining 18 are ca/da/sv/no/fi/is/et/lt/lv/mk/fa/ur/he/hi/zh/ja/ko/vi. `dataset.json` has numQuestions=3400 = 17 languages × 200 and all 5 `result.json` list exactly the same 17 languages. **No evidence** covers the listed non-EU/Asian languages (zh/ja/ko, hi/fa/ur/he) or Nordic/Baltic languages, where small models might struggle most. **TODO: run remaining 18 languages**.
- **chrF++ differs from sacrebleu at bit level** (simplified tokenization, `chrf.ts`). Comparisons hold within this run but cannot transfer directly to external FLORES leaderboards (`README.md` lines 78–80).
- **`meanMs`/`totalMs` ≠ user latency** (placement=GPU/auto on RTX 5090). CPU figures require `--placement cpu` (`README.md` lines 81–83). **TODO: CPU timing run needed** for latency claims.
- **Anomalous totalMs** for qwen 2b/4b (733/764 ms) likely reflects resume/skip behavior (section 2.4). The chrF scores remain complete (n=100 per direction).
- **Sample 100/1012**, ±1–2 points on the corpus mean. Deltas < ~3 chrF are noise, hence `CHRF_DELTA = 3`. Small differences such as lite ru Δ3.1 are borderline (`languages.ts` lines 90–94, `README.md` lines 75–77).
- **Serbian 9B outlier.** Despite “(Cyrillic script)” in the prompt, 9B scores 31.6 behind 4B=45.6. Verify with COMET whether this reflects quality or a metric artifact (`languages.ts` lines 16–20).
- **Dirty Git state.** The run folder carries `_dirty` (git `04b318d`, branch `main`, dirty). Uncommitted changes prevent exact reproduction as a clean baseline (`env.json`).
- **Mirror gaps.** EU official languages sk/hr/sl/ga/mt are missing from `haoranxu/FLORES-200`, leaving no evidence despite EU relevance. `openlanguagedata/flores_plus` could supply them with an HF token (`README.md` lines 70–74).

<a id="7-reproduzierbarkeit"></a>

## 7 Reproducibility

Commands come from `package.json` scripts and `tests/evals/translation/README.md`.

Download models, build the slice and run the evaluation.

```
pnpm models:translation          # ship-trio (2B/4B/9B) + gemma Q4/Q6 (~16 GB, skips existing files)
pnpm evals:translation:data      # Fetch FLORES-200 slice (~20 s)
pnpm evals:translation           # One subprocess per model, output in report/translation-runs/<stamp>_<sha>/
```

Smoke test before a long run (`README.md` lines 35–39)

```
pnpm evals:translation -- --limit 3 --langs de,tr
```

Resume or refine the sample (`README.md` lines 32–33, 75–77)

```
pnpm evals:translation -- --run-dir <run-dir>     # Skip completed models and resume partial models by segment
pnpm evals:translation:data -- --n 300            # Refine sample (300 vs 100 sentences/direction)
```

Add the pending COMET pass (section 6, `README.md` lines 49–55). The 5090/Blackwell requires Python 3.12 and cu128 Torch.

```
py -3.12 -m venv .venv-comet
.venv-comet\Scripts\pip install torch --index-url https://download.pytorch.org/whl/cu128
.venv-comet\Scripts\pip install -r tests/evals/translation/comet/requirements.txt
.venv-comet\Scripts\python tests/evals/translation/comet/score_comet.py --run-dir <run-dir>
pnpm evals:translation:report -- --run-dir <run-dir>     # Rebuild summary with COMET
```

Underlying tsx entry points (package.json lines 56–57, 78) are `tsx tests/evals/translation/download-flores.ts` (data), `tsx tests/evals/translation/run-pack.ts` (run), `tsx tests/evals/translation/report.ts` (report) and `node scripts/download-models.mjs translation` (models).

Evaluated run directory `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/`.

<a id="referenzen"></a>

## References

Source files for the run and harness

- `papers/_evidence/methodology.md` — shared evaluation methods (hardware, metric conventions)
- `papers/_evidence/translation.md` — domain evidence (all chrF++ scores and decisions in this paper)
- `tests/evals/translation/README.md` — procedure, scoring stages and limitations
- `tests/evals/translation/languages.ts` — language coverage (35 defined), sampling strategy and Serbian prompt
- `tests/evals/translation/report.ts` — constants (CHRF_DELTA/FLOOR, COMET_DELTA/FLOOR) and decision rule
- `tests/evals/translation/chrf.ts` — chrF++ implementation (differs from sacrebleu at bit level)
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/` — `summary.md`, `env.json`, `pack.json`, `dataset.json`, `configs/{qwen3.5-2b,qwen3.5-4b,qwen3.5-9b,gemma-3-4b-q4,gemma-3-4b-q6}/result.json`

External datasets and models (licenses)

- **FLORES-200** (devtest), mirror `haoranxu/FLORES-200` — **CC BY-SA 4.0**, ALMA paper (Xu et al.). Original Meta tarball unavailable, FLORES+ token-gated.
- **Qwen3.5 2B / 4B / 9B** (Q4_K_M shipped tiers) — tested trio (lite / standard / pro), license per Qwen model card.
- **Gemma-3-4B-it** (Q4_K_M + Q6_K) — fallback baseline, Google Gemma terms of use.
- **COMET** `Unbabel/wmt22-comet-da` — recommended neural metric (skipped here), Apache-2.0.
