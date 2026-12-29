// Generate a separate crate. Never modify the published bootstrapper or its manifests.
import { readFileSync, writeFileSync, mkdirSync, cpSync } from 'node:fs'
import { resolve, join } from 'node:path'
const root = resolve(import.meta.dirname, '../..')
const source = join(root, 'installer-wizard')
const dest = resolve(process.argv[2])
const frontend = join(dest, 'frontend')
const read = (file) => readFileSync(file, 'utf8')
const write = (file, value) => writeFileSync(join(dest, file), value)
mkdirSync(frontend, { recursive: true })
for (const name of ['src', 'Cargo.toml', 'Cargo.lock', 'build.rs'])
  cpSync(join(import.meta.dirname, name), join(dest, name), { recursive: true })
for (const name of ['icons', 'capabilities'])
  cpSync(join(source, 'src-tauri', name), join(dest, name), { recursive: true })
for (const name of ['styles.css', 'i18n.js', 'tauri-bridge.js'])
  cpSync(join(source, 'frontend', name), join(frontend, name))
cpSync(join(root, 'LICENSE'), join(dest, 'LICENSE'))
cpSync(join(root, 'native/setup-models.json'), join(dest, 'models.json'))
const catalog = JSON.parse(read(join(dest, 'models.json')))
const { app } = JSON.parse(read(join(source, 'src-tauri/tauri.conf.json')))
app.windows[0].title = 'LokLM Native Preview'
app.security.csp =
  "default-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost; img-src 'self' data:"
write(
  'tauri.conf.json',
  JSON.stringify({
    app,
    identifier: 'com.loklm.native.setup',
    productName: 'LokLM Native Setup',
    version: JSON.parse(read(join(root, 'native/desktop/tauri.conf.json'))).version,
    build: { frontendDist: 'frontend' },
    bundle: { active: false, icon: ['icons/icon.ico'] },
  }),
)
function replaceSection(text, start, end, insert = '') {
  const a = text.indexOf(start),
    b = text.indexOf(end, a + start.length)
  if (a < 0 || b < 0) throw Error('Wizard template changed near ' + start)
  return text.slice(0, a) + insert + text.slice(b)
}
let html = read(join(source, 'frontend/index.html'))
html = replaceSection(
  html,
  '<div id="hardware-summary"',
  '</section>',
  read(join(import.meta.dirname, 'models.html')),
)
html = replaceSection(html, '<label class="toggle-row" id="cuda-row"', '</section>', '</div>')
html = replaceSection(
  html,
  '<label class="toggle-row">',
  '</section>',
  read(join(import.meta.dirname, 'options.html')),
)
html = html
  .replaceAll('LokLM Installer', 'LokLM Native Preview')
  .replace('id="install-dir"', 'id="install-dir" readonly')
  .replace('id="choose-dir"', 'id="choose-dir" hidden')
  .replace(
    '<footer class="footer">',
    '<footer class="footer"><button id="recover" class="btn btn-secondary" hidden></button>',
  )
  .replace('id="install-error"', 'id="install-error" role="alert"')
  .replace(
    '<footer class="footer">',
    '<footer class="footer"><button id="cancel" class="btn btn-secondary" hidden></button>',
  )
write('frontend/index.html', html)
write(
  'frontend/styles.css',
  read(join(source, 'frontend/styles.css')) + '\n' + read(join(import.meta.dirname, 'native.css')),
)
let js = read(join(source, 'frontend/renderer.js')).replace(
  'els.installError.hidden = true',
  'failure=null; els.installError.hidden = true; render()',
)
js = replaceSection(
  js,
  'function options()',
  'function applyStaticTranslations()',
  'const files = ' +
    JSON.stringify(catalog) +
    ';\n' +
    read(join(import.meta.dirname, 'native.js')) +
    '\n',
)
js = replaceSection(js, '// Steps that come from the Rust download', '// Re-evaluate scroll state')
js = replaceSection(
  js,
  "  if (active === 'hardware') {",
  '  // Re-apply progress',
  '  renderNative(active)\n',
)
js = replaceSection(js, '    // Hardware page', "    (active === 'options'")
js = replaceSection(js, 'els.chooseDir.addEventListener', 'els.installDir.addEventListener')
js = replaceSection(js, 'els.desktopShortcut.addEventListener', 'els.licenseBody.addEventListener')
js = js
  .replace(
    'els.installError.textContent = err instanceof Error ? err.message : String(err)',
    'failure=String(err)',
  )
  .replace('void window.installer.close()', 'isInstalling ? cancel() : window.installer.close()')
  .replace("els.next.textContent = t('nav.install')", 'els.next.textContent = actionLabel()')
  .replace(
    'setProgress(progressState.key, progressState.percent)',
    'setProgress(progressState.key, progressState.percent,progressState.bytes,progressState.total)',
  )
  .replace(
    '({ step, percent }) => setProgress(step, percent)',
    '({ step, percent, bytes, total }) => setProgress(step, percent, bytes, total)',
  )
js = js.replace(
  "alert('Launch failed: ' + err)",
  "alert(i18n.locale==='de'?'LokLM Native konnte nicht gestartet werden.':'Could not launch LokLM Native.')",
)
write('frontend/renderer.js', js)
