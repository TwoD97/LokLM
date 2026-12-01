# Original language detection port

Validated on 2026-12-01 at `8b62c873`: all 610 original cases and artifact hashes
pass, along with the three Writing test groups and strict Clippy. Exact logs are
in `evidence/writing-language-20261201`; the supervisor took 37.328 seconds,
recorded unchanged source and zero owned processes. The five tests include many
reference rows; these counts do not represent independent model-quality trials.
No desktop caller, model, GPU, dependency or lockfile change is included.
The logs retain repeated stable-rustup update text despite measured compiler
1.95.0. Its origin is unresolved; no toolchain-network absence claim is made.

`core::language` ports the original default ELD 2.0.3 L60 detector and application
DE/EN response fallback, ISO and chunk-language wrappers. The original source is
Copyright Nito T.M., Apache-2.0. The complete license, all 21 installed package
source hashes, application source hash, Node/Unicode versions and transformed
artifact hashes are retained under `core/vendor/eld-original`. Packaging must
include this attribution and license before shipping a binary containing it.

The capture converts the original n-gram dictionary into a sorted binary table
and records actual JavaScript BMP letter/case flags and lowercase mappings.
Rust searches the retained table instead of allocating the original JavaScript
dictionary. Embedded tables total 3,499,331 bytes; this is not measured process
memory or a package/performance comparison. First access verifies table shape.
The original UTF-16 cutoffs, apostrophe regexp, final-sigma rule, byte budgets,
long-word tail behavior, score ordering and reliability calculation are retained.
In particular, the original second-result language-ID comparison is preserved,
not silently replaced with a score comparison. Cleanup/subsets are unused by the
original application and are not exposed by this port.

`capture-language-reference.mjs` captured 610 actual original detector/caller
cases: multilingual prose, ASCII, BMP boundaries, contractions, sigma, surrogate
cuts, byte/character limits and deterministic mixed Unicode. Inputs and normalized
outputs retain UTF-16 units. The fixture is 1,063,320 bytes, SHA256
`dd50937b348a8c452ac54b7b22e08c4d826976c7515a2915b019ad60abefb4e9`.
The existing 67 Writing reference cases now exercise the detector rather than
injecting their expected language. No model or network operation produced these
fixtures. Matching them does not establish language accuracy on arbitrary prose.

## Manual testing

1. With the recorded original worktree and existing Node/tsx loader, run
   `capture-language-reference.mjs <original-root> <fresh-vendor-output> <fresh-fixture>`.
   Expect 610 cases and the recorded hashes; do not overwrite retained evidence.
2. After organizer acceptance releases the compiler slot, run
   `queue-writing-validation.py --after <successful-organizer-output> --output
   native/artifacts/<fresh-language-writing-check>` from the Writing worktree.
   Require both reference suites, artifact hashes and strict Clippy to pass.
3. Check normalized UTF-16, detected language, reliability, per-language scores
   and all application wrapper results for each case. Require the 67 Writing
   cases to preserve original language, prompt, budget and cleanup outcomes.
4. Verify the supervisor reports zero owned processes and unchanged source.
   Desktop Writing, actual tokenizer/GPU generation, same-language output and
   release license collection remain separate gates.
