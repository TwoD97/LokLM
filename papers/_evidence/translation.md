<a id="evidence--domäne-translation-offline-übersetzungs-eval"></a>

# Evidence — offline translation evaluation

Where does performance fall sharply for the shipped models (Qwen3.5 2B/4B/9B, Q4_K_M), and which tiers (lite/standard/pro) warrant downloading a second model (Gemma-3-4B) for fallback? Translation serves as a proxy for LokLM’s ability to answer in the user’s language and understand documents in language X.

All figures come **directly** from the files below without rounding or derivation except explicitly labeled deltas.

---

<a id="1-methodik"></a>

## 1. Methods

- **Dataset.** FLORES-200 **devtest**, mirror `haoranxu/FLORES-200` (ALMA paper, ungated, original Meta tarball unavailable, FLORES+ token-gated). See `tests/evals/translation/README.md` and `tests/evals/translation/languages.ts`.
- **Sample.** Deterministic stride sampling selects 100 of 1012 devtest sentences per direction at identical indices across languages and runs, `DEFAULT_SAMPLE_SIZE = 100`. See `tests/evals/translation/languages.ts` lines 90–103.
- **Directions.** Each language uses `en→xx` (can the model write in language X, as required for LokLM answers?) and `xx→en` (does it understand language X?). See `languages.ts` lines 74–81 and `README.md` lines 11–13.
- **Languages.** Of 35 defined in `languages.ts`, **only 17 were tested** (see caveats).
- **Model execution.** Shipped GGUF (Q4_K_M matching installer tiers), node-llama-cpp, noThink via thought budget (`noThink: true`), default greedy sampling, `contextSize: 4096` and `placement: "auto"` (GPU). See README lines 15–18 and each configuration’s `result.json` header.
- **Serbian prompt.** The explicit “(Cyrillic script)” matches FLORES reference `srp_Cyrl`. Otherwise a small model may write Serbian in Latin script and the metric may score a correct translation as a complete failure. See README lines 84–86 and `languages.ts` lines 16–20 and 57.

<a id="metriken--schwellen-quelle-testsevalstranslationreportts-z-28-35"></a>

### Metrics and thresholds (`tests/evals/translation/report.ts` lines 28–35)

- **chrF++** (custom TypeScript, immediate) measures character n-gram F-score. README rules of thumb are `< 30 broken`, `45+ solid` and differences `meaningful from ~3 points`.
- **COMET** (`Unbabel/wmt22-comet-da`, optional) **did not run**. No configuration contains `comet-scores.json` and the summary confirms the pass is pending. Decisions therefore use chrF++.
- Decision constants (`report.ts`)

| Constant      | Value | Meaning                                                  |
| ------------- | ----: | -------------------------------------------------------- |
| `COMET_DELTA` |  0.03 | Baseline lead required to justify fallback (COMET)       |
| `CHRF_DELTA`  |     3 | Same for chrF++                                          |
| `COMET_FLOOR` |  0.75 | Absolute failure floor independent of comparison (COMET) |
| `CHRF_FLOOR`  |    30 | Same for chrF++                                          |

- **Decision rule.** Compare each shipped tier with the best baseline (Gemma, **Q6 preferred**) for **en→xx**. A baseline lead > delta warrants fallback. A tier score below the floor indicates failure. See `report.ts` lines 9–13 and 214–251.

---

<a id="2-run-metadaten"></a>

## 2. Run metadata

See run directory `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/` (`env.json`, `summary.md`, `pack.json`, `dataset.json`).

- Git `04b318d`, branch `main`, **dirty**. See `env.json`.
- Intel i9-9900K, 16 CPUs, 31.9 GB RAM, win32 10.0.26200, Node v22.15.1. See `env.json`.
- Dataset slice `flores200-slice.json`, generator `haoranxu/FLORES-200`, generatedAt `2026-06-12T19:43:41Z`, **numQuestions 3400** (= 17 languages × 100 × 2 directions), numChunks 17. See `dataset.json`.
- Sample of 100 sentences/direction, noThink, default greedy sampling. See `summary.md` line 4.

<a id="konfigurationen--modelle-quelle-packjson--summarymd-z-9-15"></a>

### Configurations and models (`pack.json` and `summary.md` lines 9–15)

| Label         | Tier     | GGUF file                      | Runtime (summary) | totalMs (result.json) |
| ------------- | -------- | ------------------------------ | ----------------: | --------------------: |
| qwen3.5-2b    | lite     | Qwen3.5-2B-Q4_K_M.gguf         |             0 min |                 733\* |
| qwen3.5-4b    | standard | Qwen3.5-4B-Q4_K_M.gguf         |             0 min |                 764\* |
| qwen3.5-9b    | pro      | Qwen3.5-9B-Q4_K_M.gguf         |            21 min |               1246914 |
| gemma-3-4b-q4 | baseline | gemma-3-4b-it-Q4_K_M.gguf      |            14 min |                822691 |
| gemma-3-4b-q6 | baseline | google_gemma-3-4b-it-Q6_K.gguf |            14 min |                837105 |

