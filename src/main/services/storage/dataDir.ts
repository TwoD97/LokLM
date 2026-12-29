// New Windows/Linux installs use the profile. A portable vault is copied
// once, after Electron's single-instance lock and before any auth/database I/O.
import { createHash } from 'node:crypto'
import {
  closeSync,
  constants,
  copyFileSync,
  fsyncSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  readSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { basename, dirname, join, posix, win32, relative, isAbsolute, sep } from 'node:path'

export const VAULT_FILENAME = 'loklm.vault'
const receipt = '.loklm-portable-source'

export interface DataDirEnv {
  override?: string | undefined
  isPackaged: boolean
  platform: NodeJS.Platform
  execPath: string
  userDataDir: string
}

export function installDir(execPath: string, platform: NodeJS.Platform = process.platform): string {
  return (platform === 'win32' ? win32 : posix).dirname(execPath)
}

function directory(path: string): boolean {
  const stat = lstatSync(path, { throwIfNoEntry: false })
  if (!stat) return false
  if (!stat.isDirectory() || stat.isSymbolicLink())
    throw new Error('Unsafe data directory: ' + path)
  return true
}

function hashFile(path: string, sync = false): string {
  const fd = openSync(path, sync ? 'r+' : 'r')
  try {
    if (sync) fsyncSync(fd)
    const hash = createHash('sha256')
    const buffer = Buffer.alloc(256 * 1024)
    for (;;) {
      const n = readSync(fd, buffer, 0, buffer.length, null)
      if (!n) return hash.digest('hex')
      hash.update(buffer.subarray(0, n))
    }
  } finally {
    closeSync(fd)
  }
}

// Include paths and empty directories. Reject links and special files rather
// than copying data outside the vault or silently publishing a partial copy.
function snapshot(root: string, destination?: string): string {
  const hash = createHash('sha256')
  function visit(base: string) {
    for (const name of readdirSync(join(root, base)).sort()) {
      const key = join(base, name)
      const file = join(root, key)
      const stat = lstatSync(file)
      if (stat.isDirectory()) {
        hash.update(JSON.stringify(['dir', key]))
        if (destination) mkdirSync(join(destination, key), { mode: 0o700 })
        visit(key)
      } else if (stat.isFile()) {
        const digest = hashFile(file)
        hash.update(JSON.stringify(['file', key, digest]))
        if (destination) {
          const output = join(destination, key)
          copyFileSync(file, output, constants.COPYFILE_EXCL)
          if (hashFile(output, true) !== digest) throw new Error('Backup verification failed')
        }
      } else throw new Error('Unsupported file in the portable data folder')
    }
  }
  visit('')
  return hash.digest('hex')
}

function inside(base: string, path: string): boolean {
  const rel = relative(base, path)
  return !isAbsolute(rel) && rel !== '..' && !rel.startsWith('..' + sep)
}

export function resolveDataDir(env: DataDirEnv): string {
  const override = env.override?.trim()
  if (override) return override
  const profile = env.userDataDir
  if (!env.isPackaged || env.platform === 'darwin') return profile
  const install = installDir(env.execPath, env.platform)
  const journal = join(dirname(install), '.' + basename(install) + '.loklm-update')
  const state = join(journal, 'state')
  if (
    directory(journal) &&
    lstatSync(state, { throwIfNoEntry: false }) &&
    !['committed', 'idle'].includes(readFileSync(state, 'utf8'))
  ) {
    throw new Error('Installation has not finished. Close LokLM and retry setup.')
  }
  const source = join(install, 'data')
  const target = join(profile, 'data')
  if (inside(install, profile) || inside(profile, install))
    throw new Error('Choose an install folder separate from the LokLM profile.')
  mkdirSync(profile, { recursive: true, mode: 0o700 })
  directory(profile)
  // Older builds preferred a profile vault. Never replace that vault or
  // treat its recovery files as a fresh profile.
  const hasSource = directory(source) && readdirSync(source).length > 0
  if (
    [VAULT_FILENAME, VAULT_FILENAME + '.bak'].some((name) =>
      lstatSync(join(profile, name), { throwIfNoEntry: false }),
    )
  )
    return profile

  if (directory(join(profile, 'workspaces'))) {
    if (hasSource) throw new Error('Conflicting workspace folders. Back up both before continuing.')
    return profile
  }
  const hasTarget = directory(target)
  if (!hasSource) return target
  if (hasTarget) {
    const marker = join(target, receipt)
    if (
      !lstatSync(marker, { throwIfNoEntry: false })?.isFile() ||
      readFileSync(marker, 'utf8') !== snapshot(source)
    )
      throw new Error('Two different data folders exist. Back up both before continuing.')
    return target
  }
  const stage = mkdtempSync(join(profile, '.loklm-migration-'))
  try {
    const digest = snapshot(source, stage)
    if (snapshot(stage) !== digest || snapshot(source) !== digest)
      throw new Error('Portable data changed during migration. Close LokLM and retry.')
    writeFileSync(join(stage, receipt), digest, { flag: 'wx', mode: 0o600, flush: true })
    if (directory(target)) throw new Error('Another profile appeared during migration.')
    renameSync(stage, target)
    // Keep the original as a recovery copy, including after interrupted starts.
    return target
  } catch (error) {
    rmSync(stage, { recursive: true, force: true })
    throw error
  }
}
