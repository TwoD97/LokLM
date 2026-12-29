import process from 'node:process'
import { build, preview } from 'astro'

// Exercise the restored download UI without changing the site under test or
// contacting a mirror. The reserved .test hostname is only used in hrefs.
process.env.PUBLIC_INSTALLER_BASE_URL = 'https://mirror.test/installers'
const config = {
  outDir: './.cache/installer-preview',
  server: { host: '127.0.0.1', port: 4322 },
  logLevel: 'error',
}
await build(config)
await preview(config)
