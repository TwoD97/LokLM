// Native-only page controls. App and shortcut locations follow the per-user NSIS payload.
const byId = (id) => document.getElementById(id)
const labels = {
  en: {
    title: 'Choose your local models',
    copy: 'Reuse verified files from a folder or download missing files. Clear any selection to set it up later.',
    roles: ['Chat', 'Document search', 'Re-ranking'],
    browse: 'Choose folder',
    gpu: 'The app checks your GPU on first start. Without a suitable GPU you can still use notes and tasks.',
    links: 'Desktop and Start menu shortcuts',
    linksHint: 'Add shortcuts for LokLM Native Preview.',
    maintenance:
      'Run this setup again to update or repair. Uninstall from Windows Installed apps and choose whether to keep your data.',
    intro:
      'Let’s install LokLM Native Preview in your Windows user folder. Your existing LokLM app and its data will stay just as they are.',
    location: 'Where LokLM will be installed',
    models: 'Models',
    cancel: 'Pause',
    verify: 'Checking files and available space…',
    repair: 'Update or repair the existing installation',
    errors: {
      running: 'Close LokLM Native Preview before continuing.',
      checksum: 'Checksum mismatch. Check the source files and retry.',
      disk: 'Not enough free space. Free space and retry.',
      network:
        'Download interrupted. Reconnect and retry to resume, or go back to choose local files.',
      cancelled: 'Paused. Start again to resume.',
      payload: 'The native package could not be verified.',
      failed: 'Setup failed. Close the native app, check folder permissions and try again.',
    },
  },
  de: {
    title: 'Lokale Modelle auswählen',
    copy: 'Geprüfte Dateien aus einem Ordner verwenden und fehlende herunterladen. Entferne das Häkchen, um ein Modell später einzurichten.',
    roles: ['Chat', 'Dokumentsuche', 'Trefferprüfung'],
    browse: 'Ordner wählen',
    gpu: 'Beim ersten Start prüft die App deine GPU. Ohne passende GPU bleiben Notizen und Aufgaben verfügbar.',
    links: 'Verknüpfungen auf dem Desktop und im Startmenü',
    linksHint: 'Verknüpfungen für LokLM Native Preview erstellen.',
    maintenance:
      'Für ein Update oder eine Reparatur starte das Setup erneut. Unter „Installierte Apps“ kannst du die App entfernen und entscheiden, ob deine Daten erhalten bleiben.',
    intro:
      'Wir installieren LokLM Native Preview in deinem Windows-Benutzerordner. Wenn du LokLM schon nutzt, bleiben deine App und deine Daten so, wie sie sind.',
    location: 'Hier wird LokLM installiert',
    models: 'Modelle',
    cancel: 'Pausieren',
    verify: 'Dateien und Speicherplatz werden geprüft …',
    repair: 'Vorhandene Installation aktualisieren oder reparieren',
    errors: {
      running: 'Schließe LokLM Native Preview, bevor du fortfährst.',
      checksum: 'Prüfsumme falsch. Quelldateien prüfen und erneut versuchen.',
      disk: 'Zu wenig freier Speicherplatz. Platz schaffen und erneut versuchen.',
      network:
        'Download unterbrochen. Verbindung prüfen und fortsetzen oder einen lokalen Ordner wählen.',
      cancelled: 'Pausiert. Zum Fortsetzen erneut starten.',
      payload: 'Das native Paket konnte nicht geprüft werden.',
      failed:
        'Setup fehlgeschlagen. Native App schließen, Ordnerrechte prüfen und erneut versuchen.',
    },
  },
}
for (const [lang, n] of Object.entries(labels)) {
  const d = window.LokLMI18n.DICT[lang]
  d.native = n
  d.brand.title = lang === 'de' ? 'LokLM Native installieren' : 'Install LokLM Native'
  d.brand.copy =
    lang === 'de'
      ? 'In wenigen Schritten kannst du mit deinen Dokumenten arbeiten.'
      : 'Get ready to work with your documents in a few steps.'
  d.welcome.copy = n.intro
  d.welcome.title = 'LokLM Native Preview'
  d.welcome.feature_appstyle_desc = n.links
  d.steps.hardware = d.hardware.kicker = n.models
  d.hardware.title = n.title
  d.hardware.copy = n.copy
  d.options.title = n.location
  d.nav.launch = lang === 'de' ? 'LokLM Native starten' : 'Launch LokLM Native'
  d.finish.title = d.finish.title.replace('LokLM', 'LokLM Native Preview')
  d.finish.autostart = n.models
  d.progress.verify = n.verify
}
const choices = files.map((file) => {
  const row = document.createElement('label')
  row.className = 'toggle-row'
  row.innerHTML = '<input type="checkbox" checked><span><strong></strong><small></small></span>'

  byId('models').append(row)
  return row.querySelector('input')
})
function amount(bytes) {
  const gb = bytes >= 1e9
  return (
    new Intl.NumberFormat(i18n.locale, { maximumFractionDigits: gb ? 1 : 0 }).format(
      bytes / (gb ? 1e9 : 1e6),
    ) + (gb ? ' GB' : ' MB')
  )
}
const local = () => labels[i18n.locale]
let failure = null
const cancel = () => window.__TAURI__.core.invoke('cancel')
byId('cancel').onclick = cancel
byId('browse').onclick = async () => {
  const path = await window.installer.chooseDir(byId('folder').value)
  if (path) byId('folder').value = path
}
function options() {
  return {
    folder: byId('folder').value,
    selected: choices.map((c) => c.checked),
    shortcuts: byId('shortcuts').checked,
    language: i18n.locale,
  }
}
function renderNative(active) {
  const n = local()
  choices.forEach((c, i) => {
    c.parentElement.querySelector('strong').textContent = n.roles[i]
    const { filename, sizeBytes } = files[i]
    c.parentElement.querySelector('small').textContent = filename + ' · ' + amount(sizeBytes)
  })
  byId('folder').placeholder =
    i18n.locale === 'de' ? 'Optionaler Modellordner' : 'Optional model folder'
  const selected = n.roles.filter((_, i) => choices[i].checked).join(', ') || '—'
  els.installDirHint.textContent = installerState.existingInstallDir ? n.repair : n.location
  els.installSummary.textContent = [
    els.installDirHint.textContent,
    els.installDir.value,
    selected,
  ].join(' · ')
  els.finishDir.textContent = els.installDir.value
  els.finishShortcuts.textContent = options().shortcuts ? n.links : t('finish.shortcutsNone')
  els.finishAutostart.textContent = selected
  byId('cancel').textContent = n.cancel
  byId('cancel').hidden = !isInstalling || progressState.key === 'copying-files'
  els.titlebarClose.disabled = isInstalling
  renderInstall(active)
}
const german = () => i18n.locale === 'de'
function problem() {
  const de = german()
  const retry = de ? 'Erneut versuchen' : 'Try again'
  const resume = de ? 'Download fortsetzen' : 'Resume download'
  return (
    {
      network: de
        ? [
            'Verbindung unterbrochen',
            'Der Download wurde unterbrochen. Deine bisherigen Downloads bleiben erhalten. Prüfe deine Verbindung oder wähle einen Ordner mit den Modellen.',
            resume,
          ]
        : [
            'Connection lost',
            'The download stopped. Completed files and partial downloads are saved. Reconnect or choose a folder with the models.',
            resume,
          ],
      disk: de
        ? [
            'Zu wenig Speicherplatz',
            'Auf dem Laufwerk für die Installation fehlt Platz. Deine Downloads bleiben erhalten. Gib Speicherplatz frei und lass ihn erneut prüfen.',
            'Speicherplatz prüfen',
          ]
        : [
            'More space needed',
            'The installation drive is too full. Your downloads are saved. Free up some space and check again.',
            'Check space again',
          ],
      checksum: de
        ? [
            'Datei konnte nicht bestätigt werden',
            'Die Prüfsumme stimmt nicht. Wir verwenden die fehlerhafte Datei nicht. Geprüfte Modelle bleiben erhalten. Wähle einen anderen Ordner oder lade die Datei erneut.',
            'Erneut herunterladen',
          ]
        : [
            'File verification failed',
            'The checksum did not match. The damaged file will not be used. Verified models are saved. Choose another folder or download the file again.',
            'Download again',
          ],
      cancelled: de
        ? [
            'Installation pausiert',
            'Du hast die Installation angehalten. Deine Auswahl und die bisherigen Downloads bleiben erhalten. Du kannst jetzt oder später fortfahren.',
            'Fortsetzen',
          ]
        : [
            'Installation paused',
            'You paused setup. Your choices and downloads are kept here. You can continue now or resume the downloads later.',
            'Resume',
          ],
    }[failure] || [
      de ? 'Installation unterbrochen' : 'Setup interrupted',
      local().errors[failure] || local().errors.failed,
      retry,
    ]
  )
}
function actionLabel() {
  if (isInstalling) return german() ? 'Installation läuft …' : 'Installing…'
  return failure ? problem()[2] : t('nav.install')
}
function renderInstall(active) {
  const showError = active === 'install' && !!failure
  document.querySelector('[data-page="install"] h2').textContent = showError
    ? problem()[0]
    : isInstalling
      ? german()
        ? 'LokLM wird eingerichtet'
        : 'Setting up LokLM'
      : t('install.title')
  document.querySelector('.progress-shell').hidden = !isInstalling
  els.installSummary.hidden = showError
  if (showError) els.installError.textContent = problem()[1]
  byId('recover').hidden = !showError || !['network', 'disk', 'checksum'].includes(failure)
  byId('recover').textContent =
    failure === 'disk' ? (german() ? 'Platz schaffen' : 'Free up space') : local().browse
}
byId('recover').onclick = async () => {
  if (failure === 'disk') {
    try {
      await window.__TAURI__.core.invoke('storage_settings')
    } catch {
      els.installError.textContent += german()
        ? ' Öffne Einstellungen → System → Speicher.'
        : ' Open Settings → System → Storage.'
    }
  } else {
    pageIndex = pages.indexOf('hardware')
    failure = null
    els.installError.hidden = true
    render()
    await byId('browse').onclick()
  }
}
function setProgress(key, percent, bytes = 0, total = 0) {
  progressState = { key, percent, bytes, total }
  byId('cancel').hidden = !isInstalling || ['copying-files', 'done'].includes(key)
  els.progressFill.style.width = percent + '%'
  const [event, model] = key.split(':')
  const de = german()
  els.progressModel.hidden = !model
  const label =
    event === 'model-progress'
      ? de
        ? 'Modelle herunterladen'
        : 'Downloading models'
      : event === 'copying-files'
        ? de
          ? 'App installieren'
          : 'Installing the app'
        : local().verify
  els.progressLabel.textContent = label + ' · ' + percent + (de ? ' % insgesamt' : '% overall')
  if (model)
    els.progressModel.textContent =
      model +
      ' · ' +
      (event === 'model-skip'
        ? de
          ? 'Geprüft'
          : 'Verified'
        : amount(bytes) + (de ? ' von ' : ' of ') + amount(total))
}
