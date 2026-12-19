// One-shot report builder: reads three sweep run directories and writes a
// consolidated cross-model comparison markdown to
// tests/evals/report/3-model-comparison-<stamp>.md. Manual companion to the
// per-run summary.md the sweep itself writes — but cross-run, not per-run.
// Re-run when more sweeps land and adjust the `runs` array.

import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'

const ROOT = 'tests/evals/report/runs'

const runs = [
  { model: 'Qwen3-8B (Q4_K_M, 5.0 GB)',         dir: '2026-05-20T19-46-39_45bf322_dirty', short: 'Qwen3-8B' },
  { model: 'Granite-3.3-8B (Q4_K_M, 4.9 GB)',   dir: '2026-05-20T20-49-53_45bf322_dirty', short: 'Granite' },
  { model: 'Mistral-Nemo-12B (Q4_K_M, 7.5 GB)', dir: '2026-05-20T21-04-46_45bf322_dirty', short: 'Mistral-Nemo' },
]

const TOP_CONFIGS = ['grid_k3_rr0', 'grid_k5_rr0', 'grid_k2_rr5']

const resultCache = new Map()
function readResult(runDir, cfg) {
  const key = `${runDir}::${cfg}`
  if (resultCache.has(key)) return resultCache.get(key)
  const p = join(ROOT, runDir, 'configs', cfg, 'result.json')
  const value = existsSync(p) ? JSON.parse(readFileSync(p, 'utf-8')) : null
  resultCache.set(key, value)
  return value
}

const dataset = JSON.parse(readFileSync(join(ROOT, runs[0].dir, 'dataset.json'), 'utf-8'))
const env = JSON.parse(readFileSync(join(ROOT, runs[0].dir, 'env.json'), 'utf-8'))

const L = []
L.push('# 3-Model Comparison — Qwen3-8B vs Granite-3.3-8B vs Mistral-Nemo-12B')
L.push('')
L.push(`Evaluation sweep run on ${env.startedAt.slice(0, 10)} on ${env.hardware.cpuModel} + RTX 5090 (32 GB VRAM).`)
L.push(`Dataset: ${dataset.path}`)
L.push(`Dataset-hash: ${dataset.sha256}, ${dataset.numQuestions} questions, ${dataset.numChunks} chunks.`)
L.push('Each model ran its top 3 configurations with 30 questions each and Nemotron 3 Nano 30B-A3B pinned as the deterministic judge.')
L.push('Composite = 2·judge + recall@5 − 0.5·TTFT_sec.')
L.push('')

L.push('## Setup')
L.push('')
L.push('| Slot | Model | Backend | Footprint (Q4_K_M) |')
L.push('| --- | --- | --- | --- |')
L.push('| Under-test #1 | Qwen3-8B Instruct | GPU (CUDA) | ~5 GB VRAM + ~6 GB RSS |')
L.push('| Under-test #2 | IBM Granite 3.3-8B Instruct | GPU (CUDA) | ~5 GB VRAM + ~5.7 GB RSS |')
L.push('| Under-test #3 | Mistral-Nemo-Instruct-2407 (12B) | GPU (CUDA) | ~7.5 GB VRAM + ~8.2 GB RSS |')
L.push('| Embedder | bge-m3 | **CPU** (mirrors prod default) | ~440 MB |')
L.push('| Reranker | bge-reranker-v2-m3 | GPU (auto) | ~440 MB VRAM |')
L.push('| Judge | Nemotron 3 Nano 30B-A3B | GPU (CUDA) , loaded in pass-2 only | ~18 GB VRAM |')
L.push('')

L.push('## Cross-Model Cell Comparison')
L.push('')
L.push('Three configurations × three models, all with the same judge. Each cell shows **judge score** / TTFT p50 in ms.')
L.push('')
L.push('| Config | Qwen3-8B | Granite-3.3-8B | Mistral-Nemo-12B |')
L.push('| --- | --- | --- | --- |')
for (const cfg of TOP_CONFIGS) {
  const cells = [cfg]
  for (const r of runs) {
    const res = readResult(r.dir, cfg)
    if (!res || !res.judgeAvg) {
      cells.push('—')
    } else {
      cells.push(`**${res.judgeAvg.score.toFixed(3)}** / ${res.phased.ttft.p50.toFixed(0)} ms`)
    }
  }
  L.push('| ' + cells.join(' | ') + ' |')
}
L.push('')

L.push('## Composite Score Ranking Across All Cells')
L.push('')
L.push('Higher is better. Composite = 2·judge + recall@5 − 0.5·TTFT_sec.')
L.push('')
L.push('| Rank | Model | Config | Composite | recall@5 | judge | corr | ground | help | TTFT p50 |')
L.push('| -: | --- | --- | -: | -: | -: | -: | -: | -: | -: |')
const all = []
for (const r of runs) {
  for (const cfg of TOP_CONFIGS) {
    const res = readResult(r.dir, cfg)
    if (!res || !res.judgeAvg) continue
    all.push({ ...res, _short: r.short })
  }
}
all.sort((a, b) => b.composite - a.composite)
for (let i = 0; i < all.length; i++) {
  const r = all[i]
  const j = r.judgeAvg
  L.push(
    `| ${i + 1} | ${r._short} | ${r.config} | ${r.composite.toFixed(3)} | ${r.recallAt5.toFixed(3)} | ${j.score.toFixed(3)} | ${j.correctness.toFixed(2)} | ${j.groundedness.toFixed(2)} | ${j.helpfulness.toFixed(2)} | ${r.phased.ttft.p50.toFixed(0)} ms |`,
  )
}
L.push('')

