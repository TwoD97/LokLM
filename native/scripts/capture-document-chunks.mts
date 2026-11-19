// Actual original prose/Markdown chunking and SQLite boundary; synthetic only.
import { Buffer } from 'node:buffer'
import console from 'node:console'
import { createHash } from 'node:crypto'
import { mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import type Database from 'better-sqlite3-multiple-ciphers'
import { WorkspaceDb } from '../../src/main/db/sqlite/WorkspaceDb.ts'
import { chunkPages, chunkMarkdown } from '../../src/main/services/documents/chunker.ts'
import { parseMarkdownSections } from '../../src/main/services/documents/markdownParser.ts'

type Input = { name: string; kind: 'pages' | 'markdown'; text: string }
const inputs: Input[] = []
for (const offset of [0, 1, 199, 1999, 2000, 3999]) {
  inputs.push({ name: `astral_cut_${offset}`, kind: 'pages', text: 'a'.repeat(offset) + '😀'.repeat(1100) + 'b'.repeat(301) })
}
for (const separator of ['\n\n\n', '\n\n', '\n', '. ', '! ', '? ', '; ', ', ', ' ']) {
  inputs.push({ name: `separator_${inputs.length}`, kind: 'pages', text: ('Grüße 😀' + separator).repeat(300) })
}
for (const [index, whitespace] of ['\u0085', '\u00a0', '\ufeff', '\u2028', '\u2029', '\u200b', '\r', '\t'].entries()) {
  inputs.push({ name: `page_trim_${index}`, kind: 'pages', text: whitespace + 'body' + whitespace })
  inputs.push({ name: `markdown_trim_${index}`, kind: 'markdown', text: `# Heading\n${whitespace}body${whitespace}` })
}
inputs.push(
  { name: 'nul_middle', kind: 'pages', text: 'before\0after' },
  { name: 'nul_only', kind: 'pages', text: '\0' },
  { name: 'overlap_astral', kind: 'pages', text: '😀'.repeat(901) + '\n\n' + 'b'.repeat(800) + '\n\n' + 'end' },
  { name: 'markdown_astral', kind: 'markdown', text: '# Heading 😀\n' + 'x'.repeat(1990) + '😀'.repeat(900) },
  { name: 'markdown_long_heading', kind: 'markdown', text: '# ' + '😀'.repeat(499) + '\n' + 'body '.repeat(500) },
  { name: 'markdown_table', kind: 'markdown', text: '# Table\n| Name | Value |\n| --- | --- |\n' + Array.from({ length: 150 }, (_, i) => `| row ${i} | 😀 value |`).join('\n') },
  { name: 'markdown_wide_table', kind: 'markdown', text: '# Table\n| Name | Value |\n| --- | --- |\n| one | ' + '😀'.repeat(1100) + ' |\n' },
  { name: 'markdown_crlf', kind: 'markdown', text: '# First\r\nBody\r\n\r\n## Second\r\nTail\r\n' },
  { name: 'markdown_bom_twice', kind: 'markdown', text: '\ufeff\ufeff# Heading\nBody' },
  { name: 'frontmatter_eof', kind: 'markdown', text: '---\ntitle: synthetic\n---' },
  { name: 'frontmatter_no_body_newline', kind: 'markdown', text: '---\ntitle: synthetic\n---\nBody' },
  { name: 'setext_one_dash', kind: 'markdown', text: 'Heading\n-\nBody' },
  { name: 'setext_two_dashes', kind: 'markdown', text: 'Heading\n--\nBody' },
  { name: 'fence_unicode_closer', kind: 'markdown', text: '```\n# Literal\n```\u00a0\n# Still literal\nTail' },
  { name: 'empty_heading', kind: 'markdown', text: '# \nBody\n## Real\nTail' },
  { name: 'markdown_trailing_blanks', kind: 'markdown', text: '# Heading\nBody\n\n\n' },
)

const units = (text: string) => Array.from({ length: text.length }, (_, i) => text.charCodeAt(i))
const tempRoot = await realpath(tmpdir())
const directory = await mkdtemp(join(tempRoot, 'loklm-document-chunks-synthetic-'))
let db: WorkspaceDb | undefined
async function cleanup() {
  db?.close()
  db = undefined
  const resolved = await realpath(directory)
  if (dirname(resolved) !== tempRoot || !basename(resolved).startsWith('loklm-document-chunks-synthetic-')) throw new Error('Unsafe temporary cleanup path')
  await rm(resolved, { recursive: true, force: true })
}
try {
  db = await WorkspaceDb.open(join(directory, 'synthetic.db'), Buffer.alloc(32, 29).toString('hex'), 1)
  const cases = []
  for (const input of inputs) {
    const sections = input.kind === 'markdown' ? parseMarkdownSections(input.text) : null
    const chunks = sections ? chunkMarkdown(sections) : chunkPages([{ num: 1, text: input.text }])
    const document = await db.addDocument({ title: input.name, sourcePath: `synthetic://${input.name}` })
    await db.persistChunks(document.id, chunks.map(chunk => ({ ...chunk, tokenCount: Math.ceil(chunk.text.length / 3.5) })))
    const native = (db as unknown as { db: Database.Database }).db
    const stored = native.prepare('SELECT ordinal,text,hex(text) AS text_hex,token_count,page_from,page_to,heading_path FROM chunks WHERE document_id=? ORDER BY ordinal').all(document.id)
    cases.push({ ...input, sections, chunks: chunks.map(chunk => ({ ...chunk, text: undefined, text_utf16: units(chunk.text) })), stored })
  }
  const hashes: Record<string, string> = {}
  for (const path of ['src/main/services/documents/chunker.ts', 'src/main/services/documents/markdownParser.ts', 'src/main/db/sqlite/WorkspaceDb.ts']) {
    hashes[path] = createHash('sha256').update(await readFile(new URL(`../../${path}`, import.meta.url))).digest('hex')
  }
  await writeFile(new URL('../crates/core/tests/fixtures/original-document-chunks.json', import.meta.url), JSON.stringify({ synthetic: true, source_hashes: hashes, cases }, null, 2) + '\n')
  console.log(`Captured ${cases.length} original document cases; no personal files or models accessed`)
} finally {
  await cleanup()
}
