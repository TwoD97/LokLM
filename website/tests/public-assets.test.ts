import { describe, it, expect } from 'vitest'
import { existsSync, statSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const root = resolve(__dirname, '..')
const inPublic = (...segments: string[]) => resolve(root, 'public', ...segments)

describe('brand files', () => {
  // Everything Base.astro links to: favicon, OG images, mask/app icons.
  const brandFiles = [
    'favicon.svg',
    'brand/mark-color.svg',
    'brand/mark-mono.svg',
    'brand/app-paper.svg',
    'brand/og.png',
    'brand/og.svg',
  ]

  for (const rel of brandFiles) {
    it(`public/${rel} exists`, () => {
      expect(existsSync(inPublic(rel)), `missing public/${rel}`).toBe(true)
    })

    it(`public/${rel} has content`, () => {
      expect(statSync(inPublic(rel)).size, `public/${rel} is empty`).toBeGreaterThan(0)
    })
  }

  it('og.png exceeds 5 KB — anything smaller would be a stub, not a real graphic', () => {
    expect(statSync(inPublic('brand/og.png')).size).toBeGreaterThan(5 * 1024)
  })
})

describe('screenshot set', () => {
  // A 1x1 dummy webp weighs a handful of bytes; real captures are far above this.
  const STUB_CEILING_BYTES = 256

  for (const locale of ['de', 'en']) {
    const gallery = ['chat', 'citation', 'library', 'quiz', 'translation', 'writing', 'transcription']
    for (const shot of [...gallery, ...gallery.map(name => name + '-full'), 'vault', 'settings']) {
      it(`${locale}/${shot} is a real WebP capture`, () => {
        const image = readFileSync(inPublic('screenshots', locale, shot + '.webp'))
        expect(image.toString('ascii', 8, 12)).toBe('WEBP')
        expect(image.length).toBeGreaterThan(STUB_CEILING_BYTES)
      })
    }
  }
})

describe('robots.txt source', () => {
  const robotsPath = inPublic('robots.txt')

  it('is present in public/', () => {
    expect(existsSync(robotsPath)).toBe(true)
  })

  it('references a sitemap', () => {
    expect(readFileSync(robotsPath, 'utf-8').toLowerCase()).toContain('sitemap')
  })
})

describe.runIf(existsSync(resolve(root, 'dist/index.html')))('legacy screenshot URLs', () => {
  for (const name of ['hero-chat', 'step1-import', 'step2-ask', 'step3-verify', 'deepdive-citation',
    'deepdive-vault', 'deepdive-offline', 'feature-quiz', 'feature-translate', 'native-answer', 'native-sources']) {
    it(`serves full-sized WebP bytes for ${name} and @1x`, () => {
      for (const suffix of ['', '@1x']) {
        const image = readFileSync(resolve(root, 'dist/screenshots', name + suffix + '.webp'))
        expect(image.toString('ascii', 8, 12)).toBe('WEBP')
        expect(image.length).toBeGreaterThan(1024)
      }
    })
  }
})
