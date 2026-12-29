import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export async function verifyDownload(url, artifact, fetcher = fetch) {
  const signal = AbortSignal.timeout(15 * 60_000)
  let response
  for (let hop = 0; hop <= 8; hop++) {
    response = await fetcher(url, {
      redirect: 'manual',
      signal,
    })
    if (![301, 302, 303, 307, 308].includes(response.status)) break
    await response.body?.cancel()
    const location = response.headers.get('location')
    if (!location) throw new Error('Missing redirect target')
    const next = new URL(location, url)
    if (
      next.protocol !== 'https:' ||
      next.username ||
      next.password ||
      ![
        'github.com',
        'release-assets.githubusercontent.com',
        'objects.githubusercontent.com',
        'github-releases.githubusercontent.com',
      ].includes(next.host)
    )
      throw new Error('Unexpected release redirect host')
    url = next.href
  }
  if (response.status !== 200 || !response.body) {
    await response.body?.cancel()
    throw new Error(`Artifact HTTP failure: ${artifact.filename}`)
  }
  const hash = createHash('sha256')
  let size = 0
  for await (const chunk of response.body) {
    size += chunk.byteLength
    if (size > artifact.sizeBytes)
      throw new Error(`Artifact larger than manifest: ${artifact.filename}`)
    hash.update(chunk)
  }
  if (size !== artifact.sizeBytes || hash.digest('hex') !== artifact.sha256) {
    throw new Error(`Public artifact digest/size mismatch: ${artifact.filename}`)
  }
}

export async function releaseFiles(dir, index) {
  const files = [...index.artifacts]
  for (const filename of [
    'release-index.json',
    ...index.artifacts.map((a) => a.filename + '.sha256'),
  ]) {
    const bytes = await readFile(resolve(dir, filename))
    files.push({
      filename,
      sizeBytes: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    })
  }
  return files
}

async function main() {
  const index = JSON.parse(await readFile('release/release-index.json', 'utf8'))
  const files = await releaseFiles('release', index)
  for (const artifact of files) {
    await verifyDownload(`${index.baseUrl}/${artifact.filename}`, artifact)
    console.log(`Verified public bytes: ${artifact.filename}`)
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message)
    process.exitCode = 1
  })
}
