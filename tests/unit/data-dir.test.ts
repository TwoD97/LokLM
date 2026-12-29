import { afterEach, describe, expect, it, vi } from 'vitest'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import * as fs from 'node:fs'
import { resolveDataDir, type DataDirEnv } from '@main/services/storage/dataDir'

vi.mock('node:fs', async (original) => ({ ...(await original<typeof import('node:fs')>()) }))

const roots: string[] = []
function setup() {
  const root = fs.mkdtempSync(join(tmpdir(), 'loklm-portable-'))
  roots.push(root)
  const install = join(root, 'app')
  const profile = join(root, 'profile')
  const source = join(install, 'data')
  const target = join(profile, 'data')
  const env: DataDirEnv = {
    platform: process.platform === 'win32' ? 'win32' : 'linux',
    isPackaged: true,
    execPath: join(install, 'app'),
    userDataDir: profile,
  }
  fs.mkdirSync(install)
  fs.mkdirSync(profile)
  function seed() {
    fs.mkdirSync(join(source, 'workspaces', 'ws-1'), { recursive: true })
    fs.writeFileSync(join(source, 'loklm.vault'), 'vault')
    fs.writeFileSync(join(source, 'workspaces', 'ws-1', '.fixture'), 'secret')
  }
  return { root, install, profile, source, target, env, seed }
}

afterEach(() => {
  vi.restoreAllMocks()
  for (const root of roots.splice(0)) fs.rmSync(root, { recursive: true, force: true })
})

describe('vault location and migration', () => {
  it('uses the profile outside the installation and honors explicit overrides', () => {
    const { env, source, target, profile } = setup()
    expect(resolveDataDir(env)).toBe(target)
    expect(fs.existsSync(source)).toBe(false)
    expect(resolveDataDir({ ...env, override: '   ' })).toBe(target)
    expect(resolveDataDir({ ...env, override: ' custom ' })).toBe('custom')
    expect(resolveDataDir({ ...env, platform: 'darwin' })).toBe(profile)
    expect(resolveDataDir({ ...env, isPackaged: false })).toBe(profile)
  })
  it.each(['loklm.vault', 'loklm.vault.bak'])('keeps an existing fallback %s', (file) => {
    const { env, profile } = setup()
    fs.writeFileSync(join(profile, file), 'fallback')
    expect(resolveDataDir(env)).toBe(profile)
  })
  it('verifies complete copies including hidden files and never replays over newer data', () => {
    const { env, source, target, seed } = setup()
    seed()
    expect(resolveDataDir(env)).toBe(target)
    expect(fs.readFileSync(join(target, 'workspaces', 'ws-1', '.fixture'), 'utf8')).toBe('secret')
    fs.writeFileSync(join(target, 'loklm.vault'), 'newer')
    expect(resolveDataDir(env)).toBe(target)
    expect(fs.readFileSync(join(target, 'loklm.vault'), 'utf8')).toBe('newer')
    expect(fs.readFileSync(join(source, 'loklm.vault'), 'utf8')).toBe('vault')
    fs.writeFileSync(join(source, 'loklm.vault'), 'different')
    expect(() => resolveDataDir(env)).toThrow(/different/)
  })
  it('will not start during an interrupted update', () => {
    const { env, root, seed, target } = setup()
    seed()
    const journal = join(root, '.app.loklm-update')
    fs.mkdirSync(journal)
    for (const state of ['prepared', 'switching', 'active']) {
      fs.writeFileSync(join(journal, 'state'), state)
      expect(() => resolveDataDir(env)).toThrow(/retry setup/)
      expect(fs.existsSync(target)).toBe(false)
    }
    fs.writeFileSync(join(journal, 'state'), 'committed')
    expect(resolveDataDir(env)).toBe(target)
  })
  it('does not open an interrupted staging copy', () => {
    const { env, target, profile, seed } = setup()
    seed()
    fs.mkdirSync(join(profile, '.loklm-migration-incomplete'))
    expect(resolveDataDir(env)).toBe(target)
    expect(fs.readFileSync(join(target, 'loklm.vault'), 'utf8')).toBe('vault')
  })
  it('fails closed on an unrelated destination or a link', () => {
    const { env, root, target, source, seed } = setup()
    seed()
    fs.mkdirSync(target)
    expect(() => resolveDataDir(env)).toThrow(/different/)
    fs.rmdirSync(target)
    fs.symlinkSync(root, join(source, 'alias'), 'junction')
    expect(() => resolveDataDir(env)).toThrow()
    expect(fs.existsSync(target)).toBe(false)
  })
  it.each(['full', 'corrupt', 'changed'])('does not publish an invalid copy (%s)', (fault) => {
    const { env, target, source, seed } = setup()
    seed()
    const original = fs.copyFileSync
    vi.spyOn(fs, 'copyFileSync').mockImplementationOnce((src, dst, flags) => {
      if (fault === 'full') throw Object.assign(new Error('disk full'), { code: 'ENOSPC' })
      original(src, dst, flags)
      fs.writeFileSync(fault === 'corrupt' ? dst : src, 'changed')
    })
    expect(() => resolveDataDir(env)).toThrow()
    expect(fs.existsSync(target)).toBe(false)
    expect(fs.existsSync(join(source, 'loklm.vault'))).toBe(true)
    expect(resolveDataDir(env)).toBe(target)
  })
})
