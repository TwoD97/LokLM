# End-to-end tests

Playwright controls the **built Electron app**, including the real main process, preload, renderer and IPC. Hiding an Electron window does not turn it into a headless browser. Electron can still run native models that use CPU, RAM and GPU resources. Run native tests one at a time and close other LokLM instances first. Avoid rebuilding during a run because the app loads files from `out/`.

<a id="isolation-und-aufräumen"></a>

## Isolation and cleanup

New specs use [`launchApp`](./helpers/launch.ts). The helper creates a temporary profile and sets `LOKLM_DATA_DIR` to that profile's own `vault` subdirectory. Inherited `LOKLM_DATA_DIR`, `ELECTRON_RUN_AS_NODE` and `ELECTRON_RENDERER_URL` cannot redirect the run to the user's vault or a development server. `restart()` reopens the same test profile. `cleanup()` closes Electron and removes only its own temporary directory. Call `cleanup()` in `finally` or `afterEach` so it runs even when assertions fail.

Windows are hidden by default and background throttling is disabled. To debug with a visible window, use `launchApp({ visible: true })`. Playwright's `--headed` or `test:e2e:headed` alone cannot override this Electron option. Tests share no login state and require no copy of a user's vault.

<a id="befehle"></a>

## Commands

After `pnpm install`, run these commands from the repository root. In PowerShell, `pnpm.cmd` avoids conflicts with blocked PowerShell shims.

```powershell
pnpm.cmd build
pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/accessibility.spec.ts tests/e2e/settings.spec.ts
```

List tests without starting Electron.

```powershell
pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts --list
```

`pnpm test:e2e` builds first and runs the normal specs, excluding captures tagged `@screenshots`. A targeted `pnpm exec playwright test` invocation does **not** build automatically. Use `--grep "Testname"` to filter by test name and `--output out/e2e-review` to preserve other runs' results. Artifacts default to `test-results/` at the repository root. CI also creates `.playwright-report/`. Git ignores both.

<a id="native-opt-ins"></a>

## Native test opt-ins

Each variable enables only the corresponding test. The first seven specs require installed models and a free GPU. The OCR and package smoke tests have separate requirements below.

| Spec                             | Opt-in                                                                                     |
| -------------------------------- | ------------------------------------------------------------------------------------------ |
| `chat-gpu-handoff.spec.ts`       | `LOKLM_NATIVE_CHAT=1`                                                                      |
| `generated-documents.spec.ts`    | `LOKLM_NATIVE_DOCUMENTS=1`                                                                 |
| `indexing-native.spec.ts`        | `LOKLM_TEST_PDF=<absolute path to an approved test PDF>`                                   |
| `native-rag-calibration.spec.ts` | `LOKLM_NATIVE_RAG=1` — see the [calibration README](../evals/native-calibration/README.md) |
| `native-session-restore.spec.ts` | `LOKLM_NATIVE_RESTORE=1` and an explicit `LOKLM_LLM_CONTEXT_SIZE`                          |
| `ollama-native-fallback.spec.ts` | `LOKLM_NATIVE_OLLAMA_FALLBACK=1` and `LOKLM_LLM_CONTEXT_SIZE=4096`                         |
| `session-dialogs.spec.ts`        | `LOKLM_NATIVE_SESSION_DIALOGS=1`                                                           |
| `documents-worker-ocr.spec.ts`   | `LOKLM_NATIVE_DOCUMENTS_OCR=1` — local OCR language data, no models                        |
| `packaged-windows.spec.ts`       | `LOKLM_PACKAGED_EXE=<absolute path to the built LokLM.exe>` — Windows, no models required  |

Run a single GPU test after building.

```powershell
$env:LOKLM_NATIVE_CHAT = '1'
pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/chat-gpu-handoff.spec.ts
Remove-Item Env:LOKLM_NATIVE_CHAT
```

Run only the real chat UI workflow (send, source reader, atomic regeneration, navigation and reopening saved history).

