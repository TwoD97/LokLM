# serde-saphyr / regex compatibility proposal

Root approved and the manifest-only patch described below is now applied to the
complete verified archive under this adapter. Core remains on regex **=1.13.2**
and mistral.rs remains at **fb4cdc3730dc64b366724e7637a205a8b7747499**. Source
resolution/fetch succeeded. Adapter policy/core-feature checks have since passed;
the patched YAML implementation, differential quoting and SDK behavior tests are
still uncompiled/unrun (see VALIDATION.md).

## Cause and primary evidence

The cached pinned mistral workspace declares serde-saphyr `0.0.16`, a Cargo
requirement that does not admit 0.0.24 or 1.x. Resolution stops because
serde-saphyr's regex requirement excludes core's fixed 1.13.2. The SDK being
optional does not make that lock-resolution conflict disappear.

Official serde-saphyr tag **0.0.16** resolves to
**40501fbb8b5a64886ea26d66518128ac484ab3a8**. Its
[manifest](https://github.com/bourumir-wyngs/serde-saphyr/blob/40501fbb8b5a64886ea26d66518128ac484ab3a8/Cargo.toml)
places `# range tested` on the regex `<1.13` declaration. This is evidence of a
tested-version boundary, not evidence that regex 1.13.2 is incompatible, nor
proof that widening it is safe. No explanation of a 1.13-specific failure was
found in the inspected primary files.

The inspected
[serializer quoting implementation](https://github.com/bourumir-wyngs/serde-saphyr/blob/40501fbb8b5a64886ea26d66518128ac484ab3a8/src/ser_quoting.rs)
uses `Regex::new` once through OnceLock and `is_match` for an anchored numeric-
looking-string classifier. It does not use match offsets. Strings matching that
classifier are quoted to retain their string type in YAML. No change to those
patterns or YAML behavior is proposed.

Search of the pinned mistral Rust source found one serde_saphyr call:
[`Topology::from_str`](https://github.com/EricLBuehler/mistral.rs/blob/fb4cdc3730dc64b366724e7637a205a8b7747499/mistralrs-core/src/topology/mod.rs)
deserializes YAML into `DeserTopology`; it separately uses regex for device and
layer selectors. That is narrower than the full YAML serializer surface, but
dependency compatibility must still cover the shipped serializer code.

The [official 0.0.24 release](https://github.com/bourumir-wyngs/serde-saphyr/releases/tag/0.0.24)
removed the runtime regex dependency by replacing numeric-string classification.
Its exact commit is **a9126c3eaae78be738f5c7537525bb63e224f73f**. This corroborates
the serializer-use finding, but changing to that release changes implementation
and package APIs; it is not the smallest compatibility patch.

## Preferred minimal patch for root review

Keep the complete published serde-saphyr **0.0.16** implementation and licenses.
Its archive checksum, recorded by the pinned upstream Cargo.lock, is:
`4db5a4a562bcc0017c34cd0efbabf447be783f00576a2a516947f884e6a7ed57`.
The approved download was 296,121 bytes and matched that checksum. All 434 archive
files are retained; per-file original/patched hashes and exact two-manifest diff
are recorded under provenance/. LICENSE-MIT and LICENSE-APACHE remain unchanged.

Owned directory:
`native/engines/mistral-adapter/vendor/serde-saphyr-0.0.16/`.
Record archive URL/checksum, git-tag cross-reference, original files and licenses,
and the exact diff. Change only the published normalized manifest's runtime
dependency (and its source manifest counterpart for audit consistency):

```toml
[dependencies.regex]
# Before: version = ">= 1.0, < 1.13"
version = "=1.13.2"
```

In the **independent adapter Cargo.toml only**, add:

```toml
[patch.crates-io]
serde-saphyr = { path = "vendor/serde-saphyr-0.0.16" }
```

Do not change serde-saphyr's package version, Rust source, default/optional
features, parser, quoting code or error types. Retain the original dev-dependency
`regex = "1.12"`, which permits 1.13.2; verify the generated lock actually selects
1.13.2 for tests as well. The expected public API impact is **none**; the actual
behavior impact is the newer regex implementation in the quoting predicate and
any regex-using tests. This is a compatibility hypothesis pending tests.

The patch is selected by the current Cargo root. It will not automatically apply
when L01 later consumes this crate from a different application workspace root.
L01/root must explicitly review carrying the same patch and provenance into that
root; no shared manifest/lock edit is authorized by this proposal.

Alternative: patch mistral's dependency requirement to a newer serde-saphyr
release with no runtime regex dependency. That changes the pinned engine source
or requires an upstream engine revision change, widens YAML/parser/serialization
behavior review, and does not satisfy the current exact 0.0.16 requirement through
a patch alone. Prefer the narrow manifest-only 0.0.16 patch first; do not downgrade
core regex or claim that adding a second alias/version solves Cargo's conflict.

## Additional graph risk discovered

serde-saphyr 0.0.16 enables serde_json `preserve_order` transitively. Enabling the
SDK can therefore unify that feature into the application's serde_json instance,
even though the adapter never explicitly enables it. The proposed regex-only
patch leaves this pre-existing upstream feature unchanged. Our ordered checked
schema type remains explicit, but unrelated Value serialization/fingerprints
still require compatibility tests. Removing that feature is a separate source
and behavior audit, not bundled into this regex patch.

## Required acceptance, in separately granted slots

Later evidence: compat/OBSERVATION_RESULTS.md records 144 identical diagnostic
records and 57 selected upstream tests passed. Both strict fidelity gates remain
failed for `_10` scalar typing and trailing-space value/map-key loss. These results
support only the controlled regex-family slice; SDK topology is still uncompiled.

1. Verify the complete official 0.0.16 archive hash and licenses; compare source
   with the pinned tag and record the manifest-only diff. Generate the independent
   lock under the same time bounds, require the two approved git SHAs, registry
   checksums and regex 1.13.2, and report any next resolution conflict.
2. Run the patched serde-saphyr upstream library/integration tests on installed
   Rust 1.95, including `key_quoting`, `serialize_string_fields_quoted`,
   `number_bases`, YAML string quoting, round trips, aliases/duplicate keys and
   resource budgets. No fuzz tool installation or nightly toolchain is implied.
3. Differentially compare serializer output before/after for numeric-looking
   strings: signs, zero/leading zeros, hex/octal/binary, underscores, decimal dots,
   exponents, huge integers, `.inf`/`.nan`, YAML boolean spellings, Unicode digits,
   newline/control characters and malformed near-matches. Use an isolated test
   harness for the old regex baseline, never alter core to run that comparison.
4. Test mistral topology parsing/order/range/regex fixtures with device fields
   omitted, or deserialize device strings without constructing devices; valid
   `cuda[...]` topology construction would initialize GPU and is outside no-model
   checks. Preserve existing selector ordering and malformed-input rejection.
5. Run adapter policy/protocol tests and core compatibility fixtures both with
   normal serde_json features and with `serde_json/preserve_order` enabled in a
   separately reviewed test invocation. Check ordered/duplicate-key validation,
   serialized provenance, persisted data and vector fingerprints.
6. Only after those checks and reviewed lock provenance, request a separate SDK
   GPU-feature compile slot. No API/build/runtime parity is proven by successful
   dependency resolution alone.
