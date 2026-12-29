import { once } from 'node:events'
import { createReadStream } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { pipeline } from 'node:stream/promises'
import { verifyDownload, releaseFiles } from './verify-release-downloads.mjs'

const index = JSON.parse(await readFile('release/release-index.json', 'utf8'))
const files = await releaseFiles('release', index)
const prefix = '/TwoD97/LokLM/releases/download/v' + index.version + '/'
const server = createServer(async (req, res) => {
  const file = files.find((item) => req.url === prefix + item.filename)
  if (!file) return res.writeHead(404).end()
  res.writeHead(200, { 'Content-Length': file.sizeBytes })
  try {
    await pipeline(createReadStream('release/' + file.filename), res)
  } catch (error) {
    res.destroy(error)
  }
})
server.listen(0, '127.0.0.1')
await once(server, 'listening')
try {
  for (const file of files) {
    const path = new URL(index.baseUrl + '/' + file.filename).pathname
    await verifyDownload('http://127.0.0.1:' + server.address().port + path, file)
    console.log(file.filename, file.sizeBytes, file.sha256)
  }
} finally {
  server.close()
}
