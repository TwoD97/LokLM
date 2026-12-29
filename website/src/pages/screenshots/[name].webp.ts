import { readFile } from 'node:fs/promises'
import type { APIRoute } from 'astro'

// Serve real image bytes at legacy embed URLs, even on a static file host.
export function getStaticPaths() {
  const aliases = {
    'hero-chat': 'chat',
    'step1-import': 'library',
    'step2-ask': 'chat',
    'step3-verify': 'citation',
    'deepdive-citation': 'citation',
    'deepdive-offline': 'settings',
    'deepdive-vault': 'vault',
    'feature-quiz': 'quiz',
    'feature-translate': 'translation',
    'native-answer': 'chat',
    'native-sources': 'library',
    _placeholder: 'library',
  }
  return Object.entries(aliases).flatMap(([name, shot]) =>
    ['', '@1x'].map(suffix => ({ params: { name: name + suffix }, props: { shot } })),
  )
}

export const GET: APIRoute = async ({ props }) => {
  const bytes = await readFile(`public/screenshots/de/${props.shot}.webp`)
  return new Response(new Uint8Array(bytes), { headers: { 'Content-Type': 'image/webp' } })
}
