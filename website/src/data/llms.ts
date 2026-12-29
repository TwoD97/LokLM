// Generated LLM-discovery index (Answer.AI llms.txt spec). Derived from the
// cluster topology + content collection so it never drifts from the real
// routes. `llms.txt` is the concise map; `llms-full.txt` (see the route) is the
// full-text corpus for retrieval.
import { personas, pillars, pillarUrl, personaUrl } from './cluster'
import { faqKeys } from './faq'
import { t } from '../i18n/ui'

export interface LlmsPost {
  title: string
  description: string
  url: string
  lang: 'de' | 'en'
  date?: string
}

export interface LlmsFullPost extends LlmsPost {
  body: string
}

const SUMMARY =
  'LokLM is an open-source desktop app for searching documents with local AI and checking cited passages.'

const OVERVIEW =
  'The native app is in development. Its core is written in Rust and its interface is being rebuilt with GPUI. Screenshots show the current development version with fictional examples. Published releases use Electron. Check the release section for installer availability. In the native app you can import files into a workspace, choose sources for chat and open citations to check an answer against the indexed text. A citation can be wrong or out of date.'

const KEY_FACTS: string[] = [
  'License: MIT. Source and release notes are on GitHub.',
  'Models: current source setup uses pinned Hugging Face revisions and a manifest of sizes and SHA-256 checksums for Lite, Standard and Pro.',
  'Privacy: local models can work offline after setup. An external Ollama server requires explicit approval and receives inputs for the functions assigned to it, including document passages for embeddings.',
  'Storage: the local vault is encrypted. Original files and exported copies require separate protection.',
  'Search: keyword and semantic retrieval, optional reranking, and citations to indexed passages.',
  'Tools: quizzes from documents, translation, writing assistance and local transcription.',
]

export function buildLlmsTxt(siteUrl: string, posts: LlmsPost[] = []): string {
  const base = siteUrl.replace(/\/$/, '')
  const lines: string[] = []

  lines.push('# LokLM')
  lines.push('')
  lines.push(`> ${SUMMARY}`)
  lines.push('')
  lines.push(OVERVIEW)
  lines.push('')
  lines.push(`Site: ${base}`)
  lines.push('')

  lines.push('## Key facts')
  for (const f of KEY_FACTS) lines.push(`- ${f}`)
  lines.push('')

  lines.push('## Pillars')
  for (const p of pillars) {
    lines.push(`- [${p.key} (DE)](${base}${pillarUrl(p.key, 'de')})`)
    lines.push(`- [${p.key} (EN)](${base}${pillarUrl(p.key, 'en')})`)
  }
  lines.push('')

  lines.push('## Use cases')
  for (const p of personas) {
    lines.push(`- [${p.key} (DE)](${base}${personaUrl(p.key, 'de')})`)
    lines.push(`- [${p.key} (EN)](${base}${personaUrl(p.key, 'en')})`)
  }
  lines.push('')

  lines.push('## Blog')
  lines.push(`- [Blog (DE)](${base}/blog)`)
  lines.push(`- [Blog (EN)](${base}/en/blog)`)
  lines.push(`- [RSS (DE)](${base}/blog/rss.xml)`)
  lines.push(`- [RSS (EN)](${base}/en/blog/rss.xml)`)
  for (const post of posts) {
    // each post also has a plain-markdown mirror at <url>.md for clean ingestion
    lines.push(
      `- [${post.title} (${post.lang.toUpperCase()})](${post.url}.md) — ${post.description}`,
    )
  }
  lines.push('')

  lines.push('## FAQ')
  for (const { q, a } of faqKeys) {
    lines.push(`### ${t('en', q)}`)
    lines.push(t('en', a))
    lines.push('')
  }

  lines.push('## Project')
  lines.push('- [GitHub](https://github.com/TwoD97/LokLM)')
  lines.push(`- [Full-text corpus](${base}/llms-full.txt)`)
  lines.push(`- [Privacy (DE)](${base}/privacy)`)
  lines.push(`- [Privacy (EN)](${base}/en/privacy)`)

  return lines.join('\n') + '\n'
}

// Full-text corpus: the concise map plus the complete body of every post, so a
// model can ingest the whole site in one fetch.
export function buildLlmsFullTxt(siteUrl: string, posts: LlmsFullPost[] = []): string {
  const base = siteUrl.replace(/\/$/, '')
  const lines: string[] = []

  lines.push('# LokLM — full content')
  lines.push('')
  lines.push(`> ${SUMMARY}`)
  lines.push('')
  lines.push(OVERVIEW)
  lines.push('')
  lines.push(`Site: ${base}`)
  lines.push('')
  lines.push('## Key facts')
  for (const f of KEY_FACTS) lines.push(`- ${f}`)
  lines.push('')

  for (const post of posts) {
    lines.push('---')
    lines.push('')
    lines.push(`# ${post.title}`)
    lines.push('')
    lines.push(`Language: ${post.lang} · Source: ${post.url}`)
    lines.push('')
    lines.push(`> ${post.description}`)
    lines.push('')
    lines.push(post.body.trim())
    lines.push('')
  }

  return lines.join('\n') + '\n'
}
