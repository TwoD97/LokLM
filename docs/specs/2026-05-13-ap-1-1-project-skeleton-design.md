<a id="ap-11--projekt-skelett--build-pipeline--design"></a>

# AP-1.1 — Project skeleton and build pipeline — Design

**Status:** draft
**Date:** 2026-05-13
**Owner:** Denys
**References:** [LH] Requirements v1.0 §8, [PH] Functional specification v1.1 §2.5, Appendix A, Appendix B
**Effort:** ~8h
**Predecessor:** —
**Successors:** AP-2.1 (Auth), AP-3.x (document import), all subsequent work packages

---

<a id="ziel"></a>

## Goal

Set up a reproducible Electron skeleton and working build pipeline for subsequent work packages (auth, DB, import, indexing, retrieval, chat, settings). Expected results:

- `pnpm dev` launches the app with an empty renderer
- `pnpm test` passes
- `pnpm typecheck`, `pnpm lint`, `pnpm build` and `pnpm doc` run without errors
- Pre-commit hook formats and lints automatically

<a id="kontext"></a>

## Context

The repository already contains partial work from parallel work packages:

- `electron@^42.0.0`, `drizzle-orm`, `@electric-sql/pglite`, `argon2`, `tsx` in `package.json`
- `src/main/db/{database,schema}.ts` — Drizzle DB layer (partly complete, see separate [drizzle-switch-design](2026-05-13-drizzle-switch-design.md) for remaining work)
- `src/main/services/auth/AuthService.ts` — AuthService in progress
- `src/preload/index.ts` — IPC bridge with `window.api.auth.*`
- `src/shared/authHelpers.ts` + `src/shared/passPhraseWords/{de,en}.ts` — Password/passphrase helpers
- `src/main/index.ts` — Empty (missing window lifecycle)
- `drizzle/`, `drizzle.config.ts` — DB migrations
- `docs/specs/`, `docs/work/` — Existing documentation

AP-1.1 preserves the **semantics** of these files. It adds missing skeleton components (build tooling, renderer root, test setup, lint/format/docs pipeline) and implements minimal window lifecycle in `src/main/index.ts`.

<a id="architektur-entscheidungen"></a>

## Architectural decisions

### Build system: `electron-vite`

Appendix B of the functional specification pins `electron-vite ^2.3.0`. One configuration serves three bundles:

| Bundle       | Source          | Target                 | Entry                     | Tsconfig             |
| ------------ | --------------- | ---------------------- | ------------------------- | -------------------- |
| **main**     | `src/main/`     | `out/main/index.js`    | `src/main/index.ts`       | `tsconfig.node.json` |
| **preload**  | `src/preload/`  | `out/preload/index.js` | `src/preload/index.ts`    | `tsconfig.node.json` |
| **renderer** | `src/renderer/` | `out/renderer/`        | `src/renderer/index.html` | `tsconfig.web.json`  |

`pnpm dev` launches all three with HMR (renderer hot reload, main/preload restart on changes).

### Electron version

Appendix B pins Electron 33 while the repository uses Electron 42. **Keep 42** and update the functional specification in v1.2. Risks below cover possible electron-vite 2.3 ↔ Electron 42 incompatibility.

<a id="path-aliase"></a>

### Path aliases

Identical in `electron.vite.config.ts` and both tsconfigs:

- `@main/*` → `src/main/*`
- `@preload/*` → `src/preload/*`
- `@shared/*` → `src/shared/*`
- `@renderer/*` → `src/renderer/src/*`

<a id="typescript-drei-konfigurationen-via-project-references"></a>

### TypeScript: three configurations via project references

**`tsconfig.json` (root, reference hub):**

- `references: [{ path: './tsconfig.node.json' }, { path: './tsconfig.web.json' }]`
- `files: []` — compiles nothing itself
- `compilerOptions`: only `baseUrl` + `paths` (source for ESLint and IDE)

**`tsconfig.node.json` (main + preload + shared + configs):**

