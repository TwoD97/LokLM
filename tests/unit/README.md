# Unit tests

`pnpm test:unit` runs all five unit projects without starting databases, native models or Electron windows.

| Vitest project    | Files                                              | Runtime |
| ----------------- | -------------------------------------------------- | ------- |
| `node`            | `src/{main,preload,shared}/**/*.test.ts`           | Node    |
| `unit`            | `tests/unit/**/*.test.ts`                          | Node    |
| `web`             | `src/renderer/**/*.test.{ts,tsx}`                  | jsdom   |
| `scripts`         | `tests/unit/scripts/**/*.test.mjs`                 | Node    |
| `wizard-frontend` | `installer-wizard/frontend/__tests__/**/*.test.ts` | Node    |

[`vitest.config.ts`](../../vitest.config.ts) defines the mapping. Place new tests alongside their module or with the corresponding service tests in this directory. Race condition tests use controlled promises to avoid depending on machine speed.

```bash
pnpm test:unit
pnpm exec vitest run --project unit tests/unit/query-embedding-cache.test.ts
pnpm exec vitest --project web
```

Renderer tests use the IPC stubs from [`setupTests.ts`](../../src/renderer/src/setupTests.ts). Check errors, delayed responses, cancellation and workspace changes wherever they affect the workflow.

Tests with a real encrypted SQLite database, cryptography or interconnected services belong in [`tests/integration`](../integration/README.md). Vault transactions live under `tests/tx/` and real Electron IPC and native GPU workflows under [`tests/e2e`](../e2e/README.md).
