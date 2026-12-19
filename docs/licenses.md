# Third-Party Licenses — LokLM

**Status:** living document
**Last updated:** 2026-05-14
**Project license:** MIT (see [LICENSE](../LICENSE))

---

<a id="zweck"></a>

## Purpose

This file lists **all direct dependencies** of LokLM (production and development), their versions, licenses and copyright holders. It covers:

1. **Attribution** — MIT/BSD/ISC/Apache-2.0 require copyright notices and license text on redistribution.
2. **License compatibility** — Documents compatibility with the project's MIT license (all listed licenses are permissive, GPL-compatible and compatible with MIT distribution).
3. **Project documentation** — The project requires an overview of third-party component licenses.

Transitive dependencies (maintained by the npm/pnpm resolver in `pnpm-lock.yaml`) are **not individually listed** here. Retrieve them reproducibly via `pnpm licenses list` as described in [§ Reproducibility](#reproduzierbarkeit). More than 95% of ~700 transitive packages use MIT/ISC/BSD/Apache-2.0 (compatible). Neither the `dependencies` nor `devDependencies` dependency tree contains copyleft licenses (GPL/AGPL/LGPL/MPL).

<a id="produktions-abhängigkeiten"></a>

## Production dependencies

These packages ship in the Electron bundle and require attribution.

| Package                                                          | Version | License      | Copyright holder       | Role                                                                                                                   |
| ---------------------------------------------------------------- | ------- | ------------ | ---------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| [`@electric-sql/pglite`](https://github.com/electric-sql/pglite) | 0.4.5   | Apache-2.0   | Electric DB Limited    | Local relational DB using WASM Postgres. Supplies the tar dump for encryption.                                         |
| [`argon2`](https://github.com/ranisalt/node-argon2)              | 0.44.0  | MIT          | Ranieri Althoff        | Node bindings for libargon2, the password and recovery passphrase KDF ([ADR-0001](adr/0001-argon2id-password-kdf.md)). |
| [`dotenv`](https://github.com/motdotla/dotenv)                   | 17.4.2  | BSD-2-Clause | Scott Motte / Motdotla | Loads `.env` for development configuration (paths, feature flags). Inactive in production.                             |
| [`drizzle-orm`](https://github.com/drizzle-team/drizzle-orm)     | 0.45.2  | Apache-2.0   | Drizzle Team           | Type-safe SQL builder for PGlite, schema and migrations ([Drizzle spec](specs/database-drizzle.md)).                   |

<a id="stdlib-komponenten-kein-lizenz-eintrag-nötig"></a>

### Standard library components (no license entry required)

Provided by Node.js / Electron under their respective runtime licenses:

- **`node:crypto`** — AES-256-GCM, `randomBytes`, `timingSafeEqual` ([ADR-0002](adr/0002-envelope-encryption-aes-gcm.md))
- **`node:fs/promises`** — Atomic file persistence
- **`node:path`**, **`node:os`** — Path resolution
- **Electron Runtime / Chromium** — Renderer process. Electron MIT, Chromium BSD-3-Clause (attribution via Electron's bundled `LICENSES.chromium.html` in the distribution)

<a id="entwicklungs-abhängigkeiten"></a>

## Development dependencies

These packages **do not ship**. Attribution is optional. We inventory them for audits.

### Build / Bundling

| Package                                                               | Version | License    | Role                                                                       |
| --------------------------------------------------------------------- | ------- | ---------- | -------------------------------------------------------------------------- |
| [`electron`](https://github.com/electron/electron)                    | 42.0.0  | MIT        | Desktop runtime hosting main and renderer.                                 |
| [`electron-vite`](https://github.com/alex8088/electron-vite)          | 2.3.0   | MIT        | Vite-based build tool for three Electron bundles (main/preload/renderer).  |
| [`vite`](https://github.com/vitejs/vite)                              | 5.4.20  | MIT        | Underlying bundler.                                                        |
| [`@vitejs/plugin-react`](https://github.com/vitejs/vite-plugin-react) | 4.7.0   | MIT        | React Fast Refresh and JSX transform for the renderer.                     |
| [`@electron/rebuild`](https://github.com/electron/rebuild)            | 3.7.2   | MIT        | Rebuilds native modules (`argon2`) against Electron's Node ABI.            |
| [`tsx`](https://github.com/privatenumber/tsx)                         | 4.20.6  | MIT        | TypeScript runner for scripts (`scripts/download-models.mjs` equivalents). |
| [`typescript`](https://github.com/microsoft/TypeScript)               | 5.9.3   | Apache-2.0 | TypeScript compiler, `pnpm typecheck` and IDE type checking.               |

### React / Renderer

| Package                                                                  | Version  | License | Role                                       |
| ------------------------------------------------------------------------ | -------- | ------- | ------------------------------------------ |
| [`react`](https://github.com/facebook/react)                             | 18.3.1   | MIT     | Renderer framework.                        |
| [`react-dom`](https://github.com/facebook/react)                         | 18.3.1   | MIT     | React DOM rendering path.                  |
| [`@types/react`](https://github.com/DefinitelyTyped/DefinitelyTyped)     | 18.3.28  | MIT     | TypeScript type definitions.               |
| [`@types/react-dom`](https://github.com/DefinitelyTyped/DefinitelyTyped) | 18.3.7   | MIT     | TypeScript type definitions.               |
| [`@types/node`](https://github.com/DefinitelyTyped/DefinitelyTyped)      | 22.19.19 | MIT     | TypeScript type definitions for Node APIs. |

<a id="tests--qualitätssicherung"></a>

### Testing and quality assurance

| Package                                                                              | Version | License | Role                                       |
| ------------------------------------------------------------------------------------ | ------- | ------- | ------------------------------------------ |
| [`vitest`](https://github.com/vitest-dev/vitest)                                     | 2.1.9   | MIT     | Test runner.                               |
| [`@vitest/coverage-v8`](https://github.com/vitest-dev/vitest)                        | 2.1.9   | MIT     | Coverage reporting via V8 instrumentation. |
| [`@testing-library/react`](https://github.com/testing-library/react-testing-library) | 16.3.2  | MIT     | DOM test utilities for React components.   |
| [`@testing-library/jest-dom`](https://github.com/testing-library/jest-dom)           | 6.9.1   | MIT     | DOM matcher extensions.                    |
| [`jsdom`](https://github.com/jsdom/jsdom)                                            | 25.0.1  | MIT     | Headless DOM for renderer tests.           |

### Linting / formatting / Git hooks

| Package                                                                                     | Version | License | Role                                                  |
| ------------------------------------------------------------------------------------------- | ------- | ------- | ----------------------------------------------------- |
| [`eslint`](https://github.com/eslint/eslint)                                                | 9.39.4  | MIT     | Linter.                                               |
| [`@eslint/js`](https://github.com/eslint/eslint)                                            | 9.39.4  | MIT     | Recommended JS rules.                                 |
| [`typescript-eslint`](https://github.com/typescript-eslint/typescript-eslint)               | 8.46.4  | MIT     | TypeScript integration for ESLint.                    |
| [`eslint-plugin-react`](https://github.com/jsx-eslint/eslint-plugin-react)                  | 7.37.5  | MIT     | React-specific rules.                                 |
| [`eslint-plugin-react-hooks`](https://github.com/facebook/react)                            | 5.2.0   | MIT     | Rules of Hooks validation.                            |
| [`eslint-plugin-react-refresh`](https://github.com/ArnaudBarre/eslint-plugin-react-refresh) | 0.4.21  | MIT     | HMR boundary validation.                              |
| [`eslint-config-prettier`](https://github.com/prettier/eslint-config-prettier)              | 9.1.2   | MIT     | Disables ESLint formatting rules covered by Prettier. |
| [`prettier`](https://github.com/prettier/prettier)                                          | 3.6.2   | MIT     | Code formatter.                                       |
| [`husky`](https://github.com/typicode/husky)                                                | 9.1.7   | MIT     | Git hook manager (`pre-commit`).                      |
| [`lint-staged`](https://github.com/lint-staged/lint-staged)                                 | 15.5.2  | MIT     | Runs linting/formatting on staged files only.         |
| [`globals`](https://github.com/sindresorhus/globals)                                        | 15.16.0 | MIT     | Known global variable sets for ESLint configuration.  |

### DB tooling

| Package                                                      | Version | License | Role                                                       |
| ------------------------------------------------------------ | ------- | ------- | ---------------------------------------------------------- |
| [`drizzle-kit`](https://github.com/drizzle-team/drizzle-orm) | 0.31.10 | MIT     | Migration CLI (`drizzle-kit generate`, `studio`, `check`). |

<a id="dokumentation"></a>

### Documentation

| Package                                            | Version | License    | Role                                                 |
| -------------------------------------------------- | ------- | ---------- | ---------------------------------------------------- |
| [`typedoc`](https://github.com/TypeStrong/TypeDoc) | 0.27.9  | Apache-2.0 | Generates API docs from TSDoc comments (`pnpm doc`). |

<a id="lizenz-cluster-und-pflichten"></a>

## License groups and obligations

| License           | Redistribution conditions                                                                                                                                                      | Project implementation                                                                                                                                                                                    |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **MIT**           | Include copyright notice and license text in every copy or substantial portion.                                                                                                | Ship this file and `node_modules/*/LICENSE` contents in the distribution (electron-builder automatically packages these into `LICENSES.chromium.html` equivalents).                                       |
| **BSD-2-Clause**  | Like MIT, also reproduce the clause list. No additional advertising restriction (BSD-4-Clause).                                                                                | Same as MIT.                                                                                                                                                                                              |
| **ISC**           | Functionally equivalent to MIT in practice, more concise.                                                                                                                      | Same as MIT.                                                                                                                                                                                              |
| **Apache-2.0**    | Copyright notice, license text, `NOTICE` file if upstream supplies one, and notice of modified files (irrelevant here as we modify no Apache-2.0 code). Explicit patent grant. | Apache-2.0 packages: `@electric-sql/pglite`, `drizzle-orm`, `typedoc`, `typescript`. Include any `NOTICE` files in the distribution. Currently PGlite, Drizzle, TypeDoc and TypeScript all lack `NOTICE`. |
| **BSD-3-Clause**  | (Transitive: some Babel/Istanbul packages.) BSD-2-Clause plus a clause prohibiting promotional use of the name without permission.                                             | Same approach.                                                                                                                                                                                            |
| **BlueOak-1.0.0** | (Transitive: minimatch, glob-related.) Permissive, reproduce copyright notices.                                                                                                | Same approach.                                                                                                                                                                                            |

**No copyleft dependencies** in the distribution. The `dotenv` package (BSD-2-Clause) is the only non-MIT production dependency requiring attribution, supplied in the distribution from the `node_modules/dotenv/LICENSE` text.

<a id="reproduzierbarkeit"></a>

## Reproducibility

Manual maintenance is error-prone. Regenerate after every substantial dependency update:

```bash
# Production only (distribution attribution)
pnpm licenses list --prod --long > docs/.licenses-prod.txt

# Everything including transitive development dependencies (full audit)
pnpm licenses list --long > docs/.licenses-all.txt
```

The `.txt` dumps are authoritative. This Markdown file summarizes **direct** packages. If a version bump changes a license (e.g. MIT to Apache-2.0), update the table and review [License groups](#lizenz-cluster-und-pflichten) for new obligations.

## Distribution bundle

Installer builds (`pnpm build` → electron-builder) include a `LICENSES.chromium.html` equivalent and a `node_modules/*/LICENSE` compilation named `licenses.txt` containing full license texts for all bundled packages. This file is the human-readable summary. The bundle contains the legally required full version.

**Open:** Electron Builder configuration is pending (planned for AP-1.x). Until then this file and the unmodified `node_modules/<paket>/LICENSE` files provide attribution.
