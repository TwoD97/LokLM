const fs = require('node:fs')
const { createRequire } = require('node:module')
const { join } = require('node:path')

const config = JSON.parse(fs.readFileSync(process.argv[1], 'utf8'))
const load = createRequire(join(config.root, 'package.json'))
const bytes = fs.readFileSync(config.audio)
const samples = bytes.byteOffset % 4
  ? new Float32Array(Uint8Array.from(bytes).buffer)
  : new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4)

function clock(value) {
  const match = /^(\d+):(\d\d):(\d\d)[.,](\d{1,3})$/.exec(String(value).trim())
  return match ? 3600 * Number(match[1]) + 60 * Number(match[2]) + Number(match[3]) + Number(match[4].padEnd(3, '0')) / 1000 : NaN
}

async function run() {
  if (config.diarize) {
    const { OfflineSpeakerDiarization } = load('sherpa-onnx-node')
    const engine = new OfflineSpeakerDiarization({
      segmentation: { pyannote: { model: config.segmentation }, numThreads: config.threads, provider: 'cpu' },
      embedding: { model: config.embedding, numThreads: config.threads, provider: 'cpu' },
      clustering: { numClusters: config.speakers || -1, threshold: 0.5 },
      minDurationOn: 0.2,
      minDurationOff: 0.5,
    })
    return engine.process(samples).map(turn => ({ start: turn.start, end: turn.end, speaker: turn.speaker }))
  }
  const { transcribe } = load('@kutalia/whisper-node-addon')
  const { transcription } = await transcribe({
    pcmf32: samples,
    model: config.model,
    language: config.language,
    translate: config.translate,
    n_threads: config.threads,
    no_prints: true,
    comma_in_time: false,
    use_gpu: false,
    progress_callback: value => fs.writeFileSync(config.progress, String(value)),
  })
  return transcription.flatMap(row => {
    if (!Array.isArray(row) || row.length < 3) return []
    const [start, end] = row.slice(0, 2).map(clock)
    const text = String(row[2]).trim()
    return Number.isFinite(start) && Number.isFinite(end) && end >= start && text ? [{ start, end, text }] : []
  })
}

run().then(result => fs.writeFileSync(config.output, JSON.stringify(result)), err => {
  console.error(String(err))
  process.exitCode = 1
})
