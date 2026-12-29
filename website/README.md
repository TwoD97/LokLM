# LokLM Website

The LokLM download site is a fully static build using Astro 7 and Tailwind 4.
It has its own pnpm workspace and runs independently of the Electron app.

<a id="loslegen"></a>

## Getting started

```bash
cd website
cp .env.example .env       # Set PUBLIC_INSTALLER_BASE_URL
pnpm install
pnpm dev                   # http://localhost:4321
```

## Scripts

| Script                 | Purpose                                                                                               |
| ---------------------- | ----------------------------------------------------------------------------------------------------- |
| `pnpm dev`             | Start the Astro development server with HMR                                                           |
| `pnpm build`           | Write a production build to `dist/`                                                                   |
| `pnpm preview`         | Serve the contents of `dist/` locally                                                                 |
| `pnpm check`           | Run Astro and TypeScript checks                                                                       |
| `pnpm test`            | Run Vitest unit tests (i18n parity, releases, schema, GitHub, blog)                                   |
| `pnpm test:watch`      | Run Vitest in watch mode                                                                              |
| `pnpm test:coverage`   | Generate a V8 coverage report (80% / 70% thresholds in `vitest.config`)                               |
| `pnpm test:e2e`        | Run Playwright end-to-end tests (home, language switcher, downloads, anchors, accessibility, visuals) |
| `pnpm test:e2e:headed` | Run end-to-end tests in a visible browser                                                             |
| `pnpm lighthouse`      | Generate a Lighthouse report in `.lighthouse/` with the preview server running                        |
| `pnpm ci`              | Run the full pipeline locally (check → coverage → build → e2e)                                        |

<a id="test-ebenen"></a>

## Test coverage

| Level  | Path                          | Coverage                                                                                                                 |
| ------ | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| Unit   | `src/**/*.test.ts`            | `lib/github`, `lib/schema`, `i18n/ui`, `i18n/utils`, `data/releases`, `data/blog`                                        |
| Public | `tests/public-assets.test.ts` | Checks for brand assets, screenshots and robots.txt and rejects 1×1 placeholders                                         |
| Dist   | `tests/dist-smoke.test.ts`    | HTML pages, JSON-LD, canonical URLs and sitemap (skipped if `dist/` is missing)                                          |
| E2E    | `tests/e2e/*.spec.ts`         | German and English smoke tests, LangSwitch, download links, anchor navigation, axe accessibility checks and visual tests |

Visual baselines live in `tests/e2e/visual.spec.ts-snapshots/`.
After intentional design changes, regenerate them with
`pnpm test:e2e --update-snapshots`.

The end-to-end setup builds the site and starts `astro preview` on
`127.0.0.1:4321`. The `ci` script builds the site in advance and reuses
`preview`.

<a id="lighthouse-baseline-desktop-mai-2026"></a>

### Lighthouse baseline (desktop, May 2026)

| Category       | Score |
| -------------- | ----- |
| Performance    | 100   |
| Accessibility  | 93    |
| Best Practices | 100   |
| SEO            | 100   |

These historical scores do not guarantee current performance. Browser tests
now also cover mobile navigation, keyboard access, articles across languages
and guides to checking sources. A full manual accessibility review is still
necessary alongside automated checks.

<a id="struktur"></a>

## Structure

| Path                       | Contents                                              |
| -------------------------- | ----------------------------------------------------- |
| `src/pages/index.astro`    | German homepage (default locale, `/`)                 |
| `src/pages/en/index.astro` | English homepage (`/en/`)                             |
| `src/components/`          | Hero, Features, Download, Nav, Footer, BackgroundFx   |
| `src/layouts/Base.astro`   | Page shell (metadata, background, navigation, footer) |
| `src/content/blog/`        | German and English blog posts (Content Collections)   |
| `src/i18n/ui.ts`           | German and English translation strings                |
| `src/data/releases.ts`     | Version and asset manifest for each platform          |
| `src/styles/global.css`    | Tailwind tokens and component classes                 |

<a id="release-veröffentlichen"></a>

## Publishing a release

1. Build the installer for the Electron app.
2. Upload it to `${PUBLIC_INSTALLER_BASE_URL}/v<version>/<asset>` with
   the matching `.sha256` file alongside it.
3. Update `version`, `releasedAt`, `sizeBytes`, `sha256` and `available`
   in `src/data/releases.ts`.
4. Push to `main`. The GitHub Action builds the site and deploys it via rsync.

The site links to installers hosted elsewhere.

<a id="plattform-verfügbarkeit"></a>

## Platform availability

The site shows release information without installer links or a structured
download URL when the base is absent, a placeholder, or the offline host
`s3.ltwodl.com`. Asset hashes and sizes stay in the manifest.

Before configuring a replacement HTTPS base, verify all available files under
`/v0.7.4/` against the manifest sizes and SHA-256 values, including the
corresponding checksum files. Check the setup payloads and model endpoints
in the [release procedure](../docs/releases/README.md). If restoring the same
host, remove the hostname exclusion in `src/data/releases.ts` after verification
and update the outage tests. Rebuild the static pages. Each asset still needs
`available: true` to produce a download link.

Playwright runs a second local build on port 4322 with a reserved test host
to check the restored installer buttons and checksums without fetching binaries.

OS detection in the download component only adds an “Erkannt für dein System”
(“Detected for your system”) badge to the matching card. Everything still renders without JavaScript.

## CI

| Workflow             | Trigger                                                    | Action                                |
| -------------------- | ---------------------------------------------------------- | ------------------------------------- |
| `checks.yml`         | Pull requests and pushes to branches other than `main`     | Astro check and smoke build           |
| `deploy-website.yml` | Pushes to `main` affecting `website/**`, workflow_dispatch | Build and deploy to Hetzner via rsync |

