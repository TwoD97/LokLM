<a id="transaktionale-vault-tests"></a>

# Transactional vault tests

This level tests the full vault round trip. Register and populate the in-memory DB. Then `lock()` writes the encrypted snapshot file, a new `AuthService` reads it, and `login()` decrypts the DEK. The database contents should be available again.

“Transactional” means each test completes a self-contained round trip and guarantees that it leaves no state on the filesystem.

<a id="warum-getrennt-vom-integration-layer"></a>

## Why these tests run separately

Integration tests exercise logic and ideally keep the vault off disk. Here we deliberately test disk operations.

- Write and read `loklm.vault`.
- Pass the AES-GCM header and body through the pipeline.
- Reconstruct the vault with a _new_ `AuthService` to simulate an app restart.

Several Argon2 derivations per test and heavy I/O make these tests too slow for the fast integration suite.

<a id="konventionen"></a>

## Conventions

- Give each test its own temporary userData directory and remove it in `afterEach`.
- Never share state between tests.
- Keep the production Argon2 cost (64 MiB, 3 iterations) to match the real app.

<a id="beispiel"></a>

## Examples

[`round-trip.test.ts`](./round-trip.test.ts) covers the happy path. Register with the German word list, lock, create a new AuthService and log in with the password. Status should show "unlocked" and the same displayName.

[`crash-resilience.test.ts`](./crash-resilience.test.ts) covers corruption. The app writes a byte-for-byte copy to `loklm.vault.bak`. If the primary file is missing or corrupt, it falls back to the .bak and repairs the primary on the next save. If both are corrupt, it reports a clean error. Changing the password also refreshes the .bak so the old password cannot open the fallback either.

Further test idea

- Version bump — Once we reach v5 or later, reading an old v3 file should fail cleanly.
