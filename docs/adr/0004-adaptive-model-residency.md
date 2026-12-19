<a id="adr-0004--adaptive-modell-residency-usage-lernen--kostenbewusstes-caching-cpugpuvram"></a>

# ADR-0004 — Adaptive model residency: learning from usage and cost-aware caching (CPU/GPU/VRAM)

**Status:** proposed
**Date:** 2026-06-13
**Owner:** Denys
**Related work:** Runtime/model lifecycle, AP-9 `runtime.conversationSwitch`, [ADR-0002](0002-envelope-encryption-aes-gcm.md) (vault encrypting the usage journal), [ADR-0003](0003-query-routing-und-summary-index.md) (shares the single LLM worker whose residency this policy controls)
**Implementation (planned, new unless indicated):**
[src/main/services/placement/ResidencyCoordinator.ts](../../src/main/services/placement/ResidencyCoordinator.ts),
[src/main/services/placement/ManagedModel.ts](../../src/main/services/placement/ManagedModel.ts),
[src/main/services/placement/UsageJournal.ts](../../src/main/services/placement/UsageJournal.ts),
[src/main/services/placement/DemandModel.ts](../../src/main/services/placement/DemandModel.ts),
[src/main/services/placement/PlacementPolicy.ts](../../src/main/services/placement/PlacementPolicy.ts),
[src/main/services/placement/SpeculativePreloader.ts](../../src/main/services/placement/SpeculativePreloader.ts) (Phase 4),
[src/main/services/embeddings/ResourcePlanner.ts](../../src/main/services/embeddings/ResourcePlanner.ts) (**extend** with live budget),
[src/main/services/workers/ModelsWorkerClient.ts](../../src/main/services/workers/ModelsWorkerClient.ts) (**existing** — first policy-driven use of `llmUnload`/`embedderUnload`/`rerankerUnload`),
[src/main/services/concurrency/ModelLoadLock.ts](../../src/main/services/concurrency/ModelLoadLock.ts) (**existing** — serializes reconciliation),
[src/shared/settings.ts](../../src/shared/settings.ts) (**extend** with `placement` policy block replacing AP-9 placeholder `runtime.conversationSwitch`),
[src/main/db/migrations/00NN_usage_events.sql](../../src/main/db/migrations/00NN_usage_events.sql) (**new**)

## Context

LokLM hosts **five runtimes** with distinct loading and device profiles:

| Model                      | Runtime                         | Current device selection                                      | Footprint source                   |
| -------------------------- | ------------------------------- | ------------------------------------------------------------- | ---------------------------------- |
| LLM (Qwen3.5 2B/4B/9B)     | node-llama-cpp, shared worker   | `LLAMA_GPU` at init, otherwise auto, CPU fallback without GPU | `ggufWeightBytes` + KV (`planLlm`) |
| Embedder (BGE-M3)          | node-llama-cpp, shared worker   | `planAux` at load time                                        | `ggufWeightBytes` + 0.3 GB         |
| Reranker (BGE-v2-M3)       | node-llama-cpp, shared worker   | `planAux` at load time                                        | `ggufWeightBytes` + 0.3 GB         |
| Translator (MADLAD-400-3B) | CTranslate2 sidecar (.exe)      | Choose `-cuda` vs CPU binary at spawn                         | Manifest                           |
| Transcription (Whisper)    | Dedicated utilityProcess worker | Binary/build                                                  | Manifest                           |