- `include`: `src/main/**/*`, `src/preload/**/*`, `src/shared/**/*`, `electron.vite.config.ts`, `vitest.workspace.ts`, `drizzle.config.ts` (TS config files only, `eslint.config.js` excluded from type checking because `allowJs` stays off)
- `target: ES2022`, `module: ESNext`, `moduleResolution: Bundler`
- `strict: true`, `noUncheckedIndexedAccess: true`, `noImplicitOverride: true`, `exactOptionalPropertyTypes: true`, `verbatimModuleSyntax: true`
- `types: ['node', 'electron']`
- `composite: true`, `outDir: '.tsbuildinfo-node'`

**`tsconfig.web.json` (renderer):**

- `include`: `src/renderer/**/*`, `src/shared/**/*`, `src/preload/index.d.ts`
- Same strict settings
- `lib: ['ES2022', 'DOM', 'DOM.Iterable']`, `jsx: 'react-jsx'`
- `types: ['vite/client']` (no `node`)
- `composite: true`, `outDir: '.tsbuildinfo-web'`

`pnpm typecheck` invokes `tsc -b` for both projects in parallel with incremental builds.

### Test setup: Vitest workspaces

**`vitest.workspace.ts`** defines two projects with different environments:

```ts
export default defineWorkspace([
  {
    test: {
      name: 'node',
      include: ['src/main/**/*.test.ts', 'src/preload/**/*.test.ts', 'src/shared/**/*.test.ts'],
      environment: 'node',
    },
  },
  {
    test: {
      name: 'web',
      include: ['src/renderer/**/*.test.{ts,tsx}'],
      environment: 'jsdom',
      setupFiles: ['./src/renderer/src/setupTests.ts'],
    },
  },
])
```

- Co-located tests per Appendix A (`*.test.ts`/`*.test.tsx` alongside the module under test)
- `pnpm test` runs both workspaces
- Coverage via `pnpm test:cov` → `coverage/` (gitignored)
- `setupTests.ts` populates `globalThis.window.api` with no-op stubs so renderer tests run without preload

**Two smoke tests in AP-1.1** verify both pipelines:

1. `src/shared/authHelpers.smoke.test.ts` — imports a pure utility function from `authHelpers.ts` and asserts trivial behavior (node environment)
2. `src/renderer/src/App.smoke.test.tsx` — renders `<App />` with `@testing-library/react` and checks `screen.getByRole('heading', { name: 'LokLM' })` (jsdom environment)

DevDeps: `vitest@^2.1.8`, `@vitest/coverage-v8@^2.1.8`, `jsdom@^25`, `@testing-library/react@^16`, `@testing-library/jest-dom@^6`.

### ESLint: Flat Config v9

**`eslint.config.js`** as the single source:

- Base: `@eslint/js` recommended
- TypeScript: `typescript-eslint@^8` with `recommendedTypeChecked` (uses `tsconfig.json` as project)
- React (limited to `src/renderer/**`): `eslint-plugin-react`, `eslint-plugin-react-hooks@^5` (flat-config ready), `eslint-plugin-react-refresh`
- Globals: `node` for `src/main`, `src/preload`, `src/shared`, root configs and `browser` for `src/renderer`
- `eslint-config-prettier` disables stylistic rules
- Ignored: `out/`, `dist/`, `coverage/`, `drizzle/`, `docs/api/`, `node_modules/`, `.tsbuildinfo*`, `public/`

### Prettier 3

`.prettierrc.json` with project-wide defaults:

```json
{
  "printWidth": 100,
  "singleQuote": true,
  "semi": false,
  "trailingComma": "all"
}
```

`.prettierignore` covers the same paths as ESLint ignores.

### Pre-commit hook (husky + lint-staged)

**`.husky/pre-commit`** runs two stages:

1. `pnpm exec lint-staged` — on staged files:
   - `*.{ts,tsx}`: `prettier --write` → `eslint --fix`
   - `*.{json,md,yml,yaml,css,html}`: `prettier --write`
