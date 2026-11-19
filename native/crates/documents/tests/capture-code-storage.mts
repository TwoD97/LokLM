// Tiny synthetic capture of the real original chunker -> WorkspaceDb boundary.
import { Buffer } from 'node:buffer'
import console from 'node:console'
import { createHash } from 'node:crypto'
import { mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import type Database from 'better-sqlite3-multiple-ciphers'
import { WorkspaceDb } from '../../../../src/main/db/sqlite/WorkspaceDb.ts'
import { chunkCode } from '../../../../src/main/services/codebase/codeChunker.ts'
import { documentEmbeddingInput } from '../../../../src/main/services/documents/searchContext.ts'

const units = (text: string) => Array.from({ length: text.length }, (_, i) => text.charCodeAt(i))
type Input = { name: string; source?: string; bytes?: number[]; maxChars?: number; relPath?: string; omitPath?: boolean }
const inputs: Input[] = [
  { name: 'split_astral', source: 'A😀B\nnext', maxChars: 2 },
  { name: 'whole_astral', source: 'A😀B\nnext', maxChars: 3 },
  { name: 'surrogates_only', source: '😀', maxChars: 1 },
  { name: 'nul_middle', source: 'a\0b\nconst value = 1', maxChars: 2000 },
  { name: 'nul_only', source: '\0', maxChars: 2000 },
  { name: 'long_line_ranges', source: 'a'.repeat(9) + '\nend', maxChars: 4 },
  { name: 'bom_crlf', source: '\ufeffexport class Grüße {}\r\n\t// comment\r\n', maxChars: 2000 },
  { name: 'invalid_utf8', bytes: [0xff, 0xc3, 0x28, 0x00, 0x41], maxChars: 2000 },
]
const declarations = [
  'export default abstract async function* computeTax', 'class Beta',
  'export interface Item', 'export type Result', 'enum Mode', 'namespace Space', 'module Thing',
  'async def read_value', 'def ruby_call', 'func (x Receiver) Run',
  'pub fn rust_call', 'public static final class Example', 'impl Trait<Type>',
  'struct Pair', 'protocol Named', 'extension Widget', 'val value', 'var data',
  'export const arrow = () => 42', 'pub(crate) fn unsupported()',
]
for (const [i, declaration] of declarations.entries()) {
  for (const maxChars of [30, 80, 2000]) {
    inputs.push({ name: `declaration_${i}_${maxChars}`, source: `// preamble\n\n${declaration} {\n  first();\n  second();\n}\n\nclass Following {}\n`, maxChars })
  }
}
for (const [i, whitespace] of [' ', '\t', '  ', '   ', '\t\t', '\t\t\t', '\ufeff', '\u0085', '\u00a0', '\u2028', '\u2029'].entries()) {
  inputs.push({ name: `indent_${i}`, source: `${whitespace}def Name()\n${whitespace}body\n`, maxChars: 80 })
  inputs.push({ name: `declaration_space_${i}`, source: `function${whitespace}Name()\n`, maxChars: 80 })
}
for (const [i, relPath] of ['', 'src/auth/AuthService.ts', 'pkg/HTTPServer.go', 'src/my_snake_Thing.rs', 'Grüße/Überblick.ts', 'src\\WindowsService.ts', '.hidden', 'name.'].entries()) {
  inputs.push({ name: `path_${i}`, source: 'class ApiService {}\n\n// continuation', maxChars: 20, relPath })
}
inputs.push({ name: 'omitted_path', source: 'const x=1\n', omitPath: true })
inputs.push({ name: 'empty', source: '', maxChars: 2000 })
inputs.push({ name: 'only_whitespace', source: '\ufeff \r\n\t\n', maxChars: 1 })
inputs.push({ name: 'default_zero', source: 'x\nclass A {}\n', maxChars: 0 })
for (let maxChars = 1; maxChars <= 8; maxChars++) {
  inputs.push({ name: `unicode_budget_${maxChars}`, source: '😀a👋\r\n\nGrüße 👋\n\0tail', maxChars })
}
const tempRoot = await realpath(tmpdir())
const dir = await mkdtemp(join(tempRoot, 'loklm-code-storage-synthetic-'))
let db: WorkspaceDb | undefined
async function cleanup() {
  db?.close()
  db = undefined
  const resolved = await realpath(dir)
  if (dirname(resolved) !== tempRoot || !basename(resolved).startsWith('loklm-code-storage-synthetic-')) {
    throw new Error('Refusing cleanup outside synthetic directory')
  }
  await rm(resolved, { recursive: true, force: true })
}
try {
  db = await WorkspaceDb.open(join(dir, 'synthetic.db'), Buffer.alloc(32, 17).toString('hex'), 1)
  const cases = []
  for (const input of inputs) {
    const bytes = input.bytes ? Buffer.from(input.bytes) : Buffer.from(input.source!, 'utf8')
    const file = join(dir, 'synthetic.ts')
    await writeFile(file, bytes)
    const source = await readFile(file, 'utf8')
    const options = { ...(input.omitPath ? {} : { relPath: input.relPath ?? 'src/SyntheticService.ts' }), maxChars: input.maxChars }
    const chunks = chunkCode(source, options)
    const document = await db.addDocument({ title: input.name, sourcePath: `synthetic://${input.name}.ts` })
    await db.persistChunks(document.id, chunks.map(c => ({ ...c, tokenCount: Math.ceil(c.text.length / 3.5) })))
    // White-box read of the disposable store only: records exact SQLite bytes,
    // not a second hand-written approximation of persistChunks's conversion.
    const native = (db as unknown as { db: Database.Database }).db
    const stored = native.prepare('SELECT ordinal, text, hex(text) AS text_hex, context_prefix, page_from, page_to, heading_path, language FROM chunks WHERE document_id = ? ORDER BY ordinal').all(document.id)
    const max = options.maxChars && options.maxChars > 0 ? options.maxChars : 2000
    const physicalLines = source.split('\n').flatMap((line, i) => Array.from({length: Math.max(1, Math.ceil(line.length / max))}, () => i + 1))
    cases.push({ name: input.name, bytes: [...bytes], source, options,
      original: chunks.map(c => ({ ...c, text: undefined, text_utf16: units(c.text),
        node_utf8_hex: Buffer.from(c.text, 'utf8').toString('hex'),
        embedding_utf16: units(documentEmbeddingInput(c.text, c.contextPrefix)),
        physical_line_from: physicalLines[c.pageFrom! - 1], physical_line_to: physicalLines[c.pageTo! - 1],
        storage_changes: {
          nul_removed: c.text.length - c.text.replaceAll('\0', '').length,
          unpaired_surrogates_replaced: [...c.text.replaceAll('\0', '')].filter(s => s.length === 1 && s.charCodeAt(0) >= 0xd800 && s.charCodeAt(0) <= 0xdfff).length,
        },
      })),
      json_utf8_hex: Buffer.from(JSON.stringify(chunks), 'utf8').toString('hex'), stored,
    })
  }
  const hashes: Record<string, string> = {}
  for (const path of ['src/main/services/codebase/codeChunker.ts', 'src/main/db/sqlite/WorkspaceDb.ts', 'src/main/services/documents/searchContext.ts']) {
    hashes[path] = createHash('sha256').update(await readFile(new URL(`../../../../${path}`, import.meta.url))).digest('hex')
  }
  await writeFile(new URL('./fixtures/original-code-storage.json', import.meta.url), JSON.stringify({ synthetic: true, hashes, cases }, null, 2) + '\n')
  console.log(`Captured ${cases.length} synthetic original chunker/storage cases; no key or source text logged`)
} finally {
  await cleanup()
}
