const fs = require('node:fs')
const { createRequire } = require('node:module')
const { dirname, join } = require('node:path')
const { pathToFileURL } = require('node:url')

const config = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))
const load = createRequire(join(config.root, 'package.json'))

async function run() {
  const tess = load('tesseract.js')
  const core = createRequire(load.resolve('tesseract.js')).resolve('tesseract.js-core/package.json')
  const worker = await tess.createWorker('deu+eng', 1, {
    langPath: join(config.root, 'tessdata'),
    gzip: false,
    errorHandler: error => { throw new Error(String(error)) },
    cacheMethod: 'none',
    corePath: dirname(core),
    workerPath: join(dirname(load.resolve('tesseract.js/package.json')), 'src', 'worker-script', 'node', 'index.js'),
  })
  let task
  try {
    const recognize = async image => (await worker.recognize(image)).data.text.trim()
    const normalizeImage = bytes => load('sharp')(bytes, { limitInputPixels: 24_000_000 })
      .rotate().resize(4000, 4000, { fit: 'inside', withoutEnlargement: true }).png().toBuffer()
    if (config.format === 'image') {
      return [[1, await recognize(await normalizeImage(fs.readFileSync(config.input)))]]
    }
    if (config.format === 'docx') {
      const mammoth = load('mammoth')
      const images = []
      const convertImage = mammoth.images.imgElement(async image => {
        if (images.length >= 50) return { src: '' }
        const index = images.push(null) - 1
        images[index] = await image.readAsBuffer().catch(() => null)
        return { src: images[index] ? 'loklm-ocr:' + index : '' }
      })
      const { value } = await mammoth.convertToMarkdown(
        { buffer: fs.readFileSync(config.input) }, { convertImage, externalFileAccess: false })
      const text = []
      for (const data of images) {
        const image = data ? await normalizeImage(data).catch(() => null) : null
        text.push(image ? await recognize(image) : '')
      }
      const markdown = value.replace(/!\[[^\]]*\]\(loklm-ocr:(\d+)\)/g, (_, id) => {
        return text[id] ? '\n\n' + text[id] + '\n\n' : ''
      }).replace(/!\[[^\]]*\]\([^)]*\)|\n{3,}/g, match => match.startsWith('!') ? '' : '\n\n')
      return [[1, markdown]]
    }
    if (config.format !== 'pdf') throw new Error('Unsupported OCR input format')
    const canvas = load('@napi-rs/canvas')
    globalThis.DOMMatrix ??= canvas.DOMMatrix
    globalThis.ImageData ??= canvas.ImageData
    globalThis.Path2D ??= canvas.Path2D
    const engine = await import(pathToFileURL(load.resolve('pdfjs-dist/legacy/build/pdf.mjs')))
    class CanvasFactory {
      create(width, height) {
        const surface = canvas.createCanvas(width, height)
        return { canvas: surface, context: surface.getContext('2d') }
      }
      reset(surface, width, height) {
        surface.canvas.width = width
        surface.canvas.height = height
      }
      destroy(surface) {
        surface.canvas.width = surface.canvas.height = 0
        surface.canvas = surface.context = null
      }
    }
    task = engine.getDocument({
      CanvasFactory,
      isImageDecoderSupported: false,
      isOffscreenCanvasSupported: false,
      data: new Uint8Array(fs.readFileSync(config.input)),
      isEvalSupported: false,
      disableFontFace: true,
      useSystemFonts: false,
      disableAutoFetch: true,
      enableXfa: false,
      stopAtErrors: true,
    })
    const pdf = await task.promise
    const pages = []
    if (pdf.numPages > 100) throw new Error('PDF exceeds the OCR page limit')
    for (let number = 1; number <= pdf.numPages; number++) {
      const page = await pdf.getPage(number)
      const layer = (await page.getTextContent()).items
        .map(item => item.str ? item.str + (item.hasEOL ? '\n' : ' ') : '').join('').trim()
      if (layer.length >= 16) {
        pages.push([number, layer])
        page.cleanup()
        continue
      }
      const unit = page.getViewport({ scale: 1 })
      const viewport = page.getViewport({ scale: Math.min(300 / 72, 4000 / Math.max(unit.width, unit.height)) })
      const image = canvas.createCanvas(Math.ceil(viewport.width), Math.ceil(viewport.height))
      await page.render({ canvasContext: image.getContext('2d'), viewport }).promise
      pages.push([number, await recognize(image.toBuffer('image/png')) || layer])
      page.cleanup()
    }
    return pages
  } finally {
    await task?.destroy()
    await worker.terminate()
  }
}
run().then(result => fs.writeFileSync(config.output, JSON.stringify(result)), err => {
  console.error(String(err))
  process.exitCode = 1
})