**Current placement is static.** [`ResourcePlanner`](../../src/main/services/embeddings/ResourcePlanner.ts) chooses placement **once at load time** (`planAux`/`planLlm`) and never revisits it. The embedder and reranker deliberately stay warm **forever** after first load because GGUF reloads take seconds. Only `LlamaService` has idle eviction (default 30 min, `LOKLM_LLM_IDLE_MS`). There is **no usage signal** tracking when users invoke QA, Translation, Writing, Quiz or Transcription. `runtime.conversationSwitch: 'unload' | 'keep'` ([settings.ts:69](../../src/shared/settings.ts#L69)) marks an AP-9 companion ticket for wiring up the model lifecycle. This ADR specifies that lifecycle.

**Goal:** Learn _what_ to load, _when_ and _where_ from actual usage and priorities within the VRAM/RAM budget already computed by `ResourcePlanner`.

<a id="warum-der-kern-kein-multi-armed-bandit-ist"></a>

### Why a multi-armed bandit is unsuitable at the core

“One arm per model, pull to load” sounds appealing. Rejecting that framing is this ADR's central design decision and determines what we build:

1. **Demand is observable regardless of placement (full feedback).** We see users open translation whether warm or cold. Bandit feedback covers only the pulled arm, discarding this information. Learning directly from usage gives strictly more data.
2. **The decision selects a set.** Which models fit together in VRAM is a knapsack/caching problem. Maximizing over _one_ arm cannot solve it.
3. **Reward has structure.** _Avoided latency_ equals saved cold load plus GPU speedup × expected uses. Measured quantities let us calculate it without pulling an arm to observe a scalar reward.

This is **cost-aware caching with demand prediction**. A bandit fits only as a thin upper layer for the _one_ decision with real bandit feedback, **speculative preloading**. Loading incurs a real cost and only acting reveals the benefit. The counterfactual remains unobserved.

<a id="per-maschine-per-user--und-wo-es-zählt"></a>

### Per machine and user — where it matters

The policy is **inherently local**. It reads _this_ machine's live budget (`ResourcePlanner` probes the actual card) and _this_ user's vault journal. Nothing is global or shared. Two same-tier installations with 8 GB and 32 GB VRAM should behave very differently.

The development machine (RTX 5090, 32 GB) fits **everything simultaneously**. The policy loads everything and never evicts. **This is correct by design.** With ample VRAM, admitting every candidate maximizes value. The policy scales with hardware.

On **constrained** targets with **6 / 8 / 12 GB VRAM** or CPU only, models compete for resources. **Cold-load stalls** dominate costs, which already motivates keeping the embedder/reranker warm. Three consequences shape the design:

- Minimize perceived cold-load stalls within the VRAM budget. This is a **caching** objective.
- Develop and evaluate **under constrained budgets**. To reproduce contention on _any_ card (including the 5090), `LOKLM_VRAM_CAP_GB` / `placement.simulateVramCapGB` artificially caps usable VRAM at e.g. 6/8/12 GB. `ResourcePlanner` assumes only that much is available. Without the cap, hardware masks the problem.
- Measure what end users experience. The 32 GB machine is exceptional.

## Decision

<a id="schichtenarchitektur"></a>

### Layered architecture

```
L5  SpeculativePreloader   ── bounded contextual bandit, idle only (phase 4, flag-gated)
L4  ResidencyManager       ── Reconciler: diff(current, target) → load/unload via ModelLoadLock
L3  PlacementPolicy        ── cost-aware caching (GDSF), pure, returns ResidencyPlan
L2  DemandModel            ── full-feedback online predictor (Recency·Frequency·Markov·ToD)
L1  UsageJournal           ── append-only event log encrypted in the vault
L0  ManagedModel + ResourcePlanner(Live-Budget)   ── uniform handle and budget foundation
```

`ResidencyCoordinator` owns L1–L4 and exclusively handles loading/unloading. L0 provides the foundation (mostly existing).

<a id="l0--managedmodel-einheitliches-handle"></a>

### L0 — `ManagedModel`: uniform handle

Each runtime provides an adapter. The coordinator handles all five uniformly without knowledge of node-llama-cpp or the CT2 sidecar.

```ts
export type Device = 'gpu' | 'cpu'

// One adapter per runtime: LlamaService, EmbeddingService, RerankerService,
// TranslationService, TranscriptionService. The coordinator only ever sees this.
export interface ManagedModel {
  readonly id: string // 'llm', 'embedder', 'reranker', 'translator', 'whisper'
  readonly devices: readonly Device[] // placements the runtime can actually serve
  /** Resident footprint on a device, in bytes. Reuses ResourcePlanner math
   *  (ggufWeightBytes + KV for worker models; manifest size for sidecar/whisper). */
  footprintBytes(device: Device): number
  residentOn(): Device | null // null = cold
  load(device: Device): Promise<void>
  unload(): Promise<void>
  /** Refcount lease. A held lease pins the model resident (the reconciler
   *  never unloads a leased model) and bumps lastUsed. The returned disposer
   *  releases it. Every inference call wraps itself in acquire()/release(). */
  acquire(): () => void
}
```

Switching devices costs time. The translator requires killing one binary and spawning the other. Worker models require unloading and reloading. The adapter encapsulates this while `loadCost` (below) exposes actual costs to discourage oscillation.

<a id="l1--usagejournal-das-signal-das-heute-fehlt"></a>

### L1 — `UsageJournal`: the missing signal

Each feature invocation emits an event to an append-only log that feeds all learning.

```ts
export interface UsageEvent {
  modelId: string
  t: number // epoch ms (caller supplies it, Date.now() is fine on the hot path)
  sessionId: string // for per-session Markov sequences
  device: Device | null // execution device (for speedup measurement)
  loadWasCold: boolean // did this invocation require loading? (stall metric)
  loadMs?: number // measured cold load time → feeds ModelStats.loadCost
  serviceMs?: number // inference duration → feeds ModelStats.speedup
}
```

**Privacy is mandatory.** Usage constitutes behavioral data. The journal lives **encrypted in the existing vault** ([ADR-0002], new table `usage_events`), **never** leaves the machine (offline principle), and users can **delete it entirely** in Settings. No network path touches this table.

<a id="l2--demandmodel-full-feedback-prädiktor-kein-bandit"></a>

### L2 — `DemandModel`: full-feedback predictor (no bandit)

Updates synchronously on the main thread for _every_ event (decayed counts, no ML inference cost). Estimates each model's probability of near-term use.

```ts
export interface DemandSignal {
  modelId: string
  demand: number // P(used within horizon H), [0,1]
  expectedUses: number // expected invocations within H
}

export interface DemandModel {
  observe(ev: UsageEvent): void
  scoreAll(nowMs: number): DemandSignal[]
}
```

Combine four interpretable signals with weights:

- **Recency** — Exponential decay since last invocation (half-life `RECENCY_HALFLIFE`).
- **Frequency** — EWMA of invocation rate (calls/hour).
- **Markov(prev → m)** — First-order transition probability over the session's feature sequence. For example, QA almost always follows indexing and Translation often follows Writing. This is a classic Markov prefetcher at feature granularity.
- **ToD prior** — Time-of-day bucket (some use Translation mornings and Quiz evenings).

Decayed counting delivers the requested usage learning cheaply, interpretably and robustly at cold start (see risks), without a heavy model or bandit.

<a id="l3--placementpolicy-kostenbewusstes-caching-die-eigentliche-entscheidung"></a>

### L3 — `PlacementPolicy`: cost-aware caching (the decision)

Pure function of inputs (like `ResourcePlanner.plan*()`, no hidden state, allowing reevaluation after each load). Returns **target** residency and device assignments.

```ts
export type Priority = 'pinned' | 'active' | 'normal' | 'background'

export interface ModelStats {
  // measured, persisted in `model_stats`
  loadCostMs: Record<Device, number> // EWMA of cold load wall time
  serviceMs: Record<Device, number> // EWMA of inference duration per call
}

export interface ResidencyPlan {
  target: Map<string, Device> // desired device, absent = evict (unload when cold)
  reason: Map<string, string> // human-readable, like ResourcePlanner.reason
}

export function planResidency(inp: {
  models: ManagedModel[]
  demand: DemandSignal[]
  stats: ModelStats[]
  priority: Map<string, Priority>
  budget: LiveBudget // ResourcePlanner extension: usableVram/Ram − committed
  current: Map<string, Device | null>
}): ResidencyPlan
```

**Value function.** For model `m` on device `d`:

```
benefit(m, d) = loadCostMs(m, d)                          // cold load stall saved on next use
              + speedupValueMs(m, d) · expectedUses(m)    // latency saved per use (GPU vs CPU)

   where speedupValueMs(m, gpu) = max(0, serviceMs(m, cpu) − serviceMs(m, gpu))
         speedupValueMs(m, cpu) = 0

value(m, d)   = priorityWeight(m) · demand(m) · benefit(m, d)
densityVram(m) = value(m, gpu) / footprintGB(m, gpu)      // value per GB, the core of GDSF
```

**Algorithm (based on GreedyDual-Size-Frequency):**

1. **Hard locks first.** `active` (leased, active inference) must stay on the current device throughout inference. `pinned` (user) stays resident, preferably on GPU. Reserve its footprint upfront.
2. **Fill GPU.** Sort remaining candidates by descending `densityVram` and admit while `footprintGB(m, gpu)` fits remaining VRAM.
3. **CPU tier.** Models missing GPU placement with positive `value(m, cpu)` stay or load on CPU while RAM (`usableRam`) permits.
4. **Eviction.** Unlocked models without space are absent from `target`. Unload **once cold**, never under lease.

**Hysteresis against thrashing.** Resident models receive a retention bonus. Loading is already _paid for_ and evicting then reloading wastes `2 × loadCost`. Require eviction threshold `EVICT_HYSTERESIS × admission threshold` **and** minimum retention `MIN_RESIDENCY_MS`. This applies GreedyDual aging to prevent oscillation between closely competing models.

### L4 — `ResidencyManager`: reconciler

Apply the `current → target` diff through the **existing** [`ModelLoadLock`](../../src/main/services/concurrency/ModelLoadLock.ts). Loads remain serialized because three simultaneous native initializations crash constrained machines. Invariants:

- **Never unload a leased model.** Lease reference count > 0 ⇒ pin. Generalizes LLM idle eviction across runtimes.
- **Active requests always win (admission).** If a request needs a cold model with VRAM full, the reconciler synchronously evicts the coldest/lowest-density model in the caller's path _before_ loading.
- **Device move = unload + reload** (or kill and respawn sidecar). High costs favor staying on the same device.
- **No increase in concurrent inference.** Residency differs from inference. The shared worker cannot handle _parallel_ inference (0xC0000005, see [ModelsWorkerClient.ts:99-108](../../src/main/services/workers/ModelsWorkerClient.ts#L99-L108)). Only simultaneous _residency_ increases. Forward passes remain serialized.

<a id="l5--speculativepreloader-hier-und-nur-hier-ein-bandit"></a>

### L5 — `SpeculativePreloader`: a bandit only here

One decision provides genuine bandit feedback. Should signal S trigger preloading model X _before_ a request? Loading costs are real. Only acting reveals whether the model saw use before eviction and saved a stall.

- **Contextual bandit** (LinUCB or Thompson). Context combines demand signals, time of day and last feature. Reward equals `+stall time saved` on hit, `−wasted load cost` on miss before eviction.
- **Bounded:** Requires (a) free VRAM > candidate footprint **and** (b) no inference in the last `IDLE_BEFORE_SPECULATE_MS`. Never displaces a useful model.
- **Off by default** on constrained systems. L3 caching provides deterministic benefits. Introduce the bandit only if evaluation reveals unused VRAM.

<a id="integration-in-vorhandenen-code"></a>

### Integration with existing code

- **`ResourcePlanner` → live budget.** Keep `plan*()` helpers pure. A new `LiveBudget` deducts resident footprints from the free pool without repeated probes, turning one-time advice into a live pool. The class header anticipates this (“callers can rerun a plan after a model loads”).
- **`ModelsWorkerClient`.** Existing `llmUnload`/`embedderUnload`/`rerankerUnload` ([lines 224–258](../../src/main/services/workers/ModelsWorkerClient.ts#L224)) become policy-driven beyond shutdown. The only possible new worker operation is an optional `planner.commit(residencySet)` for live budgeting.
- **`settings.ts`.** A new `placement` block replaces placeholder `runtime.conversationSwitch`:

  ```ts
  placement: {
    mode: 'adaptive' | 'manual' // manual = current static behavior (default until phase 2 passes)
    vramHeadroomFraction: number // passed through to ResourcePlanner
    enableSpeculative: boolean // L5, default false
    pins: Record<string, 'gpu' | 'cpu'> // user pins → Priority 'pinned'
    simulateVramCapGB: number | null // Dev/Eval: clamp usable VRAM (LOKLM_VRAM_CAP_GB override) so the
    // contended path is reproducible on a big card; null = real hardware
  }
  ```

  Existing `embedder.placement`/`reranker.placement: 'auto'|'cpu'|'gpu'` remain **hard constraints**. Manual choices win as in `planAux` today. `adaptive` only fills entries set to `auto`.

<a id="schlüsselparameter"></a>

### Key parameters

| Parameter                                 | Default              | Rationale                                                                                                       |
| ----------------------------------------- | -------------------- | --------------------------------------------------------------------------------------------------------------- |
| `RECENCY_HALFLIFE`                        | 30 min               | Mirrors LLM idle eviction. A feature unused for 30 min is cold.                                                 |
| `HORIZON_H`                               | 15 min               | Window for `expectedUses`, long enough for a work session while avoiding stale demand.                          |
| Markov order                              | 1                    | Previous→next suffices for feature sequences. Higher orders need more data than a single-user journal provides. |
| `EVICT_HYSTERESIS`                        | 1.5×                 | Higher eviction than admission threshold prevents oscillation between close competitors.                        |
| `MIN_RESIDENCY_MS`                        | 60 s                 | Minimum retention after loading regardless of score.                                                            |
| `COLD_TTL`                                | 30 min               | Idle floor generalizing `LOKLM_LLM_IDLE_MS` across runtimes.                                                    |
| VRAM headroom                             | 10% + platform floor | Unchanged from `ResourcePlanner` to protect DWM/browser GPU resources.                                          |
| `LOKLM_VRAM_CAP_GB` / `simulateVramCapGB` | unset                | Artificial VRAM cap (development/evaluation) reproduces contention on large cards. Unset uses actual hardware.  |
| `IDLE_BEFORE_SPECULATE_MS`                | 20 s                 | L5 requires genuine idle time.                                                                                  |
| Replan debounce                           | 250 ms               | Coalesces event bursts into one planning run.                                                                   |

<a id="trigger"></a>

### Triggers

Debounced replanning follows **usage events** (demand changes), **VRAM pressure** (make room for loads), **idle ticks** (decay allows cold eviction and L5), **settings changes** (pins/placement/tier) and **resource changes** (GPU appears/disappears, large RAM swings).

<a id="adopt--reject--prior-art-aus-produktion"></a>

## Adopt / reject — production precedents

| Pattern                                                                                                    | Source                                          | Verdict                            | Rationale (LokLM constraint)                                                                                                               |
| ---------------------------------------------------------------------------------------------------------- | ----------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Cost-aware caching with size, frequency and aging (GreedyDual-Size-Frequency)                              | Cao/Irani, Young (classical cache theory)       | **adopt**                          | Direct match for varying footprints and cold-load miss costs with frequency weighting. `densityVram` = value/GB is GDSF's core formula.    |
| TTL idle eviction (`keep_alive`), on-demand load and `num_gpu` offload                                     | Ollama (production, already our fallback)       | **adopt**                          | `COLD_TTL` uses Ollama's `keep_alive` as a floor. `DemandModel` generalizes its _flat_ `keep_alive` to _learned_ per-model TTLs.           |
| Explicit model cache with priorities and rate limiter (`--model-control-mode=explicit`, instance priority) | NVIDIA Triton                                   | **adopt**                          | Priority + LRU caching. Our `Priority` levels and density eviction extend Triton's priority cache with demand learning.                    |
| Partial offload / `n_gpu_layers` (split across CPU/GPU)                                                    | llama.cpp                                       | **adapt**                          | Defines device granularity. Keep v1 _binary_ (gpu/cpu) to bound search space. Consider fractional offload later (Open Questions).          |
| Markov next-access prediction                                                                              | Hardware/software prefetchers (Joseph/Grunwald) | **adopt**                          | The `Markov(prev→m)` term. Feature sequences correlate strongly (Index→QA, Write→Translate).                                               |
| Belady-MIN (offline optimum)                                                                               | Cache theory                                    | **adopt (evaluation oracle only)** | Future knowledge rules it out as a policy but yields the stall-rate _lower bound_ for recorded traces. Replay measures against this bound. |
| Contextual bandits (LinUCB, Thompson)                                                                      | Recommendation/prefetch systems                 | **adopt (L5 only)**                | Fits speculative preloading with unobserved counterfactuals. Excluded from the core.                                                       |
| Single-model serving with continuous batching / PagedAttention for _placement_                             | vLLM / TGI                                      | **reject**                         | Optimizes _one_ model's throughput. Cross-model residency differs. `planLlm` already budgets KV.                                           |
| Bandit at the core (“one arm per model, pull to load”)                                                     | —                                               | **reject**                         | Discards full demand feedback, treats a combinatorial set as one pull and structured rewards as opaque. The first mistake costs most.      |
| End-to-end reinforcement learning (policy network over loads)                                              | —                                               | **reject**                         | Insufficient single-user data, poor interpretability. GDSF already computes reward in _closed form_, eliminating exploration.              |

**Explicit choice:** Ollama/Triton evict by _flat_ TTL or _pure_ LRU. **We choose GDSF** because size and cost vary considerably (2 GB embedder vs 9 GB LLM, seconds vs subsecond loads). Flat LRU/TTL ignores these decisive differences.

<a id="evaluation-eval-säule"></a>

## Evaluation (evaluation track)

**Measure with constrained budgets** (6/8/12 GB via `LOKLM_VRAM_CAP_GB` and CPU only). The 32 GB development system otherwise admits everything without eviction. Capping VRAM reproduces contention on the 5090 without needing a smaller card.

- **Offline replay harness** as primary fixture. Replay a recorded `usage_events` trace across (a) current static keep-warm, (b) flat LRU, (c) our GDSF policy and (d) **Belady-MIN oracle** (lower bound). Score the gap (c)→(d).
- **Metrics:** Cold-load stall rate (fraction of calls hitting cold models), p50/p95 time to first use, GPU seconds utilized, thrashing rate (loads/hour), waste from eviction followed by reload within T.
- **Flagged A/B** like `routing: false` from [ADR-0003]. `placement.mode: 'manual'` exactly reproduces current behavior as control.

<a id="hardening--risiken-vor-bau-zu-adressieren"></a>

## Hardening and risks (address before implementation)

- **Thrashing under tight VRAM** → Hysteresis, `MIN_RESIDENCY_MS` and a thrash-rate evaluation gate (merge only if ≤ baseline).
- **Cold start (no history)** → Seed `DemandModel` and `ModelStats` with static priors matching current behavior. Until data arrives the policy falls back gracefully to manual placement and keeping models warm, avoiding day-one regressions.
- **Sidecar device moves** (kill and respawn) → Measure costs in `loadCostMs`. The value function discourages pointless moves.
- **Privacy** → `usage_events` encrypted in the vault, never transmitted, deletable in Settings. Audit in security review.
- **Concurrency** → Increased residency must never cause _parallel_ inference on the shared worker (0xC0000005). Reconciliation preserves inference serialization.
- **Complexity and audit scope** → Phased rollout behind flags (below). Each phase is useful and safe independently.

## Consequences

**Benefits**

- Real usage determines what loads when and where, replacing static load-time guesses as requested.
- **Per-machine adaptation:** One binary scales from 6 GB laptops to 32 GB workstations without tier exceptions. The same value function keeps everything warm with ample VRAM and selects by value under pressure.
- On constrained systems cold-load stalls approach the Belady lower bound. Scarce VRAM goes to models with highest value/GB.
- The `runtime.conversationSwitch` AP-9 placeholder and dormant `*Unload` operations finally have a driver.
- `ResourcePlanner` becomes a live budget, useful independently of this policy.
- Manual mode preserves current behavior as fallback and evaluation control.

**Costs**

- **Benefits are invisible on the development machine.** At 32 GB, admitting everything without eviction is intentional. Reviews/evaluations must set the `LOKLM_VRAM_CAP_GB` cap or use constrained hardware to avoid testing only the degenerate case.
- **New encrypted behavioral table** → Privacy review, auditing, migration and deletion UI.
- **More hot-path components** (lease, reconcile, replan) increase testing and audit scope. Leases must reliably prevent unloading during inference.
- **L5 explores** and can preload the wrong model temporarily, so it is bounded, idle-only and disabled by default.

## Open Questions

- **Fractional offload** (`n_gpu_layers` as a continuous device axis) expands the search space. Evaluate after binary v1.
- **Speculative preload default** — Off until replay demonstrates unused VRAM (A/B against L3 alone).
- **Cross-session demand** — Is a persistent time-of-day/weekday prior worthwhile or does session Markov suffice? Use actual journal data after phase 1.
- **Runtime tier switching** — Currently fixed at install. Adaptive policy makes switching profiles at runtime useful, warranting a separate ADR.

<a id="rollout-jede-phase-allein-nützlich-flag-gated"></a>

## Rollout (each phase independently useful and flag-gated)

0. **Foundation** — `ManagedModel` adapters, leases, idle eviction across runtimes and `ResourcePlanner` live budget. No learning or behavior change.
1. **Observation** — `UsageJournal` and `model_stats` (measured loadCost/speedup/footprint) plus replay harness. Logging alone preserves behavior and supplies phase 2 evaluation data.
2. **Policy** — `DemandModel` + `PlacementPolicy` + `ResidencyManager` behind `placement.mode`. Replay A/B under constrained profiles against manual baseline.
3. **Priority/pinning** — Settings UI for pins and priority.
4. **Speculation** — `SpeculativePreloader`, idle-only, bounded, off by default.