```powershell
$env:LOKLM_NATIVE_CHAT = '1'
pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/chat-gpu-handoff.spec.ts --grep 'chat UI'
Remove-Item Env:LOKLM_NATIVE_CHAT
```

This case uses a fictional text file and two real answers. It limits the whole run to eight minutes and records no recovery words. The JSON attachment contains only timings, synthetic IDs and the UI path used to show sources (`inline` or `provided-footer`). It omits local file paths.

Even without these opt-ins, a normal workflow can load installed models in the background after unlocking. These flags do not disable GPU use globally. Calibration runs use fictional documents and their own output directories. Never overwrite existing DEV/held-out reports or present them as new independent measurements.

<a id="sperren-entsperren-und-gpu-allokation"></a>

### Locking, unlocking and GPU allocation

[`native-session-restore.spec.ts`](./native-session-restore.spec.ts) checks cold start, a normal lock/login cycle and back-to-back lock/login calls. Each cycle must start a new model process with a GPU allocation and at least the requested context. The candidate must accept and actually use eligible allocation hints. The control disables all reuse with `LOKLM_REUSE_GPU_LAYER_PLAN=0`.

Use the same build, an explicit 4K target and separate, previously nonexistent output directories for both runs.

```powershell
$runStamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$env:LOKLM_NATIVE_RESTORE = '1'
$env:LOKLM_LLM_CONTEXT_SIZE = '4096'
try {
  $env:LOKLM_REUSE_GPU_LAYER_PLAN = '0'
  $env:LOKLM_NATIVE_RESTORE_OUTPUT = "out/native-restore-$runStamp-control"
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/native-session-restore.spec.ts --output "out/playwright-restore-$runStamp-control"
  if ($LASTEXITCODE -ne 0) { throw 'Restore-Kontrolllauf fehlgeschlagen' }

  $env:LOKLM_REUSE_GPU_LAYER_PLAN = '1'
  $env:LOKLM_NATIVE_RESTORE_OUTPUT = "out/native-restore-$runStamp-candidate"
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/native-session-restore.spec.ts --output "out/playwright-restore-$runStamp-candidate"
} finally {
  Remove-Item Env:LOKLM_NATIVE_RESTORE, Env:LOKLM_LLM_CONTEXT_SIZE, Env:LOKLM_REUSE_GPU_LAYER_PLAN, Env:LOKLM_NATIVE_RESTORE_OUTPUT -ErrorAction SilentlyContinue
}
```

`restore.json` records separate cold-start and unlock timings, actual model and context plans, and cache events. `app.log` contains process diagnostics. The test compares hashes of all compiled main, worker and preload files before and after the run. Timings include authentication and UI warmup alongside inference. Each arm uses a separate temporary vault. The output directories remain available afterward.

<a id="ollama-ausfall-und-ausstehende-dateidialoge"></a>

### Ollama outage and pending file dialogs

[`ollama-native-fallback.spec.ts`](./ollama-native-fallback.spec.ts) starts its own HTTP server on a free port at `127.0.0.1` and returns 503. It configures only the external chat model name. Real local indexing, GPU fallback, source attribution and answer persistence must still work without an external server, access key or download. The 4K target is mandatory. The test checks the native output limit of 1,024 tokens and that fallback status persists. This additional workflow regression provides no independent held-out quality measurement.

```powershell
$runStamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$env:LOKLM_NATIVE_OLLAMA_FALLBACK = '1'
$env:LOKLM_LLM_CONTEXT_SIZE = '4096'
$env:LOKLM_NATIVE_OLLAMA_FALLBACK_OUTPUT = "out/native-fallback-$runStamp"
try {
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/ollama-native-fallback.spec.ts --output "out/playwright-fallback-$runStamp"
} finally {
  Remove-Item Env:LOKLM_NATIVE_OLLAMA_FALLBACK, Env:LOKLM_LLM_CONTEXT_SIZE, Env:LOKLM_NATIVE_OLLAMA_FALLBACK_OUTPUT -ErrorAction SilentlyContinue
}
```

