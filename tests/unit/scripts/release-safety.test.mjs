import { afterEach, describe, expect, it, vi } from 'vitest'
import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createHash } from 'node:crypto'
import {
  releasePlatforms,
  requireBuildResults,
  releaseVersion,
  publicReleaseBase,
} from '../../../scripts/release-preflight.mjs'
import {
  artifactGroups,
  stampGroup,
  verifyReleaseArtifacts,
  sidecarDigest,
  publishArtifacts,
  verifyMacArchives,
} from '../../../scripts/release-artifacts.mjs'
import {
  requireMacArchitectures,
  verifyMacApp,
  isActiveMacAddon,
} from '../../../scripts/verify-mac-architecture.mjs'
import { releaseFiles, verifyDownload } from '../../../scripts/verify-release-downloads.mjs'
import { writePayloadManifest } from '../../../scripts/write-payload-manifest.mjs'
import { probe, verdictForProbe } from '../../../scripts/verify-manifests.mjs'

const dirs = []
afterEach(async () => {
  for (const dir of dirs.splice(0)) await rm(dir, { recursive: true, force: true })
})
async function temp() {
  const dir = await mkdtemp(join(tmpdir(), 'loklm-release-'))
  dirs.push(dir)
  return dir
}
const identity = {
  version: '0.7.1',
  baseUrl: 'https://downloads.example/v0.7.1',
  sourceSha: 'a'.repeat(40),
}
async function releaseFixture(options = identity) {
  const dir = await temp()
  for (const [group, names] of Object.entries(artifactGroups)) {
    for (const name of names) await writeFile(join(dir, name), `fixture ${name}`)
    await stampGroup(dir, group)
  }
  for (const name of ['windows', 'linux', 'macos']) {
    await writePayloadManifest({
      releaseDir: dir,
      outFile: join(dir, `manifest-${name}.json`),
      ...options,
    })
  }
  await writeFile(
    join(dir, 'release-index.json'),
    JSON.stringify(await verifyReleaseArtifacts(dir, options)),
  )
  return dir
}

describe('versioned release platforms', () => {
  const pc = {
    ...identity,
    version: '0.7.5',
    baseUrl: 'https://downloads.example/v0.7.5',
    selection: 'windows-linux',
  }
  const full = {
    ...identity,
    version: '0.7.6',
    baseUrl: 'https://downloads.example/v0.7.6',
    selection: 'all',
  }

  it('only allows the approved set, including both Mac architectures in the next release', async () => {
    expect(() => releasePlatforms(pc.version, 'all')).toThrow()
    expect(() => releasePlatforms(pc.version)).toThrow()
    expect(() => releasePlatforms(full.version, 'windows-linux')).toThrow()
    for (const options of [pc, full]) {
      const dir = await releaseFixture(options)
      const mac = options === full
      if (!mac) {
        for (const file of [
          'manifest-macos.json',
          'LokLM-mac.dmg',
          'payload-mac-x64.tar.zst',
          'payload-mac-arm64.tar.zst',
        ])
          await rm(join(dir, file))
      }
      const index = await verifyReleaseArtifacts(dir, options)
      expect(index.platforms).toEqual(mac ? ['windows', 'linux', 'macos'] : ['windows', 'linux'])
      expect(await releaseFiles(dir, index)).toHaveLength(mac ? 21 : 15)
      const run = vi.fn()
      await expect(
        publishArtifacts(dir, { ...index, platforms: ['windows'] }, run),
      ).rejects.toThrow()
      await expect(
        publishArtifacts(dir, { ...index, artifacts: index.artifacts.slice(1) }, run),
      ).rejects.toThrow()
      expect(run).not.toHaveBeenCalled()
      await rm(join(dir, mac ? 'payload-mac-arm64.tar.zst' : 'cuda-linux-x64.tar.zst'))
      await expect(verifyReleaseArtifacts(dir, options)).rejects.toThrow()
    }
  })

  it('requires successful jobs and only accepts the planned skips', () => {
    const platforms = releasePlatforms(pc.version, pc.selection)
    const jobs = Object.fromEntries(
      [
        'preflight',
        'checks',
        'build-windows',
        'build-linux',
        'build-mac-payload',
        'build-macos',
      ].map((job) => [job, { result: job.startsWith('build-mac') ? 'skipped' : 'success' }]),
    )
    requireBuildResults(platforms, jobs)
    expect(() =>
      requireBuildResults(releasePlatforms(full.version, full.selection), jobs),
    ).toThrow()
    for (const job of Object.keys(jobs)) {
      for (const result of [
        'failure',
        'cancelled',
        job.startsWith('build-mac') ? 'success' : 'skipped',
      ])
        expect(() => requireBuildResults(platforms, { ...jobs, [job]: { result } })).toThrow()
    }
  })
})

