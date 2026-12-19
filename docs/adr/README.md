# Architecture Decision Records (ADRs)

This directory holds short records of the architectural decisions that shape
LokLM. Each ADR is one markdown file in this folder, numbered sequentially.

## Format

File name: `NNNN-short-title.md` (e.g. `0001-electron-vite.md`).

Each ADR should include the following sections:

- **Status** — proposed, accepted, deprecated, superseded by ADR-XXXX
- **Context** — what's the problem, what constraints apply
- **Decision** — what we chose
- **Consequences** — what becomes easier, what becomes harder

Decisions should reference, where useful, **production deployments** that have made the same call (Bitwarden/Vaultwarden, 1Password, age, Signal, AWS KMS, …) — concrete prior art is worth more than abstract justification.

## Index

| #    | Title                                                                                                                             | Status                                                 |
| ---- | --------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| 0001 | [Argon2id as the password / passphrase KDF](0001-argon2id-password-kdf.md)                                                        | accepted                                               |
| 0002 | [Envelope encryption: DEK and KEK wrapping with AES-256-GCM](0002-envelope-encryption-aes-gcm.md)                                 | accepted                                               |
| 0003 | [Query routing and per-document summary index](0003-query-routing-und-summary-index.md)                                           | accepted                                               |
| 0004 | [Adaptive model residency: learning from usage and cost-aware caching](0004-adaptive-model-residency.md)                          | proposed                                               |
| 0005 | [Encrypted vector storage scaled per workspace (LanceDB + block encryption)](0005-per-workspace-scaled-encrypted-vector-store.md) | proposed                                               |
| 0006 | [Codebase workspace: code-aware indexing and analytics](0006-codebase-workspace-indexing.md)                                      | accepted                                               |
| 0007 | [Lite tier: iGPU/low-end performance preset](0007-lite-igpu-performance-preset.md)                                                | accepted (0008 supersedes reranker and slice controls) |
| 0008 | [Lite retrieval precision: reranker, full-text scoring, relevance floor](0008-lite-retrieval-precision.md)                        | accepted                                               |
| 0009 | [Translation through the selected LLM](0009-shared-llm-translation.md)                                                            | accepted                                               |
| 0010 | [Bounded model memory and native reloads](0010-bounded-model-memory.md)                                                           | accepted                                               |

<a id="verwandte-dokumente"></a>

## Related documents

- [Third-Party Licenses](../licenses.md) — Attribution and license inventory for all direct dependencies. ADRs discuss packages in the context of each decision. The inventory includes versions, licenses and copyright holders.