\* For identical 3400-segment workloads, qwen3.5-2b/4b `totalMs` (733/764 ms) look implausibly low relative to 9B/Gemma (≈14–21 min), likely a resume/skip artifact of the restarted run. The chrF scores are complete (n=100 per direction). We retain the recorded values with this caveat. See `result.json` fields `totalMs`. Shipped models’ `meanMs` cannot represent end-user latency (placement=GPU, README lines 81–83).

---

<a id="3-ergebnis-tabellen--chrf-exakt"></a>

## 3. Exact chrF++ results

**Bold** marks the best score per row as in the summary. Figures come from each `configs/<label>/result.json`, with matrix layout from `summary.md`. For en→xx use `result.json` keys `en-<code>` and for xx→en use `<code>-en`.

<a id="3a-chrf--enxx-antwort-sprache-des-users-loklm-fall"></a>

### 3a. chrF++ — en→xx (answering in the user’s language in LokLM)

See `summary.md` lines 17–37, cross-checked against `configs/*/result.json`.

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

Full precision examples from `result.json` include en-de 9B=59.74 / 2b=52.13 / 4b=57.84 / q4=56.06 / q6=57.06, en-sr 2b=24.0 / 4b=45.59 / 9B=31.61 / q4=42.79 / q6=44.13 and en-ar 4b=48.69 / 9B=48.72.

<a id="3b-chrf--xxen-verständnis"></a>

### 3b. chrF++ — xx→en (comprehension)

See `summary.md` lines 39–59, cross-checked against `configs/*/result.json`.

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

Where the summary rounds values, `result.json` gives pt-en 9B=67.85 / 4b=66.97, sr-en 9B=62.70 / 2b=56.35 and ar-en 9B=61.44.

---

## 4. Verdicts (chrF++, en→xx, vs gemma-3-4b-q6 baseline)

Translated from `summary.md` lines 61–97. Threshold `CHRF_DELTA = 3`, floor `CHRF_FLOOR = 30`.

<a id="lite-qwen35-2b--fallback-lohnt-sich-baseline--3-vorne-bei-15-sprachen-alle-gelaufenen-außer-cs"></a>

### Lite (qwen3.5-2b) — fallback warranted, baseline leads by > 3 in **15 languages**

The original heading says “all tested languages except cs” (translated). See the conflicting note below.

| Language        | qwen3.5-2b | gemma-q6 (baseline) | delta |
| --------------- | ---------: | ------------------: | ----: |
| German (de)     |       52.1 |                57.1 |   5.0 |
| French (fr)     |       59.2 |                63.4 |   4.2 |
| Italian (it)    |       49.5 |                54.4 |   4.9 |
| Portuguese (pt) |       59.8 |                64.3 |   4.5 |
| Polish (pl)     |       36.4 |                45.0 |   8.6 |
| Czech (cs)\*    |       40.5 |                47.2 |   6.7 |
| Hungarian (hu)  |       35.5 |                41.0 |   5.5 |
| Romanian (ro)   |       46.6 |                55.7 |   9.1 |
| Bulgarian (bg)  |       47.3 |                57.8 |  10.5 |
| Greek (el)      |       38.0 |                47.8 |   9.8 |
| Turkish (tr)    |       36.1 |                48.6 |  12.5 |
| Serbian (sr)    |       24.0 |                44.1 |  20.1 |
| Ukrainian (uk)  |       43.2 |                48.8 |   5.6 |
| Russian (ru)    |       46.0 |                49.1 |   3.1 |
| Arabic (ar)     |       39.5 |                47.6 |   8.1 |

\* The summary lists cs for lite fallback (line 72). We calculated deltas from table values and marked them as derived. **Serbian (sr) scores 24.0 on lite, below the floor (30) and effectively unusable** (`summary.md` lines 83–85).

<a id="standard-qwen35-4b--summarymd-z-87-89-wörtlich"></a>

### Standard (qwen3.5-4b) — translated from `summary.md` lines 87–89

> No fallback needed. No language has a delta > 3 or falls below the floor.

<a id="pro-qwen35-9b--summarymd-z-91-96"></a>

### Pro (qwen3.5-9b) — `summary.md` lines 91–96

Fallback is worthwhile only for **Serbian (sr), 31.6 vs 44.1 (baseline)**. It stays above the floor (31.6 > 30). This known 9B outlier (script/Cyrillic effect, `languages.ts` lines 16–20) leaves 9B at 31.6 well behind 4B at 45.6.

---

<a id="5-kern-befunde"></a>

## 5. Key findings

