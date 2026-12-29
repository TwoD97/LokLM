<a id="adr-0002--envelope-encryption-dek--kek-wrapping-mit-aes-256-gcm"></a>

# ADR-0002 — Envelope encryption: DEK and KEK wrapping with AES-256-GCM

**Status:** accepted
**Date:** 2026-05-14
**Owner:** Denys
**Related work:** Local DB encryption, recovery flow, [ADR-0001](0001-argon2id-password-kdf.md)
**Implementation:** [src/main/services/auth/AuthService.ts:17-96](../../src/main/services/auth/AuthService.ts#L17-L96), [src/main/services/auth/AuthService.ts:380-455](../../src/main/services/auth/AuthService.ts#L380-L455), [src/main/services/auth/AuthService.ts:528-573](../../src/main/services/auth/AuthService.ts#L528-L573)

## Libraries

Packages from [package.json](../../package.json) that implement this decision:

| Package                | Version   | Role                                                                                                                                                                                             |
| ---------------------- | --------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `node:crypto` (stdlib) | Node ≥ 20 | All wrapping and bulk encryption: `createCipheriv('aes-256-gcm', …)`, `createDecipheriv`, `getAuthTag` / `setAuthTag`, `randomBytes` for nonces and DEK, `timingSafeEqual` to check magic bytes. |
| `@electric-sql/pglite` | `^0.4.5`  | Supplies the tar blob via `db.dump()` that becomes the snapshot plaintext. Determines the size and structure of the AES-256-GCM input.                                                           |
| `argon2`               | `^0.44.0` | Derives a KEK per wrap entry (see [ADR-0001](0001-argon2id-password-kdf.md)).                                                                                                                    |
| `drizzle-orm`          | `^0.45.2` | Writes schema-compliant `users` / `recovery_codes` rows to the PGlite snapshot. Drizzle sees only plaintext because encryption happens beneath it.                                               |
| `electron`             | `^42.0.0` | Provides `app.getPath('userData')` where `loklm.vault` resides with mode `0o600`.                                                                                                                |
| `node:fs/promises`     | Node ≥ 20 | Atomic `write tmp → rename` persistence for the vault file.                                                                                                                                      |

**Deliberately excluded** to prevent future contributions from inadvertently expanding the cryptographic surface:

- `crypto-js`, `node-forge`, `sjcl` — Pure JS crypto is slower, requires more auditing and lacks AES-NI. The standard library suffices.
- `@noble/ciphers`, `libsodium-wrappers` — Excellent libraries, but the standard library covers our needs. A second AEAD implementation would add maintenance work.
- `keytar` / OS keychain integration — Our threat model requires that the DEK be accessible _only_ through the user secret. An automatically unlocked OS keystore would violate this.

---

## Context

LokLM stores the complete PGlite tar dump and auth header in one vault file (`loklm.vault`). It contains the entire vault (documents, chunks, chat histories, vectors) and key wrapping headers. It must provide:

1. **Confidentiality** — Unreadable without the user secret.
2. **Recovery** — If the user forgets the password, an 18-word passphrase must unlock the same vault **without re-encrypting the DB**.

Encrypting the snapshot directly with a password-derived key (`KEK_pw`) would mean:

- Every password reset requires re-encrypting the entire vault (potentially hundreds of MB).
- The recovery passphrase must yield the same key. Two inputs would have to generate a bit-identical `KEK_pw`, impossible without sharing plaintext.

The standard solution is **envelope encryption** (RFC 5649, NIST SP 800-38F key wrap, plus the common AES-GCM variant). A data key (DEK), generated once and never changed, encrypts the payload. Multiple key encryption keys (KEKs) wrap copies of the DEK for storage.

## Decision

<a id="aufbau"></a>

### Layout

The only artifact on disk is `loklm.vault`. The header (wrapped DEKs and metadata) and encrypted snapshot share a file and are replaced atomically.

```text
                    ┌──── loklm.vault ───────────────────────────────────────┐
                    │ "LOKLM04\0"  ║  headerLen(4 BE)  ║  headerJson         │
                    │                                                        │
                    │ headerJson = {                                         │
                    │   passwordSalt (32 B base64)                           │
                    │   passwordWrappedDek = AES-256-GCM(KEK_pw,  DEK)       │
                    │   recoveryEntries[0]:                                  │
                    │     salt (32 B base64)                                 │
                    │     wrappedDek = AES-256-GCM(KEK_rec, DEK)             │
                    │   displayName, recoveryLang, createdAt                 │
                    │ }                                                      │
                    │ ────────────────────────────────────────────────────── │
                    │ nonce(12)  ║  tag(16)  ║  ciphertext                   │
                    │                                                        │
                    │ ciphertext = AES-256-GCM(DEK, tar(pglite-dump))        │
                    └────────────────────────────────────────────────────────┘
                                  │
   Password ── Argon2id(salt) ──► KEK_pw  ─┐
                                            ├─► unwrap ─► DEK ─┐
   Passphrase ─ Argon2id(salt) ─► KEK_rec ─┘                   │
                                                                ▼
                                                       Decrypt body
                                                       and pass it to
                                                       PGlite.loadDataDir.
```

- **DEK** — 32 random bytes generated once per installation, **never stored on disk in plaintext**.
- **KEK** — Derived individually for each secret using Argon2id (see [ADR-0001](0001-argon2id-password-kdf.md)).
- **Wrapping primitive** — AES-256-GCM with a 12-byte nonce and 16-byte authentication tag.
- **Snapshot bulk cipher** — Also AES-256-GCM, with its own nonce and tag.
- **Single-file layout** — 8 magic bytes (`LOKLM04\0`), 4-byte big-endian headerLen, JSON header, then nonce/tag/ciphertext.

<a id="warum-ein-einziges-file"></a>

### Why one file

Earlier versions (v2/v3) used two files, `auth.json` (header) and `pgdata.snapshot.enc` (body). Problems included:

- **Drift** — A crash between atomic renames leaves an old header with a new body or vice versa, producing "Bad password" even for the correct password.
- **Losing the header loses everything** — Accidental deletion or antivirus quarantine of the small `auth.json` permanently disables the large snapshot. Recovery cannot help because the header holds the recovery salt.
- **Backups** — Users must copy two files and often forget one.

A single file combines both:

- Atomic rename guarantees that header and body **always** match.
- Backing up one file preserves the entire recovery chain.
- Corruption has a binary outcome. The vault is either readable or lost, with no mixed state.

<a id="warum-aes-256-gcm-für-beides"></a>

### Why AES-256-GCM for both

| Requirement                     | Does AES-256-GCM meet it?                                                                                                |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| Authenticated encryption        | ✅ — GCM combines CTR mode with GMAC. The 16-byte authentication tag detects ciphertext tampering **and** incorrect KEKs. |
| Standardized                    | ✅ — NIST SP 800-38D, used in TLS 1.2/1.3, SSH, IPsec, FIPS-certified.                                                    |
| Node.js standard library        | ✅ — `node:crypto`, `createCipheriv('aes-256-gcm', …)`. No external crypto library required.                              |
| Hardware acceleration           | ✅ — AES-NI on every x86 CPU since 2010, ARMv8 crypto extensions. Desktop GCM throughput reaches GB/s.                    |
| Constant time (PRF perspective) | ✅ — In hardware implementations. Important for comparing authentication tags.                                            |

<a id="warum-12-byte-nonce-frisch-pro-operation"></a>

### Why a fresh 12-byte nonce per operation

NIST SP 800-38D §8.2.1 requires that a nonce **never** repeat for a given key. Reuse compromises plaintext confidentiality and the authentication tag. GCM's standard length of 12 bytes minimizes overhead and avoids internal nonce padding.

LokLM generates every nonce with the OS CSPRNG (`crypto.randomBytes(12)`). With 2⁹⁶ possible nonces, the birthday bound is ~2⁴⁸ operations per key (~280 trillion), irrelevant for a single-user snapshot rewritten once per lock.

<a id="warum-wrong-secret-detection-über-den-auth-tag-kein-separater-verifier"></a>

### Why use the authentication tag to detect incorrect secrets without a separate verifier

A classic antipattern splits the KDF output in half, storing one half on disk as a password verifier and using the other as the KEK. An offline attacker gets a **free oracle** requiring only a hash comparison without AES decryption.

LokLM uses all 32 bytes of Argon2id output as the KEK. An incorrect password yields an incorrect KEK, AES-GCM tag verification fails, and `unwrapKey` returns `null`. **Every** candidate requires the full Argon2id computation followed by GCM authentication.

Similar constructions:

- **age** (`age-encryption.org/v1`): `HKDF` → `ChaCha20-Poly1305` wrapping of the data key. Only the Poly1305 tag detects incorrect recipients.
- **Bitwarden**: The master key wraps the symmetric key using AES-CBC + HMAC (before 2023) or AES-GCM (newer clients). A separate verifier hash exists server-side for Bitwarden Cloud login. Purely local vaults have no need for one.
- **Signal Desktop**: Argon2id output serves as the SQLCipher key. SQLCipher checks it using the page MAC.
- **Vaultwarden**: Mirrors Bitwarden exactly, including its Argon2id defaults since 2023.

<a id="warum-die-dek-über-die-lebenszeit-der-installation-konstant-bleibt"></a>

### Why the DEK stays constant throughout the installation

- **Reset performance**: Password reset rewraps only the 32-byte DEK under new KEK_pw and KEK_rec keys. The DEK stays the same. Rewriting ciphertext with a fresh nonce leaves the vault plaintext unchanged.
- **Crash safety**: Reset writes the new vault atomically via `write tmp → rename`. A crash during rename leaves either the old vault (old password works) or the new vault (new password works). Header and body share a file so a mixed state is impossible.
- **Atomic rotation**: The OS guarantees POSIX atomicity for a single `fs.rename` call.

A compromised DEK stays compromised for the installation's lifetime. If compromise is suspected, create a new vault and import the old snapshot. We deliberately omit DEK rotation because it requires re-encryption and the effort seems unjustified for a local single-user tool.

<a id="wie-production-systeme-das-umsetzen"></a>

### Production implementations

| System                      | DEK + KEK wrapping?                                                            | Bulk cipher                                    | Wrapping cipher                          | Notes                                                                                                                     |
| --------------------------- | ------------------------------------------------------------------------------ | ---------------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| **Bitwarden / Vaultwarden** | Yes — master key wraps symmetric key, symmetric key wraps items                | AES-CBC + HMAC-SHA256 (legacy) / AES-GCM (new) | Same as bulk                             | "Account Encryption Key" means DEK here. A master password reset rewraps the existing key.                                |
| **1Password**               | Yes — hierarchical "Account Unlock Key" + "Vault Keys"                         | AES-256-GCM                                    | AES-256-GCM (partly RFC 5649 KW variant) | 1P adds a "Secret Key" (random 128-bit component) to the password before Argon2 to protect against weak master passwords. |
| **AWS KMS / GCP KMS**       | Yes — `GenerateDataKey` returns (plaintext DEK, wrapped DEK)                   | Any (usually AES-GCM)                          | AES-256-GCM / AES Key Wrap (RFC 5649)    | The original pattern. The KMS master key acts as KEK. The cloud service stores the wrapped DEK alongside the ciphertext.  |
| **HashiCorp Vault**         | Yes — `transit` engine                                                         | AES-256-GCM                                    | AES-256-GCM                              | "Encryption as a Service" delivers the DEK to the app via `GenerateDataKey` while the KEK stays in Vault.                 |
| **Signal Desktop**          | Partial — SQLCipher key directly from Argon2id without a conventional envelope | SQLCipher (AES-256-CBC + HMAC)                 | n/a                                      | Different recovery flow (backup PIN separate from data key) eliminates the DEK layer.                                     |
| **age**                     | Yes — file key (DEK) wrapped per recipient                                     | ChaCha20-Poly1305                              | ChaCha20-Poly1305 + HKDF                 | Multiple recipients fit our pattern exactly (password and recovery passphrase are two recipients).                        |

LokLM **follows the age/Bitwarden structure** with one DEK, multiple wraps (password + recovery) and GCM at both levels.

<a id="verworfene-alternativen"></a>

### Rejected alternatives

- **Encrypt snapshots directly with a password-derived key (no DEK layer).** Requires re-encryption on every reset and breaks recovery (two inputs cannot yield an identical key).
- **AES-CBC + HMAC** in place of GCM. CBC is older and easier to analyze, but combining primitives invites errors (encrypt-then-MAC vs. MAC-then-encrypt, padding oracles). GCM combines both in one standardized mode.
- **AES Key Wrap (RFC 3394 / 5649)** for DEKs. Elegant and deterministic with no wrap nonce management, but absent from Node's standard library. AES-GCM with fresh nonces provides the same security properties out of the box.
- **ChaCha20-Poly1305** in place of AES-GCM. Both are modern AEAD ciphers, but AES benefits from AES-NI across target hardware. ChaCha would be faster on ARM without AES extensions. LokLM targets x86 desktops rather than mobile devices.
- **Custom construction (XOR + HMAC, etc.)** — Rejected.

## Consequences

**Benefits**

- **Constant reset cost** — Independent of vault size (milliseconds versus potentially minutes to re-encrypt several GB).
- **Simple recovery** — The passphrase provides a second wrap without a second master key. Recovery codes provide independent backup channels.
- **Incorrect secret detection without verifier leakage** — No free oracle for attackers.
- **Extensible to N recovery wraps** — Future YubiKey integration, for example, could add a third wrap to `recoveryEntries` without schema changes.

**Costs**

- **DEK rotation requires full re-encryption**. Acceptable for a local single-user app.
- **Vault corruption is fatal** — Losing `loklm.vault` or overwriting header bytes makes the vault unusable even with the correct passphrase. Only one file needs backing up. [PH] §X will define the backup strategy separately.
- **Manual magic byte versioning** — Increment `LOKLM04\0` on every breaking vault format change. Diagnostics remain clear (older formats avoid a "corrupt file" error), but each increment requires explicit migration paths.
- **More complex than a single layer** — More paths in `AuthService`, tests and auditing. Departing from the pattern used by production vault systems would cost more.

## Open Questions

- Should we add a **header MAC** over the JSON header (HMAC-SHA256 of header bytes under KEK_pw or AES-GCM AAD during body encryption) to detect header tampering as well? Currently omitted. At worst, modifying header contents causes GCM unwrap failure, correctly reported as "bad password". The body authentication tag catches changes to the body nonce/tag region.
- **Snapshot splitting** — Replacing a single file per lock becomes expensive above 1 GB. Address then (e.g. incremental WAL encryption).
- **Vault backup UX** — A single file requires secure export/import controls in Settings so users can back up to external media. Separate spec.