2. `pnpm typecheck` — `tsc -b` across the project (incremental, typically <5s after first run)

The `prepare` script (`husky`) installs the hook during `pnpm install`.

### TypeDoc

**`typedoc.json`:**

- `entryPoints`: `['src/main/index.ts', 'src/preload/index.ts', 'src/shared/index.ts']`
- `entryPointStrategy: 'expand'` — TypeDoc follows imports
- `out: 'docs/api'`
- `tsconfig: 'tsconfig.node.json'`
- `excludePrivate: true`, `excludeInternal: true`
- Default theme (no tuning in AP-1.1)

AP-1.1 adds a small re-export `src/shared/index.ts` as the TypeDoc entry point (re-exports `authHelpers`).

`docs/api/` is gitignored. Regenerate docs at release time.

<a id="verzeichnis-layout"></a>

### Directory layout

Complete repository structure after AP-1.1:

```
LokLM/
├── electron.vite.config.ts          [new]
├── vitest.workspace.ts              [new]
├── tsconfig.json                    [new — Root, Project References]
├── tsconfig.node.json               [new — main + preload + shared]
├── tsconfig.web.json                [new — renderer]
├── eslint.config.js                 [new — flat config]
├── .prettierrc.json                 [new]
├── .prettierignore                  [new]
├── typedoc.json                     [new]
├── .husky/pre-commit                [new]
├── package.json                     [revised — scripts, devDeps, packageManager]
├── pnpm-lock.yaml                   [regenerated]
├── README.md                        [extended — Quickstart, scripts table]
├── LICENSE                          [existing]
├── .gitignore                       [extended: out/, dist/, coverage/, docs/api/, .vite/, .tsbuildinfo*, models/]
├── drizzle.config.ts                [existing, unchanged]
├── drizzle/                         [existing, unchanged]
├── docs/
│   ├── adr/                         [new, empty + README]
│   ├── specs/                       [existing]
│   ├── work/                        [existing]
│   └── api/                         [new, gitignored]
├── scripts/                         [existing, empty]
├── tests/manual/                    [new — README referencing PH §8.3]
├── public/                          [existing]
└── src/
    ├── main/
    │   ├── index.ts                 [currently empty — add minimal BrowserWindow bootstrap]
    │   ├── env.d.ts                 [existing]
    │   ├── db/                      [existing, untouched]
    │   └── services/
    │       └── auth/AuthService.ts  [existing, untouched]
    ├── preload/
    │   ├── index.ts                 [existing, unchanged]
    │   └── index.d.ts               [existing]
    ├── shared/
    │   ├── index.ts                 [new — TypeDoc entry, re-exports authHelpers]
    │   ├── authHelpers.ts           [existing, unchanged]
    │   └── passPhraseWords/         [existing, unchanged]
    └── renderer/
        ├── index.html               [new]
        └── src/
            ├── main.tsx             [new — React bootstrap]
            ├── App.tsx              [new — minimal content]
            ├── App.smoke.test.tsx   [new]
            ├── setupTests.ts        [new — window.api stubs]
            └── styles.css           [new, minimal]
```

<a id="srcmainindexts-window-lifecycle-ap-11-inhalt"></a>

### `src/main/index.ts` (window lifecycle in AP-1.1)

Minimal bootstrap compatible with AP-2.1. IPC handlers arrive in AP-2.1.

Responsibilities:

- `app.whenReady()` → `createWindow()`
- `BrowserWindow` with `webPreferences.preload` pointing to the preload build and `contextIsolation: true`, `nodeIntegration: false`
- Load Vite dev URL (`process.env.ELECTRON_RENDERER_URL`) in development and `out/renderer/index.html` in production
- `window-all-closed` → quit (except macOS, retaining the standard pattern despite Windows-only requirements)
- `activate` (macOS) → create a new window if needed

