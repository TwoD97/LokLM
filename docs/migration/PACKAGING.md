# Windows installer candidate

This slice packages an already validated **normal** native executable. It does
not establish feature parity or turn a `ui-test` binary into a release. The
default Tauri configuration remains unchanged; the explicit installer overlay
retains `com.loklm.native.preview` / `LokLM Native Preview`, distinct from the
original Electron `com.loklm.desktop` / `LokLM` installation.

The NSIS candidate installs for the current user, offers German and English,
does not register file associations or autostart, and includes the existing
project/native/SQLite3MC notices. WebView2 is a shared prerequisite: when absent,
the installer downloads Microsoft's bootstrapper. It is not an offline runtime
bundle. These choices follow the [Tauri Windows installer documentation](https://v2.tauri.app/distribute/windows-installer/)
and the [configuration reference](https://v2.tauri.app/reference/config/#nsisconfig).

## Build and provenance

Complete the desktop owner's normal build and acceptance first. Obtain its
`windows-*-executable.json` manifest with `normalExecutable: true`, exact binary
hash/size, source commit and `trackedInputs` including `tauri.conf.json`. The
manifest must refer to `native/target/release/loklm-native.exe`. Do not bundle
while another build can replace that executable. Unset `CARGO_TARGET_DIR`.

First collect the cached normal/build dependency license texts for Windows
desktop and WASM UI. This command is offline and never loads models or builds:

```powershell
python native/scripts/collect-licenses.py
```

The destination `native/artifacts/license-inventory` must be new. Preserve an
earlier inventory before generating a replacement. The first actual inventory
contains 435 packages and 3,512,064 bytes of cached notices; 41 packages have no
separate license text in their published cache. The nonzero exit and
`missingText` list deliberately retain those unresolved entries. Do not treat a
package's SPDX declaration or another package's license as its missing notice.
Upstream license retrieval/review and embedded vendor notices remain pending.
An additional source audit has retrieved repository-root notice candidates for
29 of those 41 packages at the revisions recorded in their cached
`.cargo_vcs_info.json`. The files, exact upstream URLs and SHA256 values are in
`native/artifacts/upstream-license-review/report.json`; they have not been
silently substituted into the admitted inventory. Twelve packages still lack
such candidates: some upstream roots contain no license file, two recorded
Leptos revisions return HTTP 404, and `find_cuda_helper` has no recorded VCS
revision. Dirty publication markers and monorepo package scope also require
review. Retrieval alone does not resolve those distribution gates.

The subsequent exact-manifest audit is recorded in
[evidence/upstream-notice-manifest-audit.json](evidence/upstream-notice-manifest-audit.json).
For 26 candidates, the cached `Cargo.toml.orig` is byte-identical to the package
manifest at its recorded upstream revision; name, version and license declaration
also match, with no dirty-publication marker. The audit checks every candidate
notice hash and repository/revision URL. This binds the candidate to the package's
manifest; it does not prove equality of every source file or complete notice scope.
No candidate has been substituted into the installer inventory.

Two dirty publications, `reactive_graph 0.2.16` and `throw_error 0.3.1`, have
different published manifests and version values from their recorded revisions.
They remain unresolved. `rstml 0.13.1` has a byte-identical package manifest, but
its upstream workspace manifest contains syntax unsupported by Python 3.11
`tomllib`, so inherited fields remain unverified. Twelve packages still have no
notice candidate. Those outcomes are retained rather than treated as matches.

Reproduce the source audit with a **new** output directory:

```powershell
python -B native/scripts/test_audit_upstream_notices.py
python -B native/scripts/audit-upstream-notices.py `
  --output native/artifacts/upstream-manifest-audit-NEW
```

The six offline tests cover changed manifests, wrong name/version/license,
missing inherited fields, dirty publication, and exact repository/revision/path
validation. The audit runs locked offline Cargo metadata, then downloads only
bounded manifest files from the exact recorded GitHub revisions. It executes no
build scripts, models or application. An exit zero means the audit completed,
not that all licenses were resolved. The first two incomplete attempts are
preserved alongside the final report and described in the evidence record.

This conservative graph includes build-only dependencies; it is not a binary
composition or legal review. The installer carries the inventory, and its
packaging report retains the missing count. Local packaging is permitted for
testing; public distribution is not yet ready.

The collector distinguishes actual Cargo workspace members from third-party
path dependencies. A registry override or vendored dependency also has no Cargo
registry source; that alone must never assign it the LokLM project license.
Each path dependency is scanned for its own notices, records
`noticeProvenance: third-party-path`, and remains in `missingText` if none is
present. Previously frozen inventories are retained unchanged; regenerate the
inventory for each newly admitted dependency graph. Supplemental upstream
notices still require their explicit provenance review.

The current common-only GPU-integration source has a separate cached inventory
at `native/artifacts/license-inventory-gpu-common-20261121/manifest.json`.
It binds lockfile `236f7b8b...`, contains 435 packages and 3,533,602 notice bytes,
and retains 40 missing-text entries. Both patched llama packages use their own
third-party notices. The inventory selector verified every listed file and the
lock binding; this does not resolve the missing notices or approve distribution.
Exact hashes and commands are in
[the inventory record](evidence/packaging-gpu-common-inventory-20261121.json).
This inventory does not cover a future CUDA-feature build or its redistributed
native libraries. The new desktop candidate uses an isolated short output path;
the current packager's default-target restriction still requires a separate
implementation and validation before that candidate can be bundled.

An inventory can now remain in its original versioned directory. Supply
`-LicenseInventoryManifest native/artifacts/CHOSEN-INVENTORY/manifest.json`
when validating or bundling. It must be in a direct child of `native/artifacts`,
match the admitted build's lockfile and contain exactly its manifest and recorded
notice files. Changed sizes/hashes, duplicate destinations, path escapes,
alternate streams, reparse points and unmanifested files are rejected. The
selected directory replaces the dependency-resource entry in an in-memory
installer overlay; the checked-in configuration and old inventories are unchanged.
The report records the effective overlay hash and chosen inventory path/hash.
Tauri 2.11.2's actual `bundle --help` confirms that `--config` accepts JSON text.
No actual bundler invocation is claimed by this preparation.

The Copy candidate `f6cbf044` passed validation with the freshly collected
`license-inventory-copy-f6cbf044` directory (435 packages, 41 unresolved notices).
The historical default inventory is retained and also passes: its recorded
lockfile matches this candidate. Its manifest hash differs from the newly
collected inventory, so both identities are recorded separately. An intentionally
different lockfile is rejected by the isolated regression test. Details are in
[evidence/packaging-inventory-selection.json](evidence/packaging-inventory-selection.json).
The command `pwsh -NoProfile -File native/scripts/test-package-license-input.ps1`
passed nine isolated checks without Cargo, downloads or application launch.
Bundle-only packaging also rejects a `beforeBundleCommand` hook or an unreviewed
Windows platform configuration, since the actual CLI can otherwise run hooks or
merge additional configuration during bundling.

On 2026-11-21 the same nine offline checks passed again, with all three script
hashes still matching the recorded inventory-selection evidence. The Copy
candidate results above remain historical. The newly integrated GPU dependency
graph needs a fresh notice inventory and an accepted normal executable. The
packager currently admits only the default `native/target/release` layout;
support for the planned isolated GPU candidate target directory is still a
packaging integration gate, as are actual NSIS generation and installation.

The offline regression command is `python native/scripts/test_collect_licenses.py`.
Its seven checks include a complete synthetic inventory with a first-party
member, a vendored notice and a missing vendored notice; the last must remain
missing and return a nonzero result. No Cargo process, build or download runs in
these checks.

From the repository root, validate without compilation or packaging:

```powershell
pwsh -File native/scripts/package-windows.ps1 `
  -BuildManifest docs/migration/evidence/windows-copy-executable.json `
  -LicenseInventoryManifest native/artifacts/license-inventory-copy-f6cbf044/manifest.json
```

The historical Copy manifest is an example, not an instruction to accept an
outdated hash. Select the manifest of the actual accepted candidate. A changed
executable or base configuration is rejected. The inventory must match the
admitted lockfile and every copied notice must still match its recorded hash.
The manifest is supplied build
evidence, not a cryptographic attestation of how the executable was compiled.

Once the packaging resource slot is available:

```powershell
pwsh -File native/scripts/package-windows.ps1 `
  -BuildManifest docs/migration/evidence/CURRENT-NORMAL-executable.json `
  -LicenseInventoryManifest native/artifacts/CHOSEN-INVENTORY/manifest.json -Bundle
```

This runs `cargo tauri bundle --ci --no-sign --bundles nsis --config <JSON>`
with the validated effective installer overlay in `native/desktop`; it does not run a compiler,
install the result, launch the app or access a vault. The installed Tauri CLI
must support these flags (preparation used 2.11.2). First packaging may download
NSIS tooling. The script rejects a changed binary after bundling, requires one
new installer, and writes its size/hash plus input manifest/config hashes under
ignored `native/artifacts`. A second packager cannot share its lock. Inspect the
owner before removing a leftover lock; the script never removes an existing one.

## Manual testing

For the notice audit, choose one matched package in the evidence report and
compare the cached original manifest with the captured upstream bytes and exact
URL. Verify its notice hash. Check the two dirty publications and the unsupported
workspace syntax remain unresolved, and that the previously admitted inventory
has not changed. The six offline tests check the rejection rules automatically.

1. On an isolated Windows account/VM, record the installer and admitted binary
   SHA256. Leave the original Electron installation and vault untouched. Use a
   fresh synthetic vault directory, not a personal vault.
   Before bundling, validate the selected inventory and check its reported path,
   hash and dependency-resource entry. An old inventory with another lockfile
   must fail. The validator does not overwrite either inventory.
2. Run the installer in German, then separately English. It should offer only
   the native preview identity and install per user. Verify installation path,
   Start Menu entry and uninstall metadata are distinct from Electron. Do not
   approve replacing the original app if the displayed identity differs.
3. Verify the installed `loklm-native.exe` hash equals the admitted normal hash,
   and that `licenses` contains every configured notice. Launch with
   `LOKLM_NATIVE_DATA_DIR` pointing to the synthetic directory. Exercise create,
   unlock, import, source navigation, history, settings, lock and restart using
   the desktop acceptance guide; record any missing-runtime failure.
4. Repeat on a clean machine without WebView2, with network available: verify
   the bootstrapper installs the required runtime and the app launches. With
   network blocked, failure must be explicit and must not alter the original
   app or synthetic vault. This path has not yet been exercised.
5. Close the preview, uninstall only **LokLM Native Preview**, and verify the
   original Electron executable/data and synthetic vault bytes remain intact.
   Leave any upstream uninstaller option to delete application data unchecked;
   default-directory data deletion behavior also needs an isolated fixture.
   Reinstall and reopen the synthetic vault. Check same-version reinstall and a
   separately versioned upgrade; a forbidden downgrade must not be accepted.

## Data preservation source audit

The pinned Tauri CLI 2.11.2 [NSIS template](https://github.com/tauri-apps/tauri/blob/499df79be65ef8c0670abc0207cd9e37b55d8491/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi)
was inspected at commit `499df79be65ef8c0670abc0207cd9e37b55d8491`.
The exact source hash, line references and pending runtime matrix are recorded in
[evidence/installer-data-source-audit.json](evidence/installer-data-source-audit.json).
This is source evidence only; no installer has been run for this audit.

The explicit `/UPDATE` path skips normal uninstall and disables the optional
recursive appdata deletion. An ordinary interactive upgrade can instead launch
the previous uninstaller, so it needs a separate acceptance case. Do not infer
its behavior from the `/UPDATE` branch or from a new uninstaller's source.

The optional uninstall data checkbox targets both roaming and local directories
under the native bundle identifier. The native default `preview-vault` is inside
that local tree: selecting this option can delete that vault. An external
`LOKLM_NATIVE_DATA_DIR` is not named by the template; an override placed inside
an installation or appdata directory is not thereby protected. Actual tests must
use disposable synthetic default and external vaults and compare their hashes
before and after reinstall, both upgrade paths and ordinary uninstall. Exercise
the checked deletion option only against disposable data in an isolated account
or VM. Verify the original Electron identity and data remain unchanged throughout.

## Validation boundary

The merged configuration passed the official `tauri-cli-v2.11.2`
`crates/tauri-cli/schema.json` (SHA256
`629adb16db48fff1b71d76195340f00bd8059c091d19eb1c27cd7aea54335af6`).
PowerShell parsing passed. Three executed negative checks rejected a test-feature
manifest, an alternate executable path and an invalid hash before packaging.
The positive admitted-binary check passed for the integrated normal executable
SHA256 `12eb3251673013cf2b41472c79e9a69391841c330019d35cff71262c03da6811`;
that executable's UI acceptance remains separately owned by the desktop worker.

Configuration and packaging orchestration are prepared. Actual installer
generation, installed-executable validation, uninstall/reinstall and clean-host
WebView2 recovery remain pending until their evidence is recorded. Local
candidates are unsigned: no trusted publisher, SmartScreen reputation, updater
or signing claim is made. The existing notices explicitly acknowledge that a
complete transitive license-text inventory still needs review before public
distribution. Models are not included or downloaded by this installer.
