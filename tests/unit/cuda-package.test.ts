import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { expect, it } from 'vitest'
import { cudaPackageStatus } from '@main/services/llm/cudaPackage'

it.each(['win32', 'linux'] as const)(
  'resolves both installed CUDA modules from the loader on %s',
  (platform) => {
    const resources = mkdtempSync(join(tmpdir(), 'loklm-cuda-'))
    const name = platform === 'win32' ? 'win-x64-cuda' : 'linux-x64-cuda'
    function put(file: string, value = '') {
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, value)
    }
    function packages(root: string) {
      const scope = join(root, 'node_modules/@node-llama-cpp')
      for (const variant of [name, name + '-ext']) {
        put(
          join(scope, variant, 'package.json'),
          JSON.stringify({ version: '3.21.1', main: 'dist/index.js' }),
        )
        put(join(scope, variant, 'dist/index.js'))
      }
      const bins = join(scope, name, 'bins', name)
      put(join(bins, 'llama-addon.node'))
      put(join(bins, '_nlcBuildMetadata.json'))
    }
    try {
      put(
        join(resources, 'app.asar/node_modules/node-llama-cpp/package.json'),
        JSON.stringify({ version: '3.21.1' }),
      )
      expect(cudaPackageStatus(resources, platform)).toBe('missing')
      const legacy = join(resources, 'app.asar.unpacked')
      packages(legacy)
      expect(cudaPackageStatus(resources, platform)).toBe('invalid')
      rmSync(legacy, { recursive: true })
      packages(resources)
      expect(cudaPackageStatus(resources, platform)).toBe('available')
      put(
        join(resources, 'node_modules/@node-llama-cpp', name + '-ext', 'package.json'),
        JSON.stringify({ version: '3.21.0' }),
      )
      expect(cudaPackageStatus(resources, platform)).toBe('invalid')
    } finally {
      rmSync(resources, { recursive: true, force: true })
    }
  },
)