describe('release preflight', () => {
  const config = { eventName: 'push', ref: 'refs/tags/v0.7.1', packageVersion: '0.7.1' }
  it('matches the tag and dispatch to package metadata', () => {
    expect(releaseVersion(config)).toBe('0.7.1')
    expect(
      releaseVersion({ ...config, eventName: 'workflow_dispatch', requestedVersion: '0.7.1' }),
    ).toBe('0.7.1')
  })
  it.each(['0.7.0', '0.7.1-rc.1', '01.7.1', '0.7.1/../x', '0.7.1\nother=x', '0.7.1; echo x'])(
    'rejects mismatched or unsafe version %j',
    (version) => {
      expect(() => releaseVersion({ ...config, ref: `refs/tags/v${version}` })).toThrow()
    },
  )
  it('rejects branch pushes and partial releases', () => {
    expect(() => releaseVersion({ ...config, ref: 'refs/heads/main' })).toThrow()
    expect(() => releaseVersion({ ...config, platforms: 'windows' })).toThrow(/Partial/)
  })
  it('validates HTTPS public URLs without credential/query leakage', () => {
    expect(publicReleaseBase('https://downloads.example/installers/', '0.7.1')).toBe(
      'https://downloads.example/installers/v0.7.1',
    )
    for (const base of [
      'http://x.test',
      'https://user:password@x.test',
      'https://x.test?token=secret',
      'https://x.test/#fragment',
    ]) {
      expect(() => publicReleaseBase(base, '0.7.1')).toThrow()
    }
  })
})