### Secrets

In the repository settings, go to **Secrets and variables → Actions**.

| Name                        | Value                                                                  |
| --------------------------- | ---------------------------------------------------------------------- |
| `HETZNER_HOST`              | Hostname or IP address (e.g. `loklm.example`)                          |
| `HETZNER_USER`              | SSH user (e.g. `deploy`)                                               |
| `HETZNER_PATH`              | Web root (e.g. `/var/www/loklm`)                                       |
| `HETZNER_SSH_KEY`           | Private key in full PEM format, including BEGIN/END                    |
| `PUBLIC_INSTALLER_BASE_URL` | Base URL such as `https://downloads.loklm.example` (no trailing slash) |

<a id="ssh-key"></a>

### SSH key

```bash
# Generate a deployment key locally without a passphrase
ssh-keygen -t ed25519 -C "loklm-deploy" -f ~/.ssh/loklm_deploy -N ""

# Copy the public key to the server
ssh-copy-id -i ~/.ssh/loklm_deploy.pub deploy@loklm.example

# Store the private key in GitHub as HETZNER_SSH_KEY
cat ~/.ssh/loklm_deploy
```

The `deploy` user only needs write access to the web root. No sudo access is required.

<a id="fallback-manuell"></a>

### Manual fallback

```bash
cd website
pnpm build
rsync -avz --delete dist/ deploy@loklm.example:/var/www/loklm/
```

<a id="nginx-beispiel"></a>

## nginx example

```nginx
server {
  listen 443 ssl http2;
  server_name loklm.example;

  root /var/www/loklm;
  index index.html;

  location / {
    try_files $uri $uri/ $uri.html =404;
  }

  # Cache hashed assets aggressively
  location /assets/ {
    add_header Cache-Control "public, max-age=31536000, immutable";
  }
}

server {
  listen 443 ssl http2;
  server_name downloads.loklm.example;

  root /srv/installers;

  location / {
    autoindex off;
    add_header Cache-Control "public, max-age=31536000, immutable";
  }
}
```

## i18n

Astro's built-in i18n serves the default locale `de` without a prefix (`/`)
and `en` under `/en`. Page metadata and `LangSwitch` use the same pairs of
published pages. If a translation is missing, neither presents the homepage
as a translation. See `src/data/cluster.ts` for audience-specific routes.
Paired blog posts share a `translationKey`.

<a id="produkt--und-inhaltsstrategie-7-oktober-2026"></a>

## Product and content strategy (October 7, 2026)

The site speaks to self-employed professionals, researchers, students and
employees of small businesses who work with their own documents on a personal
computer. It makes no promises about real-time collaboration, centralized
role management or a synchronized team vault.

Official product documentation shows that chat with local documents is already
a feature of this category. [LM Studio](https://lmstudio.ai/docs/app/offline)
describes offline chat and local document search after model download.
[GPT4All LocalDocs](https://docs.gpt4all.io/gpt4all_desktop/localdocs.html)
describes collections, indexing progress and sources.
[AnythingLLM Desktop Assistant](https://docs.anythingllm.com/desktop-assistant/introduction)
describes a context-aware desktop assistant. These sources document features
without comparing performance with LokLM.

Based on those findings, we present LokLM as a personal document workspace
that makes it easy to understand hardware requirements, see where data goes
and open the original source. Use case pages walk through specific tasks
for different professions. The business landing page explains where LokLM
falls short of a team platform.

Two new pairs of articles answer practical questions in German and English.

- How to ask AI about PDFs, check extracted text and OCR, verify sources
  and compare conflicting versions. The guide includes a reusable template
  for source notes.
- How to run local AI with 4 GB of graphics memory. The guide covers download
  size, RAM, VRAM, context, model switching and a procedure for recording
  measurements on your first set of documents.

Search queries such as “PDF KI Quellen prüfen” (“check PDF sources with AI”)
and “local AI 4 GB VRAM” are hypotheses based on these tasks. We have no
measured search volumes or forecasts for rankings or traffic. The content
follows Google's [guidance on helpful content](https://developers.google.com/search/docs/fundamentals/creating-helpful-content)
by focusing on concrete tasks, original examples, traceable sources and
clear limitations. We corrected factual errors in existing articles on
privacy, sources and legal topics while preserving their URLs and original
publication dates. Substantial changes carry the actual revision date.
The site discloses AI assistance and identifies the project as the publisher.

Checks on generated pages cover self-referencing canonical URLs, reciprocal
language links, complete sitemap coverage, RSS URLs and internal links,
including anchors. JSON-LD must match the page. Valid markup alone does
not guarantee a rich result.

After publication, submit `https://loklm.com/sitemap-index.xml` in a verified
Search Console property, inspect selected new URLs and monitor indexing,
queries, impressions and clicks. This requires site owner access. Neither
a successful deployment nor passing tests prove that Google has indexed
the pages. We added no visitor tracking.

The app's priorities remain reliable model downloads and retries after
failures, clear GPU and indexing status, and accurate source and version
checks. RAG can still produce convincing answers when sources conflict.
The site promises citations readers can check themselves. It makes no
claim of automatic source verification. A website release leaves this
RAG acceptance criterion open.

<a id="offene-punkte"></a>

## Open items

- Automate installer builds on Hetzner using cron or a self-hosted runner.
  The ~20 GB artifacts exceed the ~14 GB of disk space on GitHub-hosted runners.
- Add a code signing notice to the UI once we ship signed builds.
