import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { lstat, readFile, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { releaseFiles, verifyDownload } from './verify-release-downloads.mjs'
import { execFileSync } from 'node:child_process'
import { releasePlatforms, requireBuildResults, requiredSelection } from './release-preflight.mjs'

export const artifactGroups = Object.freeze({
  windows: ['LokLM-x64.exe', 'payload-win-x64.tar.zst', 'cuda-win-x64.tar.zst'],
  linux: [
    'LokLM-Setup-linux-x64.run',
    'LokLM-Setup-linux-x64.deb',
    'payload-linux-x64.tar.zst',
    'cuda-linux-x64.tar.zst',
  ],
  'mac-arm64': ['payload-mac-arm64.tar.zst'],
  'mac-x64': ['payload-mac-x64.tar.zst'],
  macos: ['LokLM-mac.dmg'],
})

async function digest(path) {
  const info = await lstat(path)
  if (!info.isFile() || info.size <= 0)
    throw new Error(`Missing/nonregular/empty artifact: ${path}`)
  if (info.size >= 2 ** 31) throw new Error('GitHub release asset must be under 2 GiB: ' + path)
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(path)) hash.update(chunk)
  return { sha256: hash.digest('hex'), sizeBytes: info.size }
}

export function sidecarDigest(value, filename) {
  const match = value.trim().match(/^([a-fA-F0-9]{64})(?:[ \t]+\*?([^\r\n]+))?$/)
  if (!match || (match[2] && match[2] !== filename))
    throw new Error(`Invalid checksum sidecar: ${filename}`)
  return match[1].toLowerCase()
}

export async function stampGroup(dir, group) {
  const names = artifactGroups[group]
  if (!names) throw new Error('Unknown artifact group')
  for (const filename of names) {
    const { sha256 } = await digest(join(dir, filename))
    // Bare digests are also consumed by the existing wizard manifest writer.
    await writeFile(join(dir, `${filename}.sha256`), `${sha256}\n`)
  }
}

export async function verifyMacArchives(dir) {
  for (const arch of ['arm64', 'x64']) {
    const filename = `payload-mac-${arch}.tar.zst`
    const actual = await digest(join(dir, filename))
    const expected = sidecarDigest(
      await readFile(join(dir, `${filename}.sha256`), 'utf8'),
      filename,
    )
    if (actual.sha256 !== expected) throw new Error(`Mac archive checksum mismatch: ${arch}`)
  }
}

function expectedFiles(platforms) {
  return Object.entries(artifactGroups)
    .filter(([group]) => platforms.includes(group.startsWith('mac-') ? 'macos' : group))
    .flatMap(([, names]) => names)
}

export async function verifyReleaseArtifacts(dir, { version, baseUrl, sourceSha, selection }) {
  const platforms = releasePlatforms(version, selection)
  if (!/^[a-f0-9]{40}$/.test(sourceSha)) throw new Error('Invalid source commit')
  const artifacts = []
  for (const filename of expectedFiles(platforms)) {
    const observed = await digest(join(dir, filename))
    const expected = sidecarDigest(
      await readFile(join(dir, `${filename}.sha256`), 'utf8'),
      filename,
    )
    if (expected !== observed.sha256) throw new Error(`Artifact checksum mismatch: ${filename}`)
    artifacts.push({ filename, ...observed })
  }
  // Validate the exact manifests captured BEFORE each wizard was compiled.
  for (const [name, architectures] of Object.entries({
    windows: ['win-x64'],
    linux: ['linux-x64'],
    macos: ['mac-arm64', 'mac-x64'],
  })) {
    if (!platforms.includes(name)) continue
    const manifest = JSON.parse(await readFile(join(dir, `manifest-${name}.json`), 'utf8'))
    if (manifest.version !== version || manifest.baseUrl !== baseUrl)
      throw new Error(`Wrong baked manifest identity: ${name}`)
    for (const platform of architectures) {
      for (const kind of platform.startsWith('mac-') ? ['payload'] : ['payload', 'cuda']) {
        const baked = manifest.platforms?.[platform]?.[kind]
        const filename = `${kind}-${platform}.tar.zst`
        const actual = artifacts.find((item) => item.filename === filename)
        if (
          baked?.filename !== filename ||
          baked.sha256 !== actual.sha256 ||
          baked.sizeBytes !== actual.sizeBytes
        ) {
          throw new Error(`Baked manifest mismatch: ${platform}/${kind}`)
        }
      }
    }
  }
  return { version, baseUrl, sourceSha, platforms, artifacts }
}