describe('complete immutable release artifacts', () => {
  it('requires both unchanged Mac archives before a universal wizard can be built', async () => {
    const dir = await releaseFixture()
    await expect(verifyMacArchives(dir)).resolves.toBeUndefined()
    await writeFile(join(dir, 'payload-mac-x64.tar.zst'), 'changed architecture payload')
    await expect(verifyMacArchives(dir)).rejects.toThrow(/checksum/)
    await rm(join(dir, 'payload-mac-x64.tar.zst'))
    await expect(verifyMacArchives(dir)).rejects.toThrow()
  })
  it('verifies every artifact and the exact manifests baked into each wizard', async () => {
    const dir = await releaseFixture()
    const index = await verifyReleaseArtifacts(dir, identity)
    expect(index.artifacts).toHaveLength(10)
    expect(new Set(index.artifacts.map((a) => a.filename)).size).toBe(10)
    expect(index).toMatchObject(identity)
  })
  it('fails if one platform is missing or an artifact changes after stamping', async () => {
    const dir = await releaseFixture()
    await writeFile(join(dir, 'LokLM-mac.dmg'), 'changed')
    await expect(verifyReleaseArtifacts(dir, identity)).rejects.toThrow(/checksum/)
    await rm(join(dir, 'LokLM-mac.dmg'))
    await expect(verifyReleaseArtifacts(dir, identity)).rejects.toThrow()
  })
  it.each(['version', 'baseUrl', 'sha256', 'sizeBytes', 'filename'])(
    'rejects stale baked %s',
    async (field) => {
      const dir = await releaseFixture()
      const path = join(dir, 'manifest-macos.json')
      const manifest = JSON.parse(await readFile(path, 'utf8'))
      if (field === 'version' || field === 'baseUrl') manifest[field] = 'wrong'
      else manifest.platforms['mac-x64'].payload[field] = field === 'sizeBytes' ? 0 : 'wrong'
      await writeFile(path, JSON.stringify(manifest))
      await expect(verifyReleaseArtifacts(dir, identity)).rejects.toThrow(/manifest/)
    },
  )
  it('requires valid checksum sidecar identities', () => {
    const hash = 'b'.repeat(64)
    expect(sidecarDigest(`${hash}  payload.tar.zst\n`, 'payload.tar.zst')).toBe(hash)
    expect(() => sidecarDigest(`${hash}  other`, 'payload.tar.zst')).toThrow()
    expect(() => sidecarDigest('deadbeef', 'payload.tar.zst')).toThrow()
  })
  it('refuses any existing release or unavailable listing without writes', async () => {
    const dir = await releaseFixture()
    const index = await verifyReleaseArtifacts(dir, identity)
    for (const run of [
      vi.fn(() => '{"key":"old"}\n'),
      vi.fn(() => {
        throw new Error('network/auth')
      }),
    ]) {
      await expect(publishArtifacts(dir, index, run)).rejects.toThrow()
      expect(run).toHaveBeenCalledTimes(1)
      expect(run.mock.calls[0][1].slice(0, 3)).toEqual([
        'api',
        '--paginate',
        'repos/TwoD97/LokLM/releases',
      ])
    }
  })
  describe.each([
    ['0.7.5', 'windows-linux', 15],
    ['0.7.6', 'all', 21],
  ])('draft for %s', (version, selection, total) => {
    it.each([
      'good',
      'missing',
      'wrong metadata',
      'changed asset',
      'wrong bytes',
      '404',
      'moved tip',
    ])('draft verification before publication: %s', async (scenario) => {
      const options = {
        ...identity,
        version,
        selection,
        baseUrl: identity.baseUrl.replace(identity.version, version),
      }
      const dir = await releaseFixture(options)
      const index = await verifyReleaseArtifacts(dir, options)
      const files = await releaseFiles(dir, index)
      const assets = files.map((file, id) => ({
        id,
        name: file.filename,
        state: 'uploaded',
        size: file.sizeBytes,
        digest: 'sha256:' + file.sha256,
      }))
      if (scenario === 'missing') assets.pop()
      if (scenario === 'wrong metadata') assets[0].size++
      let reads = 0
      const run = vi.fn((_, args) => {
        if (args.includes('--paginate')) return args.at(-1).includes('.draft') ? '13' : ''
        if (args[1]?.endsWith('/releases/13')) {
          if (++reads === 2 && scenario === 'changed asset') assets[0].id = 777
          return JSON.stringify({ draft: true, tag_name: 'v' + version, assets })
        }
        if (args.includes('--jq')) return scenario === 'moved tip' ? 'moved' : index.sourceSha
        return ''
      })
      let downloaded = 0
      const fetcher = async (url, options) => {
        const id = Number(url.split('/').at(-1))
        if (url.startsWith('https://api.github.com/')) {
          expect(options.headers.Accept).toBe('application/octet-stream')
          return Response.redirect('https://release-assets.githubusercontent.com/' + id)
        }
        expect(options.headers).toBeUndefined()
        downloaded++
        if (id === total - 1 && scenario === '404') return new Response('missing', { status: 404 })
        const bytes = await readFile(join(dir, files[id].filename))
        if (id === total - 1 && scenario === 'wrong bytes') bytes[0] ^= 1
        return new Response(bytes)
      }
      const result = publishArtifacts(dir, index, run, fetcher)
      if (scenario !== 'good') {
        await expect(result).rejects.toThrow()
        expect(run.mock.calls.some(([, args]) => args.includes('PATCH'))).toBe(false)
        return
      }
      await result
      expect(downloaded).toBe(total)
      expect(run.mock.calls.at(-1)[1]).toContain('draft=false')
      expect(run.mock.calls.at(-1)[1]).toContain('PATCH')
      expect(run.mock.calls[1][1]).toContain('ref=refs/tags/v' + version)
      const args = run.mock.calls[2][1]
      expect(args.slice(0, 4)).toEqual(['release', 'create', 'v' + version, '--verify-tag'])
      expect(args.filter((arg) => arg.startsWith(dir))).toHaveLength(total)
      expect(args).toContain('--draft')
      expect(args).not.toContain('--clobber')
    })
  })
  it('propagates tag creation failure and never proceeds to later files', async () => {
    const run = vi
      .fn()
      .mockReturnValueOnce('')
      .mockImplementationOnce(() => {
        throw new Error('upload failed')
      })
    const dir = await releaseFixture()
    await expect(
      publishArtifacts(dir, await verifyReleaseArtifacts(dir, identity), run),
    ).rejects.toThrow(/upload failed/)
    expect(run).toHaveBeenCalledTimes(2)
  })
})

