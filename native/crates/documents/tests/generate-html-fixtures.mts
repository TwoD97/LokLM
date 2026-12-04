// Synthetic original-parser reference capture. No models, DOM, network or OCR.
import { Buffer } from 'node:buffer'
import { createHash } from 'node:crypto'
import { mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import console from 'node:console'
import { isSupported, parseFile } from '../../../../src/main/services/documents/parser.ts'

const cases: Array<{ name: string; bytes: number[]; expected?: unknown }> = []
const add = (name: string, bytes: Uint8Array) => cases.push({ name, bytes: [...bytes] })
for (const [name, text] of Object.entries({
  empty: '',
  de_en: '<!doctype html><html><title>Different title</title><h1>Grüße 👋</h1><p>Hello &amp; willkommen.</p></html>',
  inert: '<script>fetch("https://invalid.example/private")</script><img src="file:///not-a-real-file" onerror="alert(1)"><a href="javascript:alert(1)">Link</a>',
  malformed: '<h1><unclosed a="unterminated>body<!--unfinished',
  whitespace: ' \r\n\t<h1>A</h1>\r\n\r\n# Not Markdown\n\0tail ',
  bom: '\ufeffbody', double_bom: '\ufeff\ufeffbody', internal_bom: ' \ufeffbody',
  charset: '<meta charset="windows-1252">Grüße',
  entities: '&amp; &#x1f44b; &#0; &notanentity; <pre>  exact\n whitespace</pre>',
})) add(name, Buffer.from(text, 'utf8'))
for (let b = 0; b < 256; b++) add(`single_${b}`, Uint8Array.of(b))
for (const a of [0xc0, 0xc2, 0xdf, 0xe0, 0xed, 0xef, 0xf0, 0xf4, 0xf5, 0xff]) {
  for (const b of [0x00, 0x41, 0x7f, 0x80, 0x9f, 0xa0, 0xbf, 0xc0, 0xff]) {
    add(`pair_${a}_${b}`, Uint8Array.of(a, b))
    add(`sequence_${a}_${b}`, Uint8Array.of(a, b, 0x80, 0x80, 0x41))
  }
}
for (const bytes of [[0xef, 0xbb], [0xef, 0xbb, 0xbf, 0xff], [0xed, 0xa0, 0x80], [0xf0, 0x9f, 0x91], [0xff, 0xfe, 0x41, 0x00]]) {
  add(`boundary_${bytes.join('_')}`, Uint8Array.from(bytes))
}
const scratchRoot = await realpath(tmpdir())
const dir = await mkdtemp(join(scratchRoot, 'loklm-synthetic-html-'))
async function cleanupScratch() {
  // The exact newly created disposable directory only; no user paths.
  const resolved = await realpath(dir)
  if (dirname(resolved) !== scratchRoot || !basename(resolved).startsWith('loklm-synthetic-html-')) {
    throw new Error('Refusing cleanup outside the synthetic temporary directory')
  }
  await rm(resolved, { recursive: true, force: true })
}
try {
  const path = join(dir, 'synthetic.HTML')
  for (const item of cases) {
    await writeFile(path, Uint8Array.from(item.bytes))
    item.expected = await parseFile(path)
  }
  const parser = await readFile(new URL('../../../../src/main/services/documents/parser.ts', import.meta.url))
  const result = {
    reference: 'Original parseFile(.HTML) -> parsePlainText; synthetic only',
    parser_sha256: createHash('sha256').update(parser).digest('hex'),
    support: { lower_html: isSupported('source.html'), upper_html: isSupported('source.HTML'), htm: isSupported('source.htm') },
    cases,
  }
  await writeFile(new URL('./fixtures/original-html-source.json', import.meta.url), JSON.stringify(result, null, 2) + '\n')
  console.log(`Captured ${cases.length} original HTML source cases from ${fileURLToPath(new URL('../../../../src/main/services/documents/parser.ts', import.meta.url))}`)
} finally {
  await cleanupScratch()
}
