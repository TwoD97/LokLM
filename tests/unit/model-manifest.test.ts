import { describe, it, expect } from 'vitest'
import bundles from '../../installer-wizard/model-manifest.json'
import { MODEL_MANIFEST, getRequiredManifestEntries } from '../../src/main/services/models/manifest'

describe('shared model downloads', () => {
  const entries = [
    ...bundles.common,
    ...Object.values(bundles.tiers)
      .map((tier) => tier.models)
      .flat(),
  ]

  it('pins every URL to a full upstream commit and verifies each file by size and SHA-256', () => {
    for (const entry of entries) {
      expect(entry.url, entry.id).toMatch(
        /^https:\/\/huggingface\.co\/[\w.-]+\/[\w.-]+\/resolve\/[a-f0-9]{40}\/[\w.-]+(?:\?download=true)?$/,
      )
      expect(entry.sha256, entry.id).toMatch(/^[a-f0-9]{64}$/)
      expect(entry.sizeBytes, entry.id).toBeGreaterThan(0)
    }
  })

  it('uses the same download in every tier and in the desktop fallback', () => {
    for (const { filename, sizeBytes, sha256, url } of [...entries, ...MODEL_MANIFEST]) {
      expect(entries.find((file) => file.filename === filename)).toMatchObject({
        filename,
        sizeBytes,
        sha256,
        url,
      })
    }
  })
})

/**
 * The legacy first-launch manifest must never reacquire an LLM: since
 * v0.3.0 the installer wizard owns LLM acquisition (tier bundles), and the
 * one time the legacy path fired with an LLM entry it pulled an obsolete
 * 5 GB Qwen3-8B onto a machine that already had the wizard's Qwen3.5.
 */
describe('legacy MODEL_MANIFEST (first-launch fallback)', () => {
  it('contains no LLM entry — the wizard owns LLM acquisition', () => {
    expect(MODEL_MANIFEST.filter((m) => m.kind === 'llm')).toEqual([])
  })

  it('requires exactly the embedder and the reranker', () => {
    expect(
      getRequiredManifestEntries()
        .map((m) => m.id)
        .sort(),
    ).toEqual(['bge-m3-Q4_K_M', 'bge-reranker-v2-m3-Q4_K_M'])
  })
})