The output directory must be new. `fallback.json` and `app.log` record timestamps, source and build hashes, the synthetic answer and numeric HTTP budget data.

[`session-dialogs.spec.ts`](./session-dialogs.spec.ts) deliberately keeps native file pickers open. A folder dialog from a session that has since been locked must create nothing after login. Replacing a source after switching libraries must update the originally selected document, even when local document IDs match. This test uses only temporary files.

```powershell
$env:LOKLM_NATIVE_SESSION_DIALOGS = '1'
try {
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/session-dialogs.spec.ts
} finally {
  Remove-Item Env:LOKLM_NATIVE_SESSION_DIALOGS
}
```

<a id="ocr-im-echten-dokumentprozess"></a>

### OCR in the real document process

[`documents-worker-ocr.spec.ts`](./documents-worker-ocr.spec.ts) keeps the app locked and starts only the built document utility process. This CPU test skips model warmup and GPU inference. It requires local `eng.traineddata` and `deu.traineddata` files in `tessdata/` or `LOKLM_TESSDATA_DIR` and an available system font.

```powershell
$env:LOKLM_NATIVE_DOCUMENTS_OCR = '1'
try {
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/documents-worker-ocr.spec.ts
} finally {
  Remove-Item Env:LOKLM_NATIVE_DOCUMENTS_OCR
}
```

The locally generated PDF combines one text page and one scanned page. Two concurrent parsing jobs check page order, recognized facts, chunk page references, progress by request ID and confirmed process exit after shutdown. `ocr.json` contains these synthetic results and build hashes. This test cannot establish general OCR quality for tables, photos or handwriting.

<a id="gebautes-windows-paket"></a>

### Built Windows package

[`packaged-windows.spec.ts`](./packaged-windows.spec.ts) starts the specified packaged app with its shipped Electron fuses. Playwright connects only to Chromium over a local CDP port. It needs no Node inspection, main-process test hooks or `ELECTRON_RUN_AS_NODE`. The test uses its own profile and vault, checks notes, tasks and generated document sources after restart, then checks locking. This persistence test requires no models.

```powershell
$env:LOKLM_PACKAGED_EXE = 'D:\LokLM\release\optimization-smoke\win-unpacked\LokLM.exe'
try {
  pnpm.cmd exec playwright test --config tests/e2e/playwright.config.ts tests/e2e/packaged-windows.spec.ts
} finally {
  Remove-Item Env:LOKLM_PACKAGED_EXE
}
```

Adjust the path to the previously built package. This smoke test covers package startup and persisted features. Installer execution, signing, update installation and model downloads remain outside its scope. All five specs described here explicitly disable screenshots, videos and traces.

<a id="barrierefreiheit-und-sensible-daten"></a>

## Accessibility and sensitive data

[`accessibility.spec.ts`](./accessibility.spec.ts) checks real rendered states with axe, including native color contrast checks, plus keyboard navigation and dialog focus. An automated pass leaves contrast cases marked `incomplete` and full screen reader testing outstanding. JSON attachments contain rule IDs and selectors only, excluding HTML snapshots and field values.

For ordinary workflows, register via the API inside the renderer whenever possible and discard the result there. Never return recovery words to Playwright, log them or store them in screenshots, videos, traces or snapshots. The accessibility and settings specs display no words and explicitly set `trace`, `screenshot` and `video` to `off`. Test the empty recovery form without real words. Before adding reveal tests, inspect failure artifacts too. Global failure recording can expose sensitive screen content. Use only synthetic or explicitly approved document fixtures.

<a id="konventionen-und-grenzen"></a>

## Conventions and limits

- Name specs `*.spec.ts`. Vitest uses `*.test.ts` or `*.test.tsx`.
- Prefer roles and labels. Stable container selectors are acceptable for layout or clearly bounded components.
- Check errors, delayed responses, navigation and persistence. Poll time-dependent assertions instead of adding long fixed waits.
- Successful UI tests cannot establish model quality or performance gains. Use separate native calibrations for those. The installer, signing, updates, power consumption and full platform coverage require additional checks.
