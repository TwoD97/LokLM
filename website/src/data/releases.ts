export type Platform = 'windows' | 'macos' | 'linux'

// Per platform optional , disambiguates assets when more than one is
// shipped ( Linux : 'run' for the makeself self-extractor , 'deb' for
// Debian/Ubuntu ). Used as a stable key for i18n button labels.
export type AssetVariant = 'run' | 'deb'

export interface ReleaseAsset {
  platform: Platform
  variant?: AssetVariant
  file: string
  sizeBytes: number
  sha256: string
  available: boolean
}

export interface Release {
  version: string
  releasedAt: string
  assets: ReleaseAsset[]
}

const candidate: Release = {
  version: '0.7.5',
  releasedAt: '2026-12-29',
  assets: [
    {
      platform: 'windows',
      file: 'LokLM-x64.exe',
      sizeBytes: 420466312,
      sha256: '5ca85422c1acbb3a73d9925799c4cfb9a0c76298320d5f851fccc1217b22a34a',
      available: true,
    },
    {
      platform: 'macos',
      file: 'LokLM-mac.dmg',
      sizeBytes: 0,
      sha256: '',
      available: false,
    },
    {
      platform: 'linux',
      variant: 'run',
      file: 'LokLM-Setup-linux-x64.run',
      sizeBytes: 383223315,
      sha256: 'c478d89f61b9691a8eff3a055affcb9f7a05f9ba9ea7fb826f37a22b213fbd8d',
      available: true,
    },
    {
      platform: 'linux',
      variant: 'deb',
      file: 'LokLM-Setup-linux-x64.deb',
      sizeBytes: 3511128,
      sha256: 'a4eea9e3f22a082b923433536325cfdec432bac743328e55ac3acf09858b48fd',
      available: true,
    },
  ],
}

export function platformsFor(version: string): readonly Platform[] {
  return version === '0.7.5' ? ['windows', 'linux'] : ['windows', 'macos', 'linux']
}

export function selectedAssets(release: Release): ReleaseAsset[] {
  const platforms = platformsFor(release.version)
  return release.assets.filter(asset => platforms.includes(asset.platform))
}

export function completeRelease(release: Release): boolean {
  const files = new Map<string, Platform>([
    ['LokLM-x64.exe', 'windows'],
    ['LokLM-Setup-linux-x64.run', 'linux'],
    ['LokLM-Setup-linux-x64.deb', 'linux'],
  ])
  if (platformsFor(release.version).includes('macos')) files.set('LokLM-mac.dmg', 'macos')
  const assets = selectedAssets(release)
  return Boolean(release.releasedAt) && assets.length === files.size &&
    assets.every(asset => files.get(asset.file) === asset.platform && files.delete(asset.file) &&
      asset.available && Number.isSafeInteger(asset.sizeBytes) && asset.sizeBytes > 0 &&
      asset.sizeBytes < 2 ** 31 && /^[a-f0-9]{64}$/.test(asset.sha256))
}

// Only switch the public release identity and download links together.
export const hasInstallers = completeRelease(candidate)
export const availablePlatforms = platformsFor(candidate.version)
const assets = selectedAssets(candidate)
export const currentRelease: Release = hasInstallers ? { ...candidate, assets } : {
  version: '0.7.4',
  releasedAt: '2026-10-09',
  assets: assets.map(asset => ({...asset, sizeBytes: 0, sha256: '', available: false})),
}

const BASE_URL = 'https://github.com/TwoD97/LokLM/releases/download'

export function downloadUrl(asset: ReleaseAsset, version = currentRelease.version): string {
  return `${BASE_URL}/v${version}/${asset.file}`
}

export function checksumUrl(asset: ReleaseAsset, version = currentRelease.version): string {
  return `${BASE_URL}/v${version}/${asset.file}.sha256`
}

export function formatSize(bytes: number): string {
  if (bytes <= 0) return '—'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let n = bytes
  let i = 0
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024
    i++
  }
  return `${n.toFixed(n >= 10 || i === 0 ? 0 : 1)} ${units[i]}`
}

export function getAsset(platform: Platform): ReleaseAsset | undefined {
  return currentRelease.assets.find((a) => a.platform === platform)
}

// Plural sibling of getAsset() — used when a platform has multiple
// variants ( Linux : .run + .deb ). Preserves manifest order so callers
// can render buttons in a stable sequence.
export function getAssets(platform: Platform): ReleaseAsset[] {
  return currentRelease.assets.filter((a) => a.platform === platform)
}
