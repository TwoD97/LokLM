# Tests

Start here to find out _what_ LokLM tests cover, _where_ they live and _how_ to run them.

The test pyramid has five automated levels, from fast, isolated checks to slower, more realistic tests. The table also includes manual tests.

| Level               | Directory / convention | Runner     | Coverage                                                                      |
| ------------------- | ---------------------- | ---------- | ----------------------------------------------------------------------------- |
| Unit                | `src/**/*.test.ts(x)`  | Vitest     | Individual functions and components without external dependencies.            |
| Integration         | `tests/integration/`   | Vitest     | Multiple modules together in one process without an Electron window.          |
| Transactional DB    | `tests/tx/db/`         | Vitest     | Database operations with `BEGIN/ROLLBACK` isolation per test.                 |
| Transactional vault | `tests/tx/vault/`      | Vitest     | Full vault round trip from registration through dump, encryption and loading. |
| End-to-end          | `tests/e2e/`           | Playwright | Built Electron app with real main↔renderer IPC.                               |
| Manual              | `tests/manual/`        | Human      | Step-by-step checks in a running app.                                         |

Quality evaluations run separately.

| Category            | Directory      | Runner                 | Evaluation                                                           |
| ------------------- | -------------- | ---------------------- | -------------------------------------------------------------------- |
| Quality evaluations | `tests/evals/` | tsx + Ollama/Anthropic | Compare embedders, rerankers and chunkers on synthetic Q→A datasets. |

## Scripts

| Command                    | Purpose                                                                     |
| -------------------------- | --------------------------------------------------------------------------- |
| `pnpm test`                | Run all automated Vitest levels (unit + integration + transactional).       |
| `pnpm test:watch`          | Run Vitest in watch mode for local development.                             |
| `pnpm test:cov`            | Run Vitest with a coverage report (v8).                                     |
| `pnpm test:e2e`            | Build the app automatically and run Playwright end-to-end tests against it. |
| `pnpm test:e2e:headed`     | Run the same tests with a visible window for local debugging.               |
| `pnpm test:all`            | Run the full local suite, Vitest followed by Playwright.                    |
| `pnpm evals:generate`      | Generate a synthetic quality evaluation dataset from the sample documents.  |
| `pnpm evals:run`           | Run pipeline configurations against the latest dataset and write a report.  |
| `pnpm evals:build-library` | Build a distractor library for scale tests (`-- --size tiny/small/...`).    |
| `pnpm evals:scale`         | Report quality, latency and memory use at every library size.               |

Manual tests have no runner. Follow the Markdown instructions in `tests/manual/` step by step in the running app.

<a id="konventionen"></a>

## Conventions

- The workspace configuration depends on the filenames `*.test.ts` for Vitest and `*.spec.ts` for Playwright end-to-end tests.
- Keep unit tests _next to_ their modules (`Foo.ts` → `Foo.test.ts`). Do not move them into a separate directory.
- Integration and transactional tests live under `tests/` to indicate that they combine multiple modules.
- End-to-end tests use the `out/` build. Without `pnpm build`, they may fail or test an outdated version.
- Each test should clean up its temporary directories, close PGlite instances and terminate the Electron app.

<a id="was-wo-getestet-wird"></a>

## Coverage by level

The following matrix maps each area of the code to its intended test levels.

| Area                             | Unit | Integration | Tx-DB | Tx-Vault | e2e | Manual |
| -------------------------------- | :--: | :---------: | :---: | :------: | :-: | :----: |
| `shared/authHelpers`             | ✓    |             |       |          |     |        |
| `main/services/auth/AuthService` | ✓    | ✓           |       | ✓        |     | ✓      |
| `main/db/database`               | ✓    | ✓           | ✓     |          |     |        |
| Renderer components              | ✓    |             |       |          | ✓   | ✓      |
| Main↔Preload↔Renderer IPC        |      | ✓           |       |          | ✓   | ✓      |
| Vault file on disk               |      |             |       | ✓        | ✓   | ✓      |
| Hardware/OS specifics            |      |             |       |          |     | ✓      |

A ✓ means at least one test at that level touches the area. The matrix need not be exhaustive. Overlap across levels is intentional.

<a id="zuständigkeit"></a>

## Ownership

Denys owns the test strategy, coverage, test writing and maintenance, and manual execution. Add small unit tests alongside new modules as you implement them.

The responsibilities include the following.

- **Unit tests** — Build broad coverage and add targeted tests as modules are written.
- **Integration and transactional tests** — Maintain the full suite, including authentication.
- **End-to-end tests** — Write one spec per new user flow.
- **Manual tests** — Run at least before every release and record results in the corresponding Markdown files.
- **Quality evaluations** — Build datasets, maintain configurations and run comparisons.

<a id="test-ebenen-im-überblick"></a>

## Test locations at a glance

- Unit tests → `src/**/*.test.ts`
- Integration tests → `tests/integration/`, `tests/tx/`
- Manual test scenarios → `tests/manual/`
- Acceptance/system tests → `tests/e2e/`
