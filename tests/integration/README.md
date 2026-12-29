<a id="integrationstests"></a>

# Integration tests

Integration tests connect multiple modules and verify that they work together as expected. Everything runs in-process under Vitest without an Electron window or Playwright browser.

<a id="wann-ein-test-hier-reingehört"></a>

## When a test belongs here

- It instantiates more than one project module (e.g. `AuthService` _and_ `Database`).
- It uses real cryptography or encrypted SQLite databases without Electron IPC.
- It needs a temporary directory for filesystem operations.

Tests of the full vault round trip on disk belong in `tests/tx/vault/`. Tests that exercise Electron IPC belong in `tests/e2e/`.

<a id="konventionen"></a>

## Conventions

- Use `*.test.ts` filenames. The `integration` project in `vitest.config.ts` picks them up.
- Remove temporary paths in `afterEach`.
- Avoid global singletons. Give each test a fresh `AuthService` and its own temporary directory.

<a id="native-modelle-ausdrücklich-aktivieren"></a>

## Opting in to native models

`pnpm test:integration` and `pnpm test:tx` automatically select the runtime that matches the installed SQLite binding, either Node or Electron in Node mode. They open no windows and rebuild no native modules, so `pnpm dev` still works afterward. Override the selection with `LOKLM_TEST_RUNTIME=node` or `LOKLM_TEST_RUNTIME=electron` if necessary.

The four older GGUF suites (`embedding-backfill`, `retrieval-pipeline`, `retrieval-corpus-e2e`, `qa-answer`) require `LOKLM_NATIVE_INTEGRATION=1` **and** the model files. A local model cache alone should never turn a normal database test run into several minutes of inference.

```powershell
$env:LOKLM_NATIVE_INTEGRATION = '1'
pnpm.cmd test:integration tests/integration/retrieval-pipeline.test.ts
Remove-Item Env:LOKLM_NATIVE_INTEGRATION
```

These older tests use an in-process model adapter. The separate native Electron suite under `tests/e2e/` checks the app's GPU resource management. Model runs require exclusive access to the hardware. The default run leaves these model tests disabled.

<a id="beispiel"></a>

## Example

[`auth-flow.test.ts`](./auth-flow.test.ts) covers the full `AuthService` happy path through registration, status, locking and login without asserting a disk round trip. Use it as a template for passphrase resets or lockout after 5 failed attempts.