On mount, the renderer calls `window.api?.auth?.status()` defensively in try/catch to handle missing auth handlers.

<a id="packagejson-scripts-endstand"></a>

### `package.json` scripts (final)

| Script         | Command                 | Purpose                                      |
| -------------- | ----------------------- | -------------------------------------------- |
| `dev`          | `electron-vite dev`     | Dev server with HMR                          |
| `build`        | `electron-vite build`   | Production build                             |
| `start`        | `electron-vite preview` | Test production build locally                |
| `test`         | `vitest run`            | Run both test workspaces                     |
| `test:watch`   | `vitest`                | Watch mode                                   |
| `test:cov`     | `vitest run --coverage` | Include coverage report                      |
| `lint`         | `eslint .`              | Lint without autofix                         |
| `lint:fix`     | `eslint . --fix`        | Lint with autofix                            |
| `format`       | `prettier --write .`    | Run Prettier across project                  |
| `format:check` | `prettier --check .`    | Prettier check                               |
| `typecheck`    | `tsc -b`                | Type-check both references                   |
| `doc`          | `typedoc`               | API docs → `docs/api/`                       |
| `doc:watch`    | `typedoc --watch`       | Watch docs                                   |
| `prepare`      | `husky`                 | Husky setup                                  |
| `db:generate`  | `drizzle-kit generate`  | [existing]                                   |
| `db:studio`    | `drizzle-kit studio`    | [existing]                                   |
| `db:check`     | `drizzle-kit check`     | [existing]                                   |
| `postinstall`  | `electron-rebuild -f`   | Rebuild native modules for Electron (argon2) |

## Definition of Done

Run **manually** before committing/merging:

1. `pnpm install` completes without errors (including `postinstall: electron-rebuild`)
2. `pnpm dev` opens an Electron window showing `<h1>LokLM</h1>` without console errors
3. `pnpm build` produces `out/main/`, `out/preload/`, `out/renderer/` without errors
4. `pnpm test` passes (both workspaces, ≥2 tests)
5. `pnpm typecheck` passes
6. `pnpm lint` passes
7. `pnpm format:check` passes
8. `pnpm doc` produces `docs/api/index.html`
9. Pre-commit hook: stage a poorly formatted file and attempt a commit → hook formats it

<a id="anhang-a-anpassungen-gehen-ins-pflichtenheft-v12"></a>

## Appendix A updates (functional specification v1.2)

Changes against Appendix A v1.1 to incorporate after AP-1.1:

1. `src/main/services/` may contain subfolders (e.g. `auth/`). AuthService stays under `services/auth/AuthService.ts`
2. `tests/manual/` for PH §8.3 scenarios
3. Extend root configs with `vitest.workspace.ts`, `eslint.config.js`, `.prettierrc.json`, `typedoc.json`
4. Add `docs/adr/` as an empty skeleton
5. `src/shared/index.ts` as TypeDoc entry point
6. `src/main/db/schema.sql` → `schema.ts` (covered by separate Drizzle switch spec, cross-reference only)
7. Electron version: 33 → 42

AP-1.1 leaves these decisions open and records them for AP-12 (documentation).

<a id="risiken--mitigations"></a>

## Risks and mitigations

| #   | Risk                                                                                                                                    | Mitigation                                                                                                                                                            |
| --- | --------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Electron 42 + electron-vite 2.3: electron-vite 2.x was primarily tested against Electron 33. Possible main process ESM incompatibility. | Early implementation gate: blank `electron-vite create` smoke test with Electron 42. If it fails, choose electron-vite 3 beta or revert Electron to 33 at that point. |
| 2   | `@node-rs/argon2` (imported in AuthService) has native bindings requiring a rebuild for Electron's Node version.                        | `electron-rebuild` as devDep and `postinstall` script.                                                                                                                |
| 3   | Some React ESLint plugins still migrating to flat config.                                                                               | Pin exact versions in plan: `typescript-eslint@^8`, `eslint-plugin-react@^7.35`, `eslint-plugin-react-hooks@^5`. Fallback: `@eslint/compat`'s `fixupConfigRules`.     |
| 4   | `pnpm typecheck` in pre-commit can exceed 15s on slower machines.                                                                       | `composite: true` for incremental builds. First run ~10s, subsequent runs <2s. If necessary move typecheck to pre-push.                                               |
| 5   | Renderer smoke test requires `window.api` mock.                                                                                         | `setupTests.ts` populates `globalThis.window.api` with no-op stubs.                                                                                                   |
| 6   | Appendix A lacks `tests/manual/`, conflicting with AP-1.1 wording.                                                                      | Create directory with README, document change for v1.2 specification.                                                                                                 |

