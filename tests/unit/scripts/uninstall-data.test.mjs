import { describe, expect, it } from 'vitest'
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { spawnSync } from 'node:child_process'

const windows = process.platform === 'win32'
const ext = windows ? 'ps1' : 'sh'
const template = resolve('installer-wizard/src-tauri/src/installer/uninstall.' + ext)
const guard = resolve('scripts/protect-legacy-uninstall.' + ext)
const scriptName = windows ? 'Uninstall LokLM.ps1' : 'uninstall.sh'
const command = windows ? 'powershell.exe' : 'bash'
const flags = windows ? ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File'] : []

// Use the actual templates before the Windows installer injects registry access.
function synthetic(version, run) {
  const root = mkdtempSync(join(tmpdir(), 'loklm-synthetic-'))
  const app = join(root, "LokLM's test")
  const config = join(root, 'config')
  const profile = join(config, 'loklm')
  const script = join(app, scriptName)
  const exe = join(app, windows ? 'LokLM.exe' : 'loklm')
  const data = [join(app, 'data'), join(profile, 'data'), profile]
  const files = data.flatMap((d) => [
    join(d, 'loklm.vault'),
    join(d, 'workspaces', 'ws-1', '.fixture'),
  ])
  const env = {
    ...process.env,
    APPDATA: config,
    USERPROFILE: root,
    HOME: root,
    LOCALAPPDATA: join(root, 'local'),
    XDG_CONFIG_HOME: config,
    XDG_DATA_HOME: join(root, 'share'),
  }
  function invoke(file, args = [], input = '') {
    return spawnSync(command, [...flags, file, ...args], {
      cwd: root,
      env,
      input,
      encoding: 'utf8',
      timeout: 15000,
    })
  }
  try {
    for (const dir of data) mkdirSync(join(dir, 'workspaces', 'ws-1'), { recursive: true })
    for (const file of files) writeFileSync(file, 'fixture')
    writeFileSync(exe, 'synthetic')
    writeFileSync(join(app, 'loklm-tier.json'), JSON.stringify({ installerVersion: version }))
    const body = readFileSync(template, 'utf8').replaceAll('\r\n', '\n')
    expect(body).not.toMatch(/HKCU|reg delete/i)
    writeFileSync(script, body)
    run({ app, script, invoke, files, exe })
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
}

describe.skipIf(!windows && process.platform !== 'linux')('synthetic uninstall', () => {
  it.each(['keep', 'decline', 'erase'])('requires separate typed consent: %s', (choice) => {
    synthetic('0.7.6', ({ script, invoke, files, exe }) => {
      const args = choice === 'keep' ? [] : [windows ? '-DeleteData' : '--delete-data']
      const result = invoke(script, args, choice === 'erase' ? 'DELETE\n' : 'NO\n')
      expect(result.error).toBeUndefined()
      expect(result.status === 0, result.stderr).toBe(choice !== 'decline')
      expect(existsSync(exe)).toBe(choice === 'decline')
      for (const file of files) {
        if (choice === 'erase') expect(existsSync(file)).toBe(false)
        else expect(readFileSync(file, 'utf8')).toBe('fixture')
      }
    })
  })
  it.each(['0.7.4', '0.7.5'])(
    'disables the unsafe %s script without registry access',
    (version) => {
      synthetic(version, ({ app, script, invoke, files, exe }) => {
        writeFileSync(script, windows ? '# unsafe legacy rmdir /s /q' : '# unsafe legacy rm -rf')
        const guarded = invoke(guard, [app])
        expect(guarded.status, guarded.stderr).toBe(0)
        expect(readFileSync(script, 'utf8')).toContain('Uninstall disabled')
        expect(invoke(script).status).not.toBe(0)
        for (const file of [exe, ...files]) expect(existsSync(file)).toBe(true)
      })
    },
  )
})
