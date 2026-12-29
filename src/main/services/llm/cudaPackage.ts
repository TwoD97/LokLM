import { existsSync, readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'

// Resolve from the packaged loader, not the current directory or a developer
// checkout. This works without a GPU, a CUDA toolkit or a driver.
export function cudaPackageStatus(
  resources = process.resourcesPath,
  platform = process.platform,
): 'missing' | 'invalid' | 'available' {
  if (!resources || (platform !== 'win32' && platform !== 'linux')) return 'missing'
  const variant = (platform === 'win32' ? 'win' : 'linux') + '-x64-cuda'
  const scope = join('node_modules', '@node-llama-cpp')
  const packages = join(resources, scope)
  const legacy = join(resources, 'app.asar.unpacked', scope)
  if ([variant, variant + '-ext'].some((name) => existsSync(join(legacy, name)))) return 'invalid'
  if (!existsSync(join(packages, variant))) return 'missing'
  const loader = join(resources, 'app.asar', 'node_modules', 'node-llama-cpp')
  try {
    const lookup = createRequire(join(loader, 'dist/bindings/utils/compileLLamaCpp.js'))
    const version = (path: string) =>
      JSON.parse(readFileSync(join(path, 'package.json'), 'utf8')).version
    const expected = version(loader)
    if (!expected) return 'invalid'
    for (const name of [variant, variant + '-ext']) {
      const pkg = join(packages, name)
      if (
        resolve(lookup.resolve('@node-llama-cpp/' + name)) !== join(pkg, 'dist/index.js') ||
        version(pkg) !== expected
      )
        return 'invalid'
    }
    const bin = join(packages, variant, 'bins', variant)
    return ['llama-addon.node', '_nlcBuildMetadata.json'].every((name) =>
      existsSync(join(bin, name)),
    )
      ? 'available'
      : 'invalid'
  } catch {
    return 'invalid'
  }
}