<a id="out-of-scope-für-ap-11"></a>

## Out of scope for AP-1.1

- GitHub Actions CI (separate later work package)
- `electron-builder` installer configuration (AP-12 distribution)
- Conventional Commits + commitlint
- VS Code workspace recommendations
- Migration from `src/main/services/auth/` → `services/` (update Appendix A per decision)
- Migration from `schema.sql` → `schema.ts` (covered by separate Drizzle spec)
- Registering IPC handlers (AP-2.1)
- Renderer routing, i18n, UI components (AP-2.x onward)

<a id="dep-liste-ap-11-installiert"></a>

## Dependencies installed by AP-1.1

**dependencies:** `@electric-sql/pglite`, `argon2`, `dotenv`, `drizzle-orm` remain unchanged.

**devDependencies (new, pinned ranges):**

| Package                       | Range   | Role                                                         |
| ----------------------------- | ------- | ------------------------------------------------------------ |
| `electron-vite`               | ^2.3.0  | Build tooling                                                |
| `vite`                        | ^5.4.0  | Transitive via electron-vite, explicitly pinned for lockfile |
| `electron-rebuild`            | ^3.2.9  | Rebuild native modules                                       |
| `typescript`                  | ^5.6.3  | strict mode                                                  |
| `@types/node`                 | ^22     | Node types for main/preload                                  |
| `react`                       | ^18.3.1 | UI                                                           |
| `react-dom`                   | ^18.3.1 | UI                                                           |
| `@types/react`                | ^18.3   | React types                                                  |
| `@types/react-dom`            | ^18.3   | React DOM types                                              |
| `@vitejs/plugin-react`        | ^4.3    | React plugin for renderer build                              |
| `vitest`                      | ^2.1.8  | Test runner                                                  |
| `@vitest/coverage-v8`         | ^2.1.8  | Coverage                                                     |
| `jsdom`                       | ^25     | DOM environment for renderer tests                           |
| `@testing-library/react`      | ^16     | Renderer test utilities                                      |
| `@testing-library/jest-dom`   | ^6      | DOM matchers                                                 |
| `eslint`                      | ^9.15   | Linter                                                       |
| `@eslint/js`                  | ^9.15   | Base ESLint configs                                          |
| `typescript-eslint`           | ^8.16   | TS-ESLint (flat-config)                                      |
| `eslint-plugin-react`         | ^7.37   | React lint rules                                             |
| `eslint-plugin-react-hooks`   | ^5.0    | Hook rules (flat-config ready)                               |
| `eslint-plugin-react-refresh` | ^0.4    | Refresh rules                                                |
| `eslint-config-prettier`      | ^9.1    | Prettier integration                                         |
| `prettier`                    | ^3.3    | Formatter                                                    |
| `husky`                       | ^9.1    | Git hooks                                                    |
| `lint-staged`                 | ^15.2   | Staged file linter                                           |
| `typedoc`                     | ^0.26   | Code documentation                                           |
| `globals`                     | ^15     | ESLint globals set                                           |

**Existing devDeps:** `drizzle-kit`, `electron`, `tsx` stay (Electron version confirmed at ^42.0.0).

Finalize versions in the implementation plan and lock deterministically in `pnpm-lock.yaml`.