1. **Standard (Qwen3.5-4B) needs no Gemma fallback.** Across 17 languages no Gemma-Q6 advantage exceeds 3 and no score falls below the floor (`summary.md` lines 87–89). The evidence **does not justify** another ~3 GB download for standard.
2. **Lite (Qwen3.5-2B) shows the sharpest drop.** Gemma-Q6 leads by > 3 chrF in 15 of 17 en→xx directions. Gaps grow with linguistic distance and morphology, peaking at sr (Δ20.1), tr (Δ12.5), bg (Δ10.5), el (Δ9.8), ro (Δ9.1), pl (Δ8.6) and ar (Δ8.1). Serbian falls below the floor (24.0). Lite has the strongest case for downloading Gemma-3-4B, particularly for Slavic languages, Cyrillic scripts, Turkish, Arabic and Greek.
3. **Pro (Qwen3.5-9B) leads except in Serbian.** It wins almost every row in both directions. Only sr (31.6) warrants fallback, trailing even the related 4B (45.6). This outlier appears model- and script-specific.
4. **xx→en is consistently sound.** All languages and tiers comfortably clear the floor for comprehension (minimum lite pl-en = 49.8). There is no xx→en verdict block because the rule checks only en→xx. Even lite appears robust at understanding documents. The difficulty lies in _writing_ in the target language.
5. **Gemma Q6 ≈ Q4.** The lite drop appears model-specific and independent of quantization. Examples include en-pl Q4=45.03 / Q6=45.03 (identical), en-de Q4=56.06 / Q6=57.06, en-bg Q4=56.34 / Q6=57.83 and en-sr Q4=42.79 / Q6=44.13. Differences are usually < 1.5 chrF and Q4 sometimes leads slightly (de-en Q4=63.65 / Q6=62.24). The **existing evaluation Q4 model would work nearly as well for fallback**. Q6 offers no decisive tier advantage (`gemma-3-4b-q4/result.json` and `gemma-3-4b-q6/result.json`).

---

<a id="6-caveats--limitationen"></a>

## 6. Caveats and limitations

- **COMET missing entirely.** All decisions rely on coarser chrF++ without a neural score correlated with human ratings. The README/report recommend COMET for the _final_ decision. Scores indicate ranks and sharp drops reliably but cannot establish absolute quality. See `summary.md` lines 5 and 97 and `report.ts` lines 143–148.
- **Only 17 of 35 languages tested.** `languages.ts` defines 35 (including da/sv/no/fi/is/et/lt/lv/mk/fa/ur/he/hi/zh/ja/ko/vi). However, `dataset.json` has numQuestions=3400 = 17 languages × 200 and all 5 `result.json` list exactly the same 17 languages (de fr it es pt nl pl cs hu ro bg el tr sr uk ru ar). **No evidence covers the remaining non-EU/Asian languages** (zh/ja/ko, some Arabic-script families, hi/fa/ur/he) or Nordic/Baltic languages, where small models might struggle most. State this gap explicitly.
- **chrF++ differs from sacrebleu at bit level** (simplified tokenization, `chrf.ts`). Within-run comparisons hold, but paper figures cannot be compared directly. See `README.md` lines 78–80.
- **`meanMs` ≠ end-user latency** (placement=GPU/auto). This cannot establish CPU latency. See `README.md` lines 81–83.
- **Anomalous totalMs** for qwen 2b/4b (733/764 ms) likely reflects resume/skip behavior (section 2). The chrF scores remain complete (n=100 per direction).
- **Sample 100/1012**, ±1–2 points on the corpus mean. Deltas < ~3 chrF are noise, hence CHRF_DELTA=3. See `languages.ts` lines 90–94 and `README.md` lines 75–77.
- **Serbian 9B outlier.** Despite “(Cyrillic script)” in the prompt, 9B drops to 31.6 (near 2B and behind its own 4B=45.6). Verify with COMET whether this reflects quality or a metric artifact. See `languages.ts` lines 16–20.
- **Mirror gaps.** EU official languages sk/hr/sl/ga/mt are missing from `haoranxu/FLORES-200`, leaving no evidence despite EU relevance. See `README.md` lines 70–74.

---

<a id="quell-dateien-alle-referenzen"></a>

## Source files (all references)

- `tests/evals/translation/README.md`
- `tests/evals/translation/languages.ts`
- `tests/evals/translation/report.ts`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/summary.md`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/dataset.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/env.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/pack.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/configs/qwen3.5-2b/result.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/configs/qwen3.5-4b/result.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/configs/qwen3.5-9b/result.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/configs/gemma-3-4b-q4/result.json`
- `tests/evals/report/translation-runs/2026-06-13T11-05-30_04b318d_dirty/configs/gemma-3-4b-q6/result.json`

We deliberately skipped per-question.jsonl because of its size and because it was unnecessary.
