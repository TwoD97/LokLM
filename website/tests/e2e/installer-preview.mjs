import { build, preview } from 'astro'

// Only this isolated preview supplies fixture hashes. Never modify production data.
const config = {
  vite: {
    plugins: [{
      name: 'fixture-installer-data',
      enforce: 'pre',
      transform(code, id) {
        if (!id.endsWith('/src/data/releases.ts')) return
        return code.replace('export const hasInstallers', `
          candidate.version = '0.7.5'
          candidate.releasedAt = '2026-12-29'
          for (const asset of candidate.assets) {
            asset.available = true
            asset.sizeBytes = 1024
            asset.sha256 = 'a'.repeat(64)
          }
          export const hasInstallers`)
      },
    }],
  },
  outDir: './.cache/installer-preview',
  server: { host: '127.0.0.1', port: 4322 },
  logLevel: 'error',
}
await build(config)
await preview(config)
