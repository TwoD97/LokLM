# LokLM

**Ask questions about your files, then open the page or line behind an answer.**
LokLM is a desktop app for students reading course notes, teams checking project
plans and developers exploring code. With the bundled models, you can work
offline after setup on Windows, Linux or macOS with a supported GPU.

**Can I install it today?** As of 29 December 2026, there is no working
installer for [Electron v0.7.4](docs/releases/v0.7.4.md). The installer host
`s3.ltwodl.com` does not resolve and the [GitHub release](https://github.com/TwoD97/LokLM/releases/tag/v0.7.4)
has no attached installers. You can [build and test from source](#quickstart).
A [model verification failure](#model-setup) currently blocks a fresh development
launch. The [Rust/Tauri preview](#native-preview) is unreleased.

[Hardware](#requirements) · [Privacy](#sources-and-privacy) ·
[Contributing](#contributing)

<a id="was-du-mit-loklm-machen-kannst"></a>

## What you can do with LokLM

Imagine you have a project plan and several rounds of meeting notes. Which date
did the team actually agree on?

1. **Add your files.** Create a workspace for the project, import the plan as a
   PDF and add the notes. Wait for indexing to finish.
2. **Ask a specific question.** Try “When does the trial run start according to
   the plan? Do the meeting notes give a different date?”
3. **Check the answer.** Click a citation to open the cited PDF page. For
   source code, follow the reference to the relevant line or range of lines.
   Compare the wording in both documents before relying on the date.

A citation helps you check a claim. The model can cite the wrong passage, miss
a contradiction or give an incorrect answer. If the original PDF has changed,
LokLM shows the text it indexed. Check the latest file for updates.

Workspaces accept PDF, DOCX, Markdown, plain text, HTML and source code.
You can also translate documents, draft and revise text, turn notes into
summaries or quizzes, and transcribe audio locally with Whisper. Save a
transcript to a workspace to ask questions about the recording.

Assistant mode brings chat, calendars, tasks and notes together. See
[Assistant & Connections](docs/assistant-connections.md) to connect email
and calendar services through MCP.

<a id="voraussetzungen"></a>

## Requirements

For the **Electron release**, check these before downloading models.

- **System** · Windows 10 or 11 (x64), Linux (x64), or macOS (Intel or Apple silicon).
  Linux needs the Vulkan loader (`libvulkan1`) and a compatible driver. The
  Debian package declares this dependency. The `.run` installer expects it
  to be present already.
- **Memory** · Plan for at least 12 GB of RAM, or 16 GB for Pro. Allow about
  10 GB of free space for the app and models, plus room for build tools and your data.
- **GPU** · Bundled inference requires a supported integrated or dedicated GPU
  with a compatible driver. The language model can split work between GPU and
  CPU. CPU-only inference is disabled. With 4 GB of VRAM, LokLM swaps chat and
  embedding models as needed and disables automatic reranking. Responses can
  take minutes. Fit and speed depend on free memory, model and context length.

<a id="editionen"></a>

## Editions

| Edition  | Chat model | Model download | Intended hardware        |
| -------- | ---------- | -------------- | ------------------------ |
| Lite     | Qwen3.5 4B | ~3.8 GB        | Integrated GPU or better |
| Standard | Qwen3.5 4B | ~4 GB          | Midrange GPU             |
| Pro      | Qwen3.5 9B | ~7 GB          | Dedicated GPU            |

Sizes are rounded decimal totals from the [model manifest](installer-wizard/model-manifest.json),
including speech models. VRAM needs vary.

## Quickstart

Build the Electron app from [main](https://github.com/TwoD97/LokLM/tree/main).
You need Git, **Node.js 24 or newer** and **pnpm 10.33.4** (pinned in
[package.json](package.json)). Use `pnpm.cmd` in Windows PowerShell if needed.

- **Windows** · Use a short checkout path. Have Python and Visual Studio Build
  Tools with the C++ workload available for native dependencies.
- **Ubuntu** · Install the native build dependencies first.

  ```bash
  sudo apt-get install build-essential cmake git python3 libvulkan-dev binutils
  ```

- **macOS** · Install Xcode Command Line Tools, CMake and Git. On Intel Macs,
  install Rust 1.94.0 and Protobuf too. LanceDB 0.30.0 needs a source build
  on Intel Macs and reuses verified output in `out/native-lancedb`.

  ```bash
  rustup toolchain install 1.94.0 --profile minimal
  brew install protobuf
  ```

Clone the repository and install dependencies. The shorter pnpm paths help
Windows builds stay within the MSBuild path limit.

```bash
git clone https://github.com/TwoD97/LokLM.git
cd LokLM
pnpm install --frozen-lockfile --config.virtual-store-dir-max-length=32
pnpm build
```

Check the install log for native rebuild errors even if the command succeeds.
The first Linux or macOS build downloads pinned sources for transcription and
compiles the required tools. Later builds can reuse verified output.

The build produces `out/main`, `out/preload` and `out/renderer`. You can
[run the tests](#contributing) without model files.

### Model setup

The development launcher [checks the model bundle](scripts/dev.mjs) before
opening Electron. Two download problems affect new setups.

- **All editions** need `diarize-embedding.onnx`. The current upstream file
  differs in size and SHA-256 from the [pinned version](installer-wizard/model-manifest.json).
  Verification stops the download. Keep the checksum check enabled.
- **Standard and Pro** also need an embedding model from `s3.ltwodl.com`.

If you already have the matching Lite files from a previous installation,
use these commands to verify the bundle and launch the app.

```bash
pnpm models:lite
pnpm dev --lite
```

The [downloader](scripts/lib/model-provisioning.mjs) checks the repository’s
`models/` directory, looks for matching installed files and resumes interrupted
downloads. Keep `--lite` on future launches. Without it, the default is Standard
on machines with at least 16 GiB of RAM and Lite below that threshold.

<a id="quellen-und-datenschutz"></a>

## Sources and privacy

**Bundled models** process your content locally without external AI APIs or
telemetry. Setup needs internet access to fetch dependencies and model files.

**Ollama is optional.** Choose it separately for chat, embeddings or reranking.
Using a server on another computer requires explicit approval of its address.
The server receives the inputs for each feature you assign to it.

| Feature                                                         | What the selected Ollama server receives                               |
| --------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Chat and [translation](docs/adr/0009-shared-llm-translation.md) | Prompts and context, including retrieved excerpts or text to translate |
| Embeddings                                                      | Document passages during indexing and search queries during retrieval  |
| Reranking                                                       | The query and candidate passages to score                              |

**Optional MCP connections** can contact external email and calendar providers.
Assistant chat shows each proposed call and asks for confirmation before it runs.

**Storage** · LokLM encrypts the vault, workspace databases and generated text.
Vector indexes are encrypted at rest by default. Processing uses a local
plaintext working directory. For nonconfidential collections you can opt into a
permanently unencrypted index. Original files stay in place, unchanged and
outside LokLM’s encryption.

## Native preview

The Rust/Tauri desktop app is **in development**. These two screenshots come
from a Windows test with fictional documents. They show the preview UI.
Work on feature parity with Electron continues. No public preview installer
has been verified.

**Choose the source.** The test selects just one file for the conversation.

![Native preview with only replacement-fixture.md selected in Chat](docs/images/native-sources.webp)

**Follow the citation.** The test asks “What color is stated in the replacement
fixture?” The German answer says violet. Clicking its citation opened the
indexed sentence “Violet source after replacement.”

![Native preview showing the German answer Violett and its clickable source citation](docs/images/native-answer.webp)

[Windows test report](https://github.com/TwoD97/LokLM/blob/469414894f6c733dcf72339c378bfc96dd422c91/docs/migration/NATIVE_PARITY_FOLLOWUP_20261207.md) ·
[Fixture and citation check](https://github.com/TwoD97/LokLM/blob/469414894f6c733dcf72339c378bfc96dd422c91/native/scripts/native-integration.mjs)

## Contributing

Start with the [source setup](#quickstart). You can build and run the unit
suite without downloading models or launching the desktop app.

```bash
pnpm typecheck
pnpm test:unit
```

See the [architecture decisions](docs/adr/), [feature specifications](docs/specs/)
and [release procedure](docs/releases/README.md). Check [open issues](https://github.com/TwoD97/LokLM/issues)
and [pull requests](https://github.com/TwoD97/LokLM/pulls) before picking up work.

<a id="scripts-auswahl"></a>

## Selected scripts

| Script                                   | Purpose                                                           |
| ---------------------------------------- | ----------------------------------------------------------------- |
| `pnpm dev --lite`                        | Verify Lite models, then start Electron and Vite with hot reload  |
| `pnpm build`                             | Build all three production bundles                                |
| `pnpm test`                              | Run all Vitest projects with automatic native runtime selection   |
| `pnpm test:unit`                         | Run unit tests including renderer, installer frontend and scripts |
| `pnpm test:integration` / `pnpm test:tx` | Run integration or transaction tests, respectively                |
| `pnpm test:e2e`                          | Run Playwright end-to-end tests against the built app             |
| `pnpm typecheck`                         | Run `tsc -b` across project references                            |

See [package.json](package.json) for formatting, linting, documentation,
evaluation and platform packaging scripts.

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