L.push('## Per-Phase Latency, Mean ms')
L.push('')
L.push('| Model | Config | qEmb (CPU) | retrieve | rerank (GPU) | promptAssemble | prefill (GPU) | fullResp p50 |')
L.push('| --- | --- | -: | -: | -: | -: | -: | -: |')
for (const r of runs) {
  for (const cfg of TOP_CONFIGS) {
    const res = readResult(r.dir, cfg)
    if (!res) continue
    const p = res.phased.perPhase
    L.push(
      `| ${r.short} | ${cfg} | ${p.queryEmbed.mean.toFixed(0)} | ${p.retrieve.mean.toFixed(1)} | ${p.rerank.mean.toFixed(0)} | ${p.promptAssemble.mean.toFixed(2)} | ${p.prefill.mean.toFixed(0)} | ${res.phased.fullResponse.p50.toFixed(0)} |`,
    )
  }
}
L.push('')

L.push('## Findings')
L.push('')
L.push('1. **Qwen3-8B wins across all three configurations.** Its judge score leads Granite by 0.010–0.014 and Mistral-Nemo by 0.007–0.033. The margin is small but consistent.')
L.push('2. **The larger model scores lower.** Mistral-Nemo-12B is 50% larger than Qwen3-8B but trails the incumbent 8B model. At k=2_rr5 in particular, Mistral-Nemo drops to 0.889 (vs. Qwen 0.922).')
L.push('3. **Granite is more robust.** Its three configurations fall within a 0.005 range (0.909 / 0.913 / 0.911). Qwen3-8B and Mistral-Nemo vary more. The gap reflects high Qwen peaks more than low Granite scores.')
L.push('4. **GPU TTFT varies little**, ranging from 606–693 ms across all models and configurations. On CPU both embedding (qEmb ~500 ms on CPU today) and LLM prefill would vary much more.')
L.push('5. **RAM use tracks model size.** Granite uses 5.7 GB, Qwen 6.0 GB and Mistral-Nemo 8.2 GB. Only Mistral-Nemo poses a concern on end-user systems with 16 GB of RAM.')
L.push('6. **Reranking results are mixed.** In the 12-configuration Qwen sweep, most configurations with reranking performed worse than those without. At k=2, rr=5 measurably helps prevent recall collapse. At k=3+ it tends to hurt. The well-sorted cosine pool may explain this. Production uses noisier BM25+dense fusion.')
L.push('')

L.push('## Production Recommendations')
L.push('')
L.push('| Setting | Current | Recommendation | Rationale |')
L.push('| --- | --- | --- | --- |')
L.push('| `QAService.DEFAULT_TOP_K` | ~~8~~ → 3 | **Implemented** | k=3 maximizes quality for all 3 models and a smaller prompt improves TTFT |')
L.push('| Default LLM | auto-picks XL on 32 GB | **Keep Qwen3-8B (full)** | XL adds no quality gain and costs 18 GB to load with ~60 s production TTFT |')
L.push('| `recommendedProfile()` | XL for ≥32 GB RAM | **Default to full, XL by opt-in only** | The sweep shows 8B suffices for this corpus size |')
L.push('| Rerank default | opt-in via UI | **Keep opt-in** (cpuOptimized disables it) | Evidence is mixed. Reranking likely helps with the noisier production fusion pool |')
L.push('| Bundle Mistral-Nemo / Granite | — | **Do not add** | Both trail Qwen3-8B and offer too little benefit for a ~5 GB extra download |')
L.push('')

L.push('## Caveats')
L.push('')
L.push('- **n=30 questions per configuration.** Margins (~0.01-0.03) barely exceed statistical noise. Repeat close rankings with n=100 before making final decisions.')
L.push('- **The evaluation bypasses the production RAG pipeline.** It skips BM25+dense fusion, multi-query expansion, heuristics (title boost / short chunk penalty / recency), document diversification, whole-document fallback, neighbor expansion, database I/O and worker IPC.')
L.push('  This report measures the isolated embedder, reranker and LLM on prepared chunks. The ~60 s production TTFT needs separate debugging (most likely automatic XL selection, cold loading and multi-query).')
L.push('- **Mostly German dataset.** The stronger German performance attributed to Mistral-Nemo in market research does not show up here. Nemotron may struggle to judge German nuances, or the dataset may be too small to reveal the difference.')
L.push('- **Reranker untested on CPU.** Reranking takes ~80-160 ms on target GPU hardware. On CPU it would cost 1-2 s, making the quality gain even harder to justify. Keep rerank=off for CPU-only users.')
L.push('')

L.push('## Source Runs')
L.push('')
for (const r of runs) {
  L.push(`- ${r.model} → \`tests/evals/report/runs/${r.dir}/\` (see \`ranking.md\` + \`configs/<name>/result.json\`)`)
}
L.push('')

const outPath = 'tests/evals/report/3-model-comparison-2026-05-20.md'
writeFileSync(outPath, L.join('\n'), 'utf-8')
console.log(`wrote ${outPath}`)