describe('native Mac payload and universal wizard verification', () => {
  it.each(['arm64', 'x64'])(
    'selects only the known %s node-llama-cpp prebuilt package layout',
    (arch) => {
      const root = '/app/node_modules/@node-llama-cpp'
      for (const [name, selected] of [
        ['mac-arm64-metal', arch === 'arm64'],
        ['mac-x64', arch === 'x64'],
      ]) {
        const path = `${root}/${name}/bins/${name}/llama-addon.node`
        expect(isActiveMacAddon(path, arch)).toBe(selected)
        expect(isActiveMacAddon(path.replaceAll('/', '\\'), arch)).toBe(selected)
        expect(isActiveMacAddon(path, 'universal')).toBe(true)
        expect(isActiveMacAddon(`${root}/${name}/unknown/llama-addon.node`, arch)).toBe(true)
        expect(isActiveMacAddon(`${root}/${name}/bins/${name}/other.node`, arch)).toBe(true)
      }
      expect(isActiveMacAddon(`${root}/mac-x64/bins/mac-arm64-metal/llama-addon.node`, arch)).toBe(
        true,
      )
      expect(isActiveMacAddon(`${root}/unknown/prebuilds/linux-x64/addon.node`, arch)).toBe(true)
      expect(
        isActiveMacAddon('/app/node-llama-cpp/bins/mac-arm64-metal/llama-addon.node', arch),
      ).toBe(true)
    },
  )

  it.each(['arm64', 'x64'])(
    'checks the active %s llama binding and still rejects a wrong-architecture active binary',
    async (arch) => {
      const dir = await temp()
      const unpacked = join(dir, 'Contents', 'Resources', 'app.asar.unpacked')
      const paths = new Map()
      for (const name of ['mac-arm64-metal', 'mac-x64']) {
        const folder = join(unpacked, 'node_modules', '@node-llama-cpp', name, 'bins', name)
        await mkdir(folder, { recursive: true })
        const path = join(folder, 'llama-addon.node')
        await writeFile(path, 'fixture')
        paths.set(name, path)
      }
      const sqlite = join(unpacked, 'better_sqlite3.node')
      await writeFile(sqlite, 'fixture')
      const selected = paths.get(arch === 'arm64' ? 'mac-arm64-metal' : 'mac-x64')
      const expectedArch = arch === 'x64' ? 'x86_64' : 'arm64'
      const run = vi.fn((_command, args) => {
        if ([...paths.values()].includes(args[1]) && args[1] !== selected)
          throw new Error('Inactive binding must not be inspected')
        return expectedArch
      })
      await expect(verifyMacApp(dir, arch, { run })).resolves.toBeUndefined()
      expect(run.mock.calls.map((call) => call[1][1]).sort()).toEqual(
        [join(dir, 'Contents', 'MacOS', 'LokLM'), sqlite, selected].sort(),
      )
      run.mockImplementation((_command, args) =>
        args[1] === selected ? (arch === 'arm64' ? 'x86_64' : 'arm64') : expectedArch,
      )
      await expect(verifyMacApp(dir, arch, { run })).rejects.toThrow(
        `Invalid packaged Mac binary ${selected}: Mach-O architectures`,
      )
      run.mockImplementation((_command, args) =>
        args[1] === selected ? expectedArch : 'arm64 x86_64',
      )
      await expect(verifyMacApp(dir, 'universal', { run })).rejects.toThrow(
        `Invalid packaged Mac binary ${selected}: Mach-O architectures`,
      )
    },
  )

  it.each(['arm64', 'x64'])(
    'selects only %s Whisper assets from its known multi-platform dist layout',
    (arch) => {
      const root = '/app/node_modules/@kutalia/whisper-node-addon/dist'
      expect(isActiveMacAddon(`${root}/linux-x64/whisper.node`, arch)).toBe(false)
      expect(isActiveMacAddon(`${root}/win32-x64/whisper.node`, arch)).toBe(false)
      expect(isActiveMacAddon(`${root}/mac-${arch}/whisper.node`, arch)).toBe(true)
      expect(
        isActiveMacAddon(`${root}/mac-${arch === 'arm64' ? 'x64' : 'arm64'}/whisper.node`, arch),
      ).toBe(false)
      expect(isActiveMacAddon(`${root}/unknown/whisper.node`, arch)).toBe(true)
      expect(isActiveMacAddon('/app/node_modules/other/dist/linux-x64/addon.node', arch)).toBe(true)
    },
  )

  it.each(['arm64', 'x64'])(
    'inspects the active %s Whisper binary and SQLite but not inactive foreign assets',
    async (arch) => {
      const dir = await temp()
      const unpacked = join(dir, 'Contents', 'Resources', 'app.asar.unpacked')
      const whisper = join(unpacked, 'node_modules', '@kutalia', 'whisper-node-addon', 'dist')
      for (const tuple of ['linux-x64', 'win32-x64', 'mac-arm64', 'mac-x64']) {
        await mkdir(join(whisper, tuple), { recursive: true })
        await writeFile(join(whisper, tuple, 'whisper.node'), 'fixture')
      }
      await writeFile(join(unpacked, 'better_sqlite3.node'), 'fixture')
      const selected = join(whisper, `mac-${arch}`, 'whisper.node')
      const expectedArch = arch === 'x64' ? 'x86_64' : 'arm64'
      const run = vi.fn((_command, args) => {
        if (args[1].startsWith(whisper) && args[1] !== selected)
          throw new Error('Foreign asset cannot be inspected with lipo')
        return expectedArch
      })
      await expect(verifyMacApp(dir, arch, { run })).resolves.toBeUndefined()
      expect(run.mock.calls.map((call) => call[1][1]).sort()).toEqual(
        [
          join(dir, 'Contents', 'MacOS', 'LokLM'),
          join(unpacked, 'better_sqlite3.node'),
          selected,
        ].sort(),
      )
      run.mockImplementation((_command, args) =>
        args[1] === selected ? (arch === 'arm64' ? 'x86_64' : 'arm64') : expectedArch,
      )
      await expect(verifyMacApp(dir, arch, { run })).rejects.toThrow(
        `Invalid packaged Mac binary ${selected}: Mach-O architectures`,
      )
    },
  )

  it('distinguishes selected bindings from inactive multi-platform prebuilds', () => {
    expect(isActiveMacAddon('/app/argon2/prebuilds/darwin-arm64/argon2.node', 'arm64')).toBe(true)
    expect(isActiveMacAddon('/app/argon2/prebuilds/darwin-x64/argon2.node', 'arm64')).toBe(false)
    expect(isActiveMacAddon('/app/sodium-native/prebuilds/win32-x64/sodium.node', 'x64')).toBe(
      false,
    )
    expect(isActiveMacAddon('/app/native/prebuilds/darwin-x64+arm64/addon.node', 'x64')).toBe(true)
    expect(isActiveMacAddon('/app/better-sqlite3/build/Release/better_sqlite3.node', 'arm64')).toBe(
      true,
    )
  })
  it('checks the executable declared by the actual wizard bundle', async () => {
    const run = vi.fn().mockReturnValueOnce('loklm\n').mockReturnValueOnce('arm64 x86_64\n')
    await expect(
      verifyMacApp('fixture.app', 'universal', { wizard: true, run }),
    ).resolves.toBeUndefined()
    expect(run.mock.calls[0][0]).toBe('/usr/libexec/PlistBuddy')
    expect(run.mock.calls[1][1][1]).toContain(join('Contents', 'MacOS', 'loklm'))
  })
  it('rejects a host-only wizard and a wrong-architecture addon', () => {
    expect(() => requireMacArchitectures('arm64', ['arm64', 'x86_64'])).toThrow()
    expect(() => requireMacArchitectures('x86_64 arm64', ['arm64', 'x86_64'])).not.toThrow()
    expect(() => requireMacArchitectures('arm64', ['x86_64'])).toThrow()
  })
  it('inspects the app binary and every unpacked native binding, requiring SQLite', async () => {
    const dir = await temp()
    const unpacked = join(dir, 'Contents', 'Resources', 'app.asar.unpacked')
    await mkdir(unpacked, { recursive: true })
    await writeFile(join(unpacked, 'better_sqlite3.node'), 'fixture')
    await writeFile(join(unpacked, 'other.node'), 'fixture')
    const run = vi.fn((_command, args) => (args[1].endsWith('other.node') ? 'x86_64' : 'arm64'))
    await expect(verifyMacApp(dir, 'arm64', { run })).rejects.toThrow(/architectures/)
    await rm(join(unpacked, 'better_sqlite3.node'))
    await mkdir(join(unpacked, 'prebuilds', 'win32-x64'), { recursive: true })
    await writeFile(
      join(unpacked, 'prebuilds', 'win32-x64', 'better_sqlite3.node'),
      'foreign fixture',
    )
    await expect(verifyMacApp(dir, 'arm64', { run })).rejects.toThrow(/SQLite/)
  })
})