// A failed attempt can leave a tag or draft. Never reuse either.
export async function publishArtifacts(dir, index, run = execFileSync, fetcher = fetch) {
  if (!/^\d+\.\d+\.\d+$/.test(index.version) || !/^[a-f0-9]{40}$/.test(index.sourceSha))
    throw new Error('Invalid release identity')
  const tag = 'v' + index.version
  const platforms = releasePlatforms(index.version, requiredSelection(index.version))
  if (JSON.stringify(index.platforms) !== JSON.stringify(platforms))
    throw new Error('Incorrect release platforms')
  const names = expectedFiles(platforms)
  if (
    index.artifacts.length !== names.length ||
    names.some((name) => !index.artifacts.some((a) => a.filename === name))
  )
    throw new Error('Incomplete release inventory')
  const files = await releaseFiles(dir, index)
  const repo = 'repos/TwoD97/LokLM'
  const existing = run(
    'gh',
    [
      'api',
      '--paginate',
      repo + '/releases',
      '--jq',
      '.[] | select(.tag_name == "' + tag + '") | .id',
    ],
    { encoding: 'utf8' },
  )
  if (existing.trim()) throw new Error('Release already exists')
  // POST creates a new ref atomically. An existing tag fails even at the same SHA.
  run(
    'gh',
    ['api', repo + '/git/refs', '-f', 'ref=refs/tags/' + tag, '-f', 'sha=' + index.sourceSha],
    { stdio: 'inherit' },
  )
  run(
    'gh',
    [
      'release',
      'create',
      tag,
      '--verify-tag',
      '--draft',
      '--title',
      'LokLM ' + tag,
      '--notes-file',
      'docs/releases/' + tag + '.md',
      ...files.map((file) => join(dir, file.filename)),
    ],
    { stdio: 'inherit' },
  )

  // Draft assets are private. Authenticate only the first GitHub API request,
  // never forward credentials to a signed asset URL.
  const api = (...args) => run('gh', ['api', ...args], { encoding: 'utf8' }).trim()
  const id = api(
    '--paginate',
    repo + '/releases',
    '--jq',
    '.[] | select(.draft and .tag_name == "' + tag + '") | .id',
  )
  if (!/^\d+$/.test(id)) throw new Error('Expected a unique draft')
  const endpoint = repo + '/releases/' + id
  function inventory() {
    const draft = JSON.parse(api(endpoint))
    if (draft.draft !== true || draft.tag_name !== tag || draft.assets.length !== files.length)
      throw new Error('Wrong or incomplete draft')
    return files.map((file) => {
      const asset = draft.assets.find((a) => a.name === file.filename)
      if (
        !Number.isSafeInteger(asset?.id) ||
        asset.state !== 'uploaded' ||
        asset.size !== file.sizeBytes ||
        asset.digest !== 'sha256:' + file.sha256
      )
        throw new Error('Missing or mismatched draft asset: ' + file.filename)
      return asset.id
    })
  }
  const ids = inventory()
  for (const [i, file] of files.entries()) {
    const endpointUrl = 'https://api.github.com/' + repo + '/releases/assets/' + ids[i]
    await verifyDownload(endpointUrl, file, (url, options) =>
      fetcher(
        url,
        url === endpointUrl
          ? {
              ...options,
              headers: {
                Accept: 'application/octet-stream',
                Authorization: 'Bearer ' + process.env.GH_TOKEN,
              },
            }
          : options,
      ),
    )
    console.log('Verified draft bytes:', file.filename)
  }
  if (
    api(repo + '/commits/main', '--jq', '.sha') !== index.sourceSha ||
    api(repo + '/git/ref/tags/' + tag, '--jq', '.object.sha') !== index.sourceSha ||
    inventory().some((asset, i) => asset !== ids[i])
  )
    throw new Error('Main, tag or draft changed during verification')
  api('--method', 'PATCH', endpoint, '-F', 'draft=false')
}

async function main() {
  const [command, argument] = process.argv.slice(2)
  const dir = resolve('release')
  if (command === 'stamp') return stampGroup(dir, argument)
  if (command === 'verify' && process.env.GITHUB_ACTIONS === 'true')
    requireBuildResults(
      releasePlatforms(process.env.RELEASE_VERSION, process.env.RELEASE_PLATFORMS),
      JSON.parse(process.env.RELEASE_JOBS),
    )
  const index = await verifyReleaseArtifacts(dir, {
    selection: process.env.RELEASE_PLATFORMS,
    version: process.env.RELEASE_VERSION,
    baseUrl: process.env.LOKLM_PAYLOAD_BASE_URL,
    sourceSha: process.env.GITHUB_SHA,
  })
  const path = join(dir, 'release-index.json')
  const encoded = JSON.stringify(index, null, 2) + '\n'
  if (command === 'publish') {
    if ((await readFile(path, 'utf8')) !== encoded) throw new Error('Verified index changed')
    await publishArtifacts(dir, index)
  } else if (command === 'verify') await writeFile(path, encoded)
  else throw new Error('Expected stamp, verify or publish')
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message)
    process.exitCode = 1
  })
}
