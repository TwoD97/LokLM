# LokLM

**Ask questions about your own documents and check the answers against the originals.**
Click a citation to open the relevant PDF page or line of code. LokLM is a desktop
app that lets you organize files into workspaces, translate documents, draft text,
create quizzes and transcribe audio. Once downloaded, the bundled models run
offline on your computer. They require a supported GPU.

[Download LokLM for Windows, Linux and macOS](https://loklm.com/#download) ·
[Requirements](#requirements) · [Build from source](#quickstart)

<a id="was-du-mit-loklm-machen-kannst"></a>

## What you can do with LokLM

- **Create workspaces** – Keep PDFs, DOCX files, Markdown, plain text, HTML
  and source code in a separate local workspace for each project.
- **Ask about your documents** – Ask “When does the trial run start?” and
  open the linked section of the project plan.
- **Translate and write** – Translate documents with your selected language
  model or get help with phrasing from the writing assistant.
- **Study** – Summarize your materials and test your knowledge with a quiz.
- **Transcribe audio** – Convert recordings to text locally with Whisper,
  then ask questions about the transcript in your workspace.
- **Plan your day** – Use chat, calendars, tasks and notes together in Assistant
  mode. See [Assistant & Connections](docs/assistant-connections.md) to connect
  email and calendar services through MCP.

<!-- TODO: Take screenshots using entirely fictional data in the “Mondgarten” demo workspace.
1. Document list showing “Projektplan.pdf” and “Pflanzzeiten.md”.
2. Chat asking “Wann beginnt der Probebetrieb?” (“When does the trial run start?”) with a clickable citation.
3. Page 2 of “Projektplan.pdf” open with the start date highlighted.
Never show real documents, names, email addresses, local paths or recovery words. -->

<a id="quellen-und-datenschutz"></a>

## Sources and privacy

**Check important claims against the original.** A citation alone does not
guarantee that the linked passage supports the claim. The model can make
mistakes or overlook contradictions.

Once you download the bundled models, they process your data offline without
external AI APIs or telemetry. You can also select Ollama for chat, embeddings
and reranking. To use a server on another computer, you must explicitly approve
its address. LokLM sends content for the features you assign to that server
to the approved address. Translation also uses the selected language model.

Optional MCP connections can contact external email and calendar providers.
Assistant chat shows each proposed call and asks for confirmation before it runs.

LokLM encrypts the vault, workspace databases and generated text. By default,
it encrypts vector indexes at rest and uses a local plaintext working directory
during processing. For nonconfidential collections, you can choose to keep
the vector index unencrypted permanently. Imported originals stay in their
existing locations. LokLM leaves them unchanged and does not encrypt them.

See [docs/adr/](docs/adr/) for architecture decisions and
[docs/specs/](docs/specs/) for feature specifications.

<a id="editionen"></a>

## Editions

| Edition  | Model      | Size    | Target hardware          |
| -------- | ---------- | ------- | ------------------------ |
| Lite     | Qwen3.5 4B | ~3.6 GB | iGPU, at least 12 GB RAM |
| Standard | Qwen3.5 4B | ~4 GB   | Midrange hardware        |
| Pro      | Qwen3.5 9B | ~7 GB   | Dedicated GPU            |

These are download sizes. VRAM requirements vary. Optional features include
document translation using the selected chat model, local audio transcription
(Whisper), and study and productivity tools. With the bundled models, your
content stays on your device.

<a id="voraussetzungen"></a>

## Requirements

- The bundled AI models require a supported integrated or dedicated GPU with
  a compatible driver. CPU-only inference is disabled. The language model can
  split its workload between the GPU and CPU. On GPUs with 4 GB of VRAM, LokLM
  switches between the chat and embedding models as needed and keeps automatic
  reranking disabled. The model, context length and available memory determine
  whether the configuration fits and how fast it runs.
- **Node.js** ≥ 24
- **pnpm** 10 (pinned via `packageManager` in `package.json`)
- You can develop on Windows, Linux or macOS.

On macOS, the native transcription library requires Xcode Command Line Tools,
CMake and Git. On Ubuntu, install the build tools before running `pnpm install`.

```bash
sudo apt-get install build-essential cmake git python3 libvulkan-dev binutils
```

On Intel Macs, the vector database also requires Rust **1.94.0** and Protobuf
(`protoc`). Run these commands before `pnpm install`.

```bash
rustup toolchain install 1.94.0 --profile minimal
brew install protobuf
```

LanceDB 0.30.0 has no prebuilt binary for Intel Macs, so the build compiles
its native library from the commit matching the JavaScript version. This can
take a while the first time. Subsequent builds reuse verified artifacts from
`out/native-lancedb`. Prebuilt app downloads do not require these build tools.

The first build downloads pinned source versions and compiles the library
and the required shader tools. Subsequent runs verify and reuse the existing
build. Prebuilt Linux downloads require the Vulkan loader (`libvulkan1`) and
a compatible GPU driver. The Debian package declares the loader as a dependency.
Install the loader before using the `.run` installer.

## Quickstart

```bash
pnpm install     # Install dependencies and rebuild native modules for Electron
pnpm dev         # Check/download Standard models and start Electron with HMR
pnpm test:unit   # Run all unit tests, including renderer and build scripts
pnpm test        # Run all Vitest projects, including database and vault tests
pnpm build       # Production build → out/{main,preload,renderer}
```

In Windows PowerShell, use `pnpm.cmd` if needed. By default, `pnpm dev` uses
Standard, or Lite on systems with less than 16 GiB of RAM. Select an edition
explicitly with `pnpm dev --lite`, `--standard` or `--pro`. Run `pnpm models:standard`
to download models without launching the app. The downloader verifies checksums
before copying models from a local installation and resumes interrupted downloads.
Translation uses the selected chat model and requires no additional sidecar
(see [ADR-0009](docs/adr/0009-shared-llm-translation.md)).

<a id="scripts-auswahl"></a>

## Selected scripts

| Script                                               | Purpose                                                           |
| ---------------------------------------------------- | ----------------------------------------------------------------- |
| `pnpm dev`                                           | Start Electron and the Vite dev server with HMR                   |
| `pnpm build`                                         | Build all three production bundles                                |
| `pnpm start`                                         | Preview the production build locally                              |
| `pnpm test` / `test:watch`                           | Run all Vitest projects with automatic native runtime selection   |
| `pnpm test:unit`                                     | Run unit tests including renderer, installer frontend and scripts |
| `pnpm test:integration` / `test:tx`                  | Run integration or transaction tests, respectively                |
| `pnpm test:e2e`                                      | Run Playwright end-to-end tests against the built app             |
| `pnpm evals:run` / `evals:sweep`                     | Evaluate retrieval and answer quality (see `tests/evals/`)        |
| `pnpm package:win` / `package:linux` / `package:mac` | Build platform-specific installers                                |
| `pnpm typecheck`                                     | Run `tsc -b` across project references                            |
| `pnpm lint` / `pnpm format`                          | Run ESLint with flat config or Prettier                           |
| `pnpm doc`                                           | Generate TypeDoc documentation in `docs/api/`                     |

See `package.json` for the full list.

<a id="projektstruktur"></a>

## Project structure

| Path                | Contents                                                                |
| ------------------- | ----------------------------------------------------------------------- |
| `src/main/`         | Electron main process (window lifecycle, IPC, services)                 |
| `src/preload/`      | contextBridge facade (`window.api`)                                     |
| `src/renderer/`     | React app (Vite root in `src/renderer/`, source in `src/renderer/src/`) |
| `src/shared/`       | Pure functions shared by the main and renderer processes                |
| `installer-wizard/` | Tauri installer wizard                                                  |
| `website/`          | Download site (Astro)                                                   |
| `docs/adr/`         | Architecture decision records                                           |
| `docs/specs/`       | Feature specifications and design documents                             |
| `tests/`            | Unit, integration, transaction and end-to-end tests plus evaluations    |

## Pre-commit hook

`husky` and `lint-staged` automatically format and lint staged files with
Prettier and `ESLint --fix`, then run `pnpm typecheck` across the project.
The `prepare` script installs the hook during `pnpm install`.

<a id="tech-stack-kurzform"></a>

## Technology stack at a glance

Electron 42 · electron-vite 4 · React 18 · TypeScript 5 strict ·
Vitest 4 · ESLint 9 flat config · Prettier 3 · TypeDoc ·
SQLite with SQLCipher (`better-sqlite3-multiple-ciphers`) · argon2id ·
node-llama-cpp (Qwen3.5 GGUF, BGE-M3 embeddings, BGE reranker).

## Status

LokLM is in active development. See the [release notes](docs/releases/v0.7.4.md)
for **v0.7.4** (Windows, Linux, macOS).

**Query routing (ADR-0003)** checks regular expressions first to select one of
three routes. Only the retrieval route requires fetching chunks.

- `doc_summary` — “fasse Dokument X zusammen” (“summarize document X”) uses
  the cached summary of the entire document as context in place of topK fragments.
- `corpus` — “wie viele / welche Dokumente zu Y” (“how many / which documents
  about Y”) gets an answer directly from the `documents` table without an LLM.
- `retrieval` — the default route. Any unmatched request silently falls back here.

See [ADR-0003](docs/adr/0003-query-routing-und-summary-index.md) for details.

<a id="lizenz"></a>

## License

[MIT](LICENSE)