describe('public release verification', () => {
  const bytes = Buffer.from('public bytes')
  const artifact = {
    filename: 'LokLM-x64.exe',
    sizeBytes: bytes.length,
    sha256: createHash('sha256').update(bytes).digest('hex'),
  }
  it('requires a usable response and finite content size in strict release probes', () => {
    for (const totalSize of [null, NaN, Infinity, -1, 0]) {
      expect(verdictForProbe({ status: 200, totalSize, expectedSize: 100, strict: true }).ok).toBe(
        false,
      )
    }
    expect(
      verdictForProbe({ status: 304, totalSize: 100, expectedSize: 100, strict: true }).ok,
    ).toBe(false)
    expect(
      verdictForProbe({ status: 200, totalSize: 100, expectedSize: 100, strict: true }).ok,
    ).toBe(true)
  })
  it('checks exact downloaded bytes, rejecting HTTP/size/digest failures', async () => {
    await expect(
      verifyDownload('https://example.test/app', artifact, async () => new Response(bytes)),
    ).resolves.toBeUndefined()
    for (const response of [
      new Response('missing', { status: 404 }),
      new Response('bad'),
      new Response('x'.repeat(bytes.length)),
      new Response('x'.repeat(bytes.length + 1)),
    ]) {
      await expect(
        verifyDownload('https://example.test/app', artifact, async () => response),
      ).rejects.toThrow()
    }
  })
  it('probes a missing HEAD length with a range GET and cancels the body', async () => {
    const cancel = vi.fn()
    const fetcher = vi
      .fn()
      .mockResolvedValueOnce(new Response(null, { status: 200 }))
      .mockResolvedValueOnce({
        status: 206,
        headers: new Headers({ 'content-range': 'bytes 0-0/1024', 'content-length': '1' }),
        body: { cancel },
      })
    expect(await probe('https://example.test/model', fetcher)).toEqual({
      status: 200,
      totalSize: 1024,
    })
    expect(fetcher.mock.calls[1][1].headers.Range).toBe('bytes=0-0')
    expect(cancel).toHaveBeenCalledOnce()
  })
})

describe('GitHub release redirect policy', () => {
  it('only follows secure release redirects and verifies their body', async () => {
    const url = 'https://github.com/TwoD97/LokLM/releases/download/v1.0.0/file'
    const asset = {
      filename: 'file',
      sizeBytes: 2,
      sha256: createHash('sha256').update('ok').digest('hex'),
    }
    for (const host of [
      'http://github.com',
      'https://github.com.example',
      'https://admin@github.com',
    ]) {
      const request = vi.fn(async () => Response.redirect(host))
      await expect(verifyDownload(url, asset, request)).rejects.toThrow(/redirect/)
      expect(request).toHaveBeenCalledTimes(1)
    }
    const request = vi
      .fn()
      .mockResolvedValueOnce(Response.redirect('https://release-assets.githubusercontent.com/file'))
      .mockResolvedValueOnce(new Response('ok'))
    await verifyDownload(url, asset, request)
    expect(request).toHaveBeenCalledTimes(2)
  })
})
