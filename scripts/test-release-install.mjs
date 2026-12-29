import { spawn } from 'node:child_process'
import { createReadStream, readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { pipeline } from 'node:stream/promises'

if (process.env.GITHUB_ACTIONS !== 'true' || process.env.RUNNER_ENVIRONMENT !== 'github-hosted')
  throw new Error('Installation writes OS settings. Use a disposable GitHub runner.')

const manifest = JSON.parse(readFileSync('installer-wizard/payload-manifest.json', 'utf8'))
const platform = { win32: 'win', linux: 'linux', darwin: 'mac' }[process.platform]
const bundle = manifest.platforms[platform + '-' + process.arch]
const archives = Object.values(bundle)
const served = new Set()
const server = createServer(async (req, res) => {
  const entry = archives.find((item) => req.url === '/' + item.filename)
  if (!entry || !entry.sizeBytes) return res.writeHead(404).end()
  res.writeHead(200, { 'Content-Length': entry.sizeBytes })
  try {
    await pipeline(createReadStream('release/' + entry.filename), res)
    served.add(entry.filename)
  } catch (error) {
    console.error(error)
    res.destroy()
  }
})
server.listen(0, '127.0.0.1')
await once(server, 'listening')
try {
  const child = spawn(
    'cargo',
    [
      'test',
      '--manifest-path',
      'installer-wizard/src-tauri/Cargo.toml',
      '--locked',
      'install_release_archives',
      '--',
      '--ignored',
      '--nocapture',
    ],
    {
      env: { ...process.env, LOKLM_TEST_PORT: String(server.address().port) },
      stdio: 'inherit',
    },
  )
  const [code] = await once(child, 'exit')
  if (code !== 0 || served.size !== archives.length)
    throw new Error('Installation did not fetch and install every expected archive')
} finally {
  server.close()
}
