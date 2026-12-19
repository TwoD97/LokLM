# ADR-0001 — Argon2id as the password / passphrase KDF

**Status:** accepted
**Date:** 2026-05-14
**Owner:** Denys
**Related work:** AP-2.1 (Auth: password storage, recovery)
**Implementation:** [src/main/services/auth/AuthService.ts:54-61](../../src/main/services/auth/AuthService.ts#L54-L61), [src/main/services/auth/AuthService.ts:516-520](../../src/main/services/auth/AuthService.ts#L516-L520)

## Libraries

Packages from [package.json](../../package.json) that implement this decision:

| Package                      | Version   | Role                                                                                                                                     |
| ---------------------------- | --------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `argon2`                     | `^0.44.0` | Node bindings for **libargon2** (the PHC winners' reference implementation). Provides `argon2.argon2id` and `raw: true` output.          |
| `@electron/rebuild`          | `^3.7.1`  | Rebuilds the native `argon2` binary against Electron's Node ABI via the `postinstall` hook (`electron-rebuild -f -w argon2`).            |
| `electron`                   | `^42.0.0` | Defines the Node ABI used to build `argon2`. Rerun `electron-rebuild` after an upgrade.                                                  |
| `node:crypto` (stdlib)       | Node ≥ 20 | `randomBytes(32)` for KEK salts and the recovery passphrase entropy pool ([src/shared/authHelpers.ts](../../src/shared/authHelpers.ts)). |
| `pnpm.onlyBuiltDependencies` | n/a       | Listed in [package.json](../../package.json) so pnpm won't silently skip the native build of `argon2`.                                   |

No competing packages (`bcrypt`, `node-argon2-ffi`, `scrypt-js`, …) are installed. Their presence would suggest a violation of this ADR.

---

## Context

LokLM is a fully local, single-user desktop app. Two secrets, a user-selected password and an 18-word recovery passphrase, must each yield a symmetric key that wraps the snapshot's **Data Encryption Key (DEK)** (see [ADR-0002](0002-envelope-encryption-aes-gcm.md)).

KDF requirements:

1. **Resistance to offline brute force**: `auth.json` sits unencrypted on disk. Anyone with disk access can test unlimited candidates against the GCM tag. Each attempt must be expensive.
2. **Resistance to GPU/ASIC acceleration**: Conventional iterated hashes (PBKDF2, bcrypt) require little memory and cost orders of magnitude less on specialized hardware than on the attacker's CPU.
3. **Standardized, audited, nonexperimental**: Custom designs carry risk. The KDF must be an established standard.
4. **Tunable parameters** (`memoryCost`, `timeCost`, `parallelism`) to accommodate future hardware without switching algorithms.
5. **Available as an actively maintained Node module** with native bindings (the `argon2` npm package).

## Decision

Use **Argon2id** with the following parameters:

```ts
// src/main/services/auth/AuthService.ts:54
const ARGON_OPTS = {
  type: argon2.argon2id,
  memoryCost: 65536, // 64 MiB
  timeCost: 3, // 3 Passes
  parallelism: 4,
  hashLength: 32, // 32 Bytes Raw-Output = AES-256-Key
  raw: true,
}
```

Salt: 32 random bytes per secret (password and each recovery entry), stored in `auth.json`.

The raw output **is** the KEK. There is no separate verifier hash. The AES-GCM authentication tag check detects incorrect passwords when unwrapping the DEK (see [ADR-0002](0002-envelope-encryption-aes-gcm.md)).

<a id="warum-argon2id"></a>

### Why Argon2id

- **PHC winner** (Password Hashing Competition, 2015) and **RFC 9106** (2021). The algorithm has over ten years of production use.
- **Argon2id** combines both variants. Initial passes are data-independent (Argon2i, side-channel resistant), subsequent ones data-dependent (Argon2d, GPU resistant). RFC 9106 §4 **explicitly recommends Argon2id** by default unless there is a compelling reason to use a pure variant.
- The **OWASP Password Storage Cheat Sheet** (as of 2026-05) prefers Argon2id, followed by scrypt and bcrypt.

<a id="warum-diese-parameter"></a>

### Why these parameters

| Parameter     | Value    | Rationale                                                                                                                                                                                |
| ------------- | -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `memoryCost`  | 64 MiB   | OWASP minimum recommendation for Argon2id with `t=3`. Requires 64 MiB per attempt. A GPU with 24 GiB VRAM can hold at most ~370 concurrent attempts versus tens of thousands for PBKDF2. |
| `timeCost`    | 3 passes | RFC 9106 §4 recommendation for the `m=64 MiB` variant. Desktop hardware takes ~300–500 ms per hash, noticeable once per login and prohibitive for an attacker with 10⁹+ candidates.      |
| `parallelism` | 4 lanes  | Matches typical desktop core counts and keeps common CPUs busy without blocking even the slowest apprentice laptop.                                                                      |
| `hashLength`  | 32 bytes | Exactly one AES-256 key. The raw output serves directly as the KEK without a second HKDF.                                                                                                |
| Salt          | 32 bytes | More than sufficient (≫ the 16-byte minimum in RFC 9106 §3.1). Stored in `auth.json` alongside the wrapped DEK.                                                                          |

These profiles **meet or exceed** the production defaults below.

<a id="wie-production-systeme-das-umsetzen"></a>

### Production implementations

Established password managers and secrets tools with similar threat models (offline brute force against an on-disk vault) informed this choice.

| System                      | KDF                                       | Parameters                                             | Source                                                                               |
| --------------------------- | ----------------------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| **Bitwarden / Vaultwarden** | Argon2id (default since 2023.2)           | `m=64 MiB, t=3, p=4`                                   | Bitwarden Security Whitepaper, "KDFs" section (`bitwarden.com/help/kdf-algorithms/`) |
| **1Password**               | Argon2d (in `2SKD` via `PBKDF2-HKDF`)     | Tunable, comparable scale                              | 1Password Security Design White Paper, "Key derivation" section                      |
| **Signal Desktop**          | Argon2id (local database key)             | `m=16 MiB, t=32, p=1`                                  | Signal Desktop source (`Signal-Desktop/ts/sql/Server.ts`, `getArgon2Hash`)           |
| **age (FiloSottile)**       | scrypt (KDF recipient `x25519`), no Argon | N=2^18 default                                         | age spec §scrypt                                                                     |
| **Tauri Stronghold**        | Argon2id                                  | `m=4 GiB (!), t=4, p=1` (excessive for mobile/desktop) | Stronghold engine source                                                             |

LokLM matches the **Bitwarden profile** exactly because its threat model is closest to ours. The vault is decrypted locally, the attacker has the encrypted blob, and every attempt requires a full KDF pass.

<a id="verworfene-alternativen"></a>

### Rejected alternatives

- **PBKDF2-HMAC-SHA256** — Low memory use. At 600k iterations (OWASP minimum), a midrange GPU handles ~10⁶ attempts/s. Argon2id with 64 MiB reduces this to < 100/s/GPU.
- **scrypt** — Solid and memory-hard, but Argon2id won the more recent PHC and RFC 9106 explicitly recommends it. New projects should choose Argon2id. Existing systems can keep scrypt.
- **bcrypt** — Limited to 72 input bytes, with no memory hardening. Unsuitable for KEK derivation.
- **Custom construction (HKDF + iterations)** — Violates requirement 3. Never use it.

## Consequences

**Benefits**

- On desktop hardware, offline attacks on `auth.json` are ~5–6 orders of magnitude slower than on a PBKDF2-protected container with a comparable iteration count.
- Recovery passphrase and password share one path and one KDF configuration.
- Raw output (`raw: true`) provides an AES-256 key directly without a second HKDF or verifier hash.
- All parameters meet OWASP/Bitwarden levels, preempting the most common audit finding ("Argon2 with `m=4 MiB` is too weak").

**Costs**

- **Native bindings:** The `argon2` npm package requires `electron-rebuild` for Electron renderer/main builds (already in `postinstall`, see [Skeleton spec §Build](../specs/2026-05-13-ap-1-1-project-skeleton-design.md)). This complicates CI caching.
- **Login latency:** A full KDF pass takes 300–500 ms on a midrange laptop from 2020. The noticeable delay at unlock is intentional.
- **Parameter migration:** Raising `memoryCost` or `timeCost` requires deriving the key again at the next successful login (same DEK, new KEK wrapping). This is unimplemented. A follow-up ADR will cover it when parameters first increase.
- **RAM footprint:** 64 MiB per concurrent Argon2 operation. Login is sequential and runs alone, so this is acceptable.

## Open Questions

- Should a hardware probe calibrate `t=3` on first launch (compare Bitwarden's iteration slider)? Hardcoding it currently simplifies audits. Revisit if apprentices' hardware proves too slow.
- Rehashing on login (parameter migration) remains open until production requires a parameter increase.
