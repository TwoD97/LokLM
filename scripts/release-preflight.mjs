import { appendFile, readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export function requiredSelection(version) {
  return version === '0.7.5' ? 'windows-linux' : 'all'
}

export function releasePlatforms(version, selection = 'all') {
  const expected = requiredSelection(version)
  if (selection !== expected)
    throw new Error(
      'Partial or incorrect platform selection. Expected ' + expected + ' for ' + version,
    )
  return selection === 'all' ? ['windows', 'linux', 'macos'] : ['windows', 'linux']
}

export function requireBuildResults(platforms, jobs) {
  for (const job of [
    'preflight',
    'checks',
    'build-windows',
    'build-linux',
    'build-mac-payload',
    'build-macos',
  ]) {
    const expected =
      job.startsWith('build-mac') && !platforms.includes('macos') ? 'skipped' : 'success'
    if (jobs[job]?.result !== expected) throw new Error(job + ' must be ' + expected)
  }
}

// Releases use stable SemVer only. Reject shell metacharacters, path segments,
// prereleases and mismatched tags before any build or remote write occurs.
export function releaseVersion({ eventName, ref, requestedVersion, packageVersion, platforms }) {
  const version =
    eventName === 'push'
      ? ref?.startsWith('refs/tags/v')
        ? ref.slice('refs/tags/v'.length)
        : ''
      : eventName === 'workflow_dispatch'
        ? requestedVersion
        : ''
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version ?? '')) {
    throw new Error('Release requires a stable X.Y.Z version/tag')
  }
  if (version !== packageVersion) throw new Error('Release version must equal package.json version')
  releasePlatforms(version, platforms)
  return version
}

export function publicReleaseBase(base, version) {
  const url = new URL(base)
  if (url.protocol !== 'https:' || url.username || url.password || url.search || url.hash) {
    throw new Error(
      'Public installer base must be an HTTPS URL without credentials, query or fragment',
    )
  }
  return `${url.href.replace(/\/$/, '')}/v${version}`
}

async function main() {
  if (!process.env.RELEASE_PLATFORMS) throw new Error('Choose release platforms explicitly')
  const pkg = JSON.parse(await readFile('package.json', 'utf8'))
  const version = releaseVersion({
    eventName: process.env.GITHUB_EVENT_NAME,
    ref: process.env.GITHUB_REF,
    requestedVersion: process.env.RELEASE_VERSION,
    platforms: process.env.RELEASE_PLATFORMS,
    packageVersion: pkg.version,
  })
  const base = publicReleaseBase('https://github.com/TwoD97/LokLM/releases/download', version)
  const config = JSON.parse(await readFile('installer-wizard/src-tauri/tauri.conf.json', 'utf8'))
  if (config.version !== '../../package.json')
    throw new Error('Wizard must inherit the app version')
  if (!process.env.GITHUB_OUTPUT) throw new Error('Missing GITHUB_OUTPUT')
  await appendFile(process.env.GITHUB_OUTPUT, `version=${version}\n`)
  if (process.env.GITHUB_ENV)
    await appendFile(process.env.GITHUB_ENV, `LOKLM_PAYLOAD_BASE_URL=${base}\n`)
  console.log(`Validated v${version} for ${process.env.RELEASE_PLATFORMS}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message)
    process.exitCode = 1
  })
}
