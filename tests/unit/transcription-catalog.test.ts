import { describe, it, expect } from 'vitest'
import { WHISPER_MODELS, modelEntry } from '@main/services/transcription/modelCatalog'
import bundles from '../../installer-wizard/model-manifest.json'

describe('whisper model catalog', () => {
  it('uses the installer pin for the bundled model', () => {
    const { file, bytes, sha256, url } = WHISPER_MODELS.base
    expect(bundles.common.find((entry) => entry.role === 'whisper')).toMatchObject({
      filename: file,
      sizeBytes: bytes,
      sha256,
      url,
    })
  })
  it('marks base as bundled and the rest as downloadable', () => {
    expect(WHISPER_MODELS.base.bundled).toBe(true)
    expect(WHISPER_MODELS.tiny.bundled).toBe(false)
    expect(WHISPER_MODELS.small.bundled).toBe(false)
    expect(WHISPER_MODELS.medium.bundled).toBe(false)
  })
  it('every entry has a non-empty file, https url, 64-hex sha256 and positive bytes', () => {
    for (const id of ['tiny', 'base', 'small', 'medium'] as const) {
      const e = modelEntry(id)
      expect(e.file.length).toBeGreaterThan(0)
      expect(e.url).toMatch(
        /^https:\/\/huggingface\.co\/ggerganov\/whisper\.cpp\/resolve\/[a-f0-9]{40}\//,
      )
      expect(e.sha256).toMatch(/^[a-f0-9]{64}$/)
      expect(e.bytes).toBeGreaterThan(0)
    }
  })
})
