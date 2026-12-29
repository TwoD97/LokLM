// version manifest , bei release bumpen + asset auf mirror schieben , dann
// push auf main. action baut und deployt.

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

export const currentRelease: Release = {
  version: '0.7.4',
  releasedAt: '2026-10-09',
  assets: [
    {
      platform: 'windows',
      file: 'LokLM-x64.exe',
      sizeBytes: 420366073,
      sha256: 'cdc416d82b7d2425531fb63593c82ee5e623b59b7fba69ddab297ad08744c527',
      available: true,
    },
    {
      platform: 'macos',
      file: 'LokLM-mac.dmg',
      sizeBytes: 5982913,
      sha256: '9f58662afcef1c8828a0fd755085204706aba1c29fe933cd319bde7f9c0440c1',
      available: true,
    },
    {
      platform: 'linux',
      variant: 'run',
      file: 'LokLM-Setup-linux-x64.run',
      sizeBytes: 383233894,
      sha256: '7606a6c6f56e19ed5f1a64c53922a77556de8c71f4b3136379f4997a47e97f31',
      available: true,
    },
    {
      platform: 'linux',
      variant: 'deb',
      file: 'LokLM-Setup-linux-x64.deb',
      sizeBytes: 3431162,
      sha256: '3fff3192dd9bdc3eb3cf55dc160a1916237bdd1d2d2b95440dc70e72aba8e2da',
      available: true,
    },
  ],
}

const BASE_URL =
  (import.meta.env.PUBLIC_INSTALLER_BASE_URL?.replace(/\/$/, '') ?? '') ||
  'https://downloads.loklm.example'

// The published manifest records release identity, even when its host is offline.
// Only configure a replacement base after checking every available file and checksum.
export function isInstallerBaseEnabled(base: string): boolean {
  if (!URL.canParse(base)) return false
  const url = new URL(base)
  const host = url.hostname.replace(/\.$/, '')
  return url.protocol === 'https:' && !url.username && !url.password &&
    !url.search && !url.hash && !host.endsWith('.example') && host !== 's3.ltwodl.com'
}

export const hasInstallers = isInstallerBaseEnabled(BASE_URL) &&
  currentRelease.assets.some((asset) => asset.available)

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
