# Windows installer candidate

## Current artifact boundary — 2026-12-01

The accepted local installer and portable package are still the 2026-11-29
artifacts documented below and in the
[closure record](evidence/windows-cuda-preview-20261129/closure.json):
`E:/LokLM-Releases/LokLM-Native-Preview-0.1.0-CUDA-sm120a-setup.exe` and
`E:/LokLM-Releases/Windows-CUDA-Preview-20261129/`. Later source and normal
executable acceptance do not update these packages or extend their acceptance.

The newer Writing normal executable is 56,643,584 bytes, source `86248c72`,
SHA256 `d3a4c5760cd1edc121137ccb89fd0f999ca4ba6dc81b188aa337e086a127b313`.
Its [manifest](evidence/writing-native-20261201/manifest.json) records successful
build/native UI checks and a separate actual CUDA Writing smoke. Positive UI
rewrite/copy checks used adapters; real native GUI positive-model IPC, actual OS
clipboard and general Writing quality remain unaccepted. Earlier
[Notes](ORGANIZER_NATIVE.md) and [Calendar/Todos](CALENDAR_NATIVE.md) acceptance
belongs to their own binaries. None of these newer binaries has replaced the
released installer/portable. The newer Translation executable is 56,790,016 bytes,
SHA256 `469e1ff256a7a423b3d74a8e3532d3ec01c4534aeb7c91a28288e6e506b94f5b`.
Its [manifest](evidence/translation-native-20261201/manifest.json) records passing
build/native UI checks and a completed separate GPU run with paragraph/repetition
quality failures. It is not a newly accepted installer or portable package.

Packaging gates still include a packaged GPU inference retest, clean-host and
future-version upgrade checks, interactive uninstall deletion-checkbox acceptance,
40 unresolved dependency notice texts and public distribution review. Full
original feature and Mistral parity, equivalent UI framework performance and
GTX 1080 Ti acceptance also remain open; the existing `120a-real` local package
was accepted on RTX 5090. The earlier
[GPU document runtime](GPU_DOCUMENT_INTEGRATION.md) and newer
[Writing checks](WRITING_NATIVE.md) do not close these gates. Historical sections
below preserve their original dates, failures and validation boundaries.

## Current local CUDA preview — 2026-11-29

The local Windows preview milestone is accepted. Installer:
`E:/LokLM-Releases/LokLM-Native-Preview-0.1.0-CUDA-sm120a-setup.exe`,
399,957,940 bytes, SHA256
`2a2aa2f8b4f015c3534d38c55ce200fa98c09a3ef123f59419434ded6e6fe0f6`.
The [closure record](evidence/windows-cuda-preview-20261129/closure.json) binds
37 evidence files, exact source hashes, limitations and both executable hashes.
This is an unsigned local preview, not completion of all original parity or a
publicly distributable release.

Actual isolated installer acceptance passed in 83.750 seconds: current-user
installation, installed UI startup/history/citation/restart, same-version
reinstall, and uninstall using `/UPDATE` to preserve any previous preview shell
history/autostart. Every installed payload file matched its expected hash.
The copied external encrypted vault and one fresh default-data sentinel survived
reinstall/uninstall unchanged; the test's new registry preferences and sentinel
were cleaned up, and zero owned processes remained. A pre-existing Preview
registration or running native app would have stopped this test before install.
The installed source-reader screenshot was inspected and readable.

Packaging history is retained: inline configuration hit the Windows argument
limit; cross-volume resource paths were mishandled by the installed Tauri
resolver; long unnormalized relative notice paths exceeded NSIS's path limit.
The final attempt used a config file and verified same-volume resources with
short absolute paths. NSIS generated the installer successfully. Tauri embeds
an EXE whose one `__TAURI_BUNDLE_TYPE_VAR_UNK` marker becomes `NSS`, then restores
its staging EXE to the original bytes. An initially incorrect post-check rejected
that restoration. Its failure record remains unchanged; independent reconciliation
verified source/package integrity and the actual installed three-byte-only
transformation, without repeating the completed build. The corrected final
wrapper was not re-run merely to recreate the installer. Four integrity tests
cover the exact marker and narrowly allowed Cargo normalization; arbitrary
manifest changes are preserved and rejected.

The accepted document/GPU integration has been preserved in commit `e94c8e81`.
Recovery verified 2,191 unique admitted source/dist inputs, all 49 archived
acceptance evidence files, and the unchanged normal EXE `c9128508...` (52,784,128
bytes). Its earlier actual GPU document-revision acceptance remains in
[GPU_DOCUMENT_INTEGRATION.md](GPU_DOCUMENT_INTEGRATION.md); those runs were not
repeated during Macro training.

The local package is `E:/LokLM-Releases/Windows-CUDA-Preview-20261129/`.
`stage-cuda-preview.py` copies the accepted normal EXE, the two exact CUDA 13.3
cuBLAS DLLs, three Microsoft VC143 CRT DLLs from the installed redistributable
directory, notices and instructions. It never copies Windows or NVIDIA driver
DLLs. The native DLL policy is separate from the historical common-only
`package-windows.ps1` path, which still rejects GPU manifests.

This binary was built with `CMAKE_CUDA_ARCHITECTURES=120a-real` and accepted on
the RTX 5090. It is not an all-NVIDIA build and is not suitable for the GTX 1080
Ti. WebView2 and a compatible NVIDIA driver remain system prerequisites.
Models are not bundled or downloaded. The package is for local testing;
unresolved notices and release gates remain explicit.

The CUDA-feature notice collector passes eight provenance checks. The collected
435-package inventory retains 40 missing-text entries (collector exit 2), with
no substitutions or false complete-license claim. The package verifier passes
11 synthetic tests covering changed inputs, UI-test substitution, architecture
drift, common-only notice graphs, extra DLLs, path escapes, duplicate targets,
copy corruption and preserving an existing destination. Installed NVIDIA
EULA/LICENSE are copied verbatim; attachment A identifies versioned cuBLAS
libraries. Microsoft DLLs come from `VC/Redist/MSVC`, not System32. See the
[NVIDIA redistribution guidance](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/)
and [Microsoft runtime deployment guidance](https://learn.microsoft.com/en-us/cpp/windows/redistributing-visual-cpp-files?view=msvc-170).

The first package smoke attempt failed before application launch because of a
Windows ESM import URL in the new harness. After fixing that harness import,
attempt 2 passed in 17.563 seconds: normal EXE startup/unlock, copied encrypted
history/citation reading, restart, exact app-local CUDA/CRT module paths and
graceful closure. PATH contained only Windows/System32 and Windows. GPU inventory
was never discovered and all three model slots remained unloaded. Both library
and source-reader screenshots were inspected. The Windows Job had zero remaining
processes before and after cleanup. This proves package startup on this host,
not clean-host installation or model execution from the packaged directory.

Inputs and current evidence are preserved under
`native/artifacts/cuda-preview-input-20261129`,
`native/artifacts/cuda-preview-smoke-20261129-attempt1` and `attempt2`.
The package report is immutable staging evidence; later runtime/installer
results are recorded separately instead of changing its historical flags.

Reproduce package verification without compiling or launching anything:

```powershell
python -B native/scripts/test_stage_cuda_preview.py
python -B native/scripts/stage-cuda-preview.py --verify-package `
  --manifest native/artifacts/cuda-preview-input-20261129/input.json `
  --output E:/LokLM-Releases/Windows-CUDA-Preview-20261129
```

`package-cuda-preview.ps1` validates this package and its completed no-model smoke
before invoking bundle-only Tauri with `--features gpu-cuda`. It preserves the
preview identity and current-user install, maps DLLs to the application root,
copies notices, uses a fresh owned target, and rechecks source/package integrity
after success or failure. Its default is validation only. The separate
`supervise-cuda-preview-package.py` limits actual bundling to two CPU cores,
600 seconds and a five-GiB free-RAM stop floor. No application, model or installer
is launched by that packaging command.

### Manual testing

1. On the current Windows/RTX 5090 machine, wait until Macro training/evaluation
   releases the GPU before any model test. For a no-model check, open the staged
   `loklm-native.exe` and use a copy of a test vault, never the only original.
2. Unlock, select a workspace, open Library and an existing conversation, and
   open its saved citation. Text and source identity should be readable; restart
   should retain the copied encrypted history. The supplied smoke uses only the
   repository's synthetic fixture and an isolated profile.
3. Test with CUDA Toolkit absent from PATH. The five supplied CUDA/CRT DLLs
   should load from the application directory. WebView2 and the NVIDIA driver
   remain installed system prerequisites.
4. After a separate model window is available, select the explicit GPU and
   existing pinned Qwen/BGE models, index a synthetic document, ask, refresh the
   source, reindex and ask again. Verify citations refer to the replacement
   revision. This package-level model gate remains pending.
5. The isolated install/same-version-reinstall/update-mode-uninstall checks
   above passed. Clean-host setup, a future-version upgrade and interactive
   uninstall with its data-deletion checkbox remain separate gates. Keep the
   original Electron app and vault intact.

## Historical common-only packaging work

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
manifest may refer to `native/target/release/loklm-native.exe`, or to an absolute
normal `release/loklm-native.exe` under the owned local-appdata `LokLM-build-cache`
with `externalTaskLocalTarget: true`. Both require exact admitted bytes/hash.
Do not bundle while another build can replace the admitted executable. Neither
path is overwritten: bundling copies it into a fresh staging target below that
cache. Validation alone creates no stage and runs no Cargo/Tauri command.
This packaging path admits common-only binaries. A non-null
`compiledGpuBackend` or declared GPU feature is rejected until GPU runtime DLLs,
redistributable notices, resource mapping and Tauri feature/config forwarding
have their own admitted policy. External manifests must explicitly record a
null backend and features; legacy manifests without these fields are supported
only at the historical default normal path. An executable hash alone does not
establish a distributable CUDA/Vulkan package.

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
graph subsequently received its matched inventory and accepted normal executable
`49757ea7...`, documented below. The default-target-only restriction was removed
by the isolated staging slice; actual NSIS generation and installation remain
pending. Earlier default-path validator results remain historical evidence.

The offline regression command is `python native/scripts/test_collect_licenses.py`.
Its seven checks include a complete synthetic inventory with a first-party
member, a vendored notice and a missing vendored notice; the last must remain
missing and return a nonzero result. No Cargo process, build or download runs in
these checks.

From the repository root, validate without compilation or packaging:

```powershell
pwsh -File native/scripts/package-windows.ps1 `
  -BuildManifest docs/migration/evidence/windows-gpu-common-executable-20261121.json `
  -LicenseInventoryManifest native/artifacts/license-inventory-gpu-common-20261121/manifest.json
```

Select the manifest of the actual accepted candidate. A changed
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

This runs `cargo tauri bundle --ci --no-sign --bundles nsis --target x86_64-pc-windows-msvc --config <JSON>`
with the validated effective installer overlay in `native/desktop`; it does not run a compiler,
install the result, launch the app or access a vault. The installed Tauri CLI
must support these flags (preparation used 2.11.2). First packaging may download
NSIS tooling. The script rejects changed source/bundle/notice/binary inputs after
bundling, requires one new installer, and writes its size/hash plus input
manifest/config hashes inside the fresh task-local stage. A second packager
cannot share its lock under ignored `native/artifacts`. Inspect the
owner before removing a leftover lock; the script never removes an existing one.

## Explicit target staging

Tauri CLI 2.11.2 obtains Cargo's target directory through metadata, then appends
the selected target triple and release profile. Its CLI target takes precedence
over configured `build.target`; see the pinned
[Rust interface](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.11.2/crates/tauri-cli/src/interface/rust.rs)
(`RustAppSettings::new`, `get_cargo_metadata`, `get_target_dir`) and
[bundle option forwarding](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.11.2/crates/tauri-cli/src/bundle.rs).
An environment target directory alone is insufficient to identify the binary.

The packager therefore stages only the exact admitted executable at
`<fresh-cache-stage>/x86_64-pc-windows-msvc/release/loklm-native.exe`, supplies
that triple explicitly to the CLI, and temporarily sets `CARGO_TARGET_DIR` to
the stage and `CARGO_BUILD_TARGET` to the same triple. Offline Cargo metadata and
two jobs are scoped to this invocation too. All four environment variables are
restored on success or failure, including absence. The original default target,
accepted short build target and every prior stage remain untouched. Existing
stage paths, outside-cache sources, alternate streams, reparse ancestors,
changed hashes/lengths and non-normal manifests are rejected.

Every admitted tracked source and current bundle hash is checked before
packaging. Existing manifests without `bundleHashes` retain default-path
compatibility but explicitly report `legacyBundleAdmission: true`; their current
bundle still gets a before/after snapshot, without inventing historical bundle
admission. Both workspace/desktop Cargo manifests, lock, configuration, package
helpers, selected notice manifest and distribution notices are also snapshotted.
After the bundler returns or throws, the packager checks the complete set again,
including added bundle files, source/staged executable hashes and notice contents.
This matters because Tauri's `Rust::new` can rewrite desktop `Cargo.toml` during
bundle-only initialization. A rewrite rejects the candidate and is preserved
for review; the script does not silently restore source or accept changed bytes.

Each fresh stage receives `admission.json`, then an installer report on success
or `failed-report.json` on failure. A failed stage is retained. These checks are
pre/post integrity checks, not a claim of protection against an adversarial
concurrent filesystem writer or proof of installed-executable contents.

The new offline fixture command is:

```powershell
pwsh -NoProfile -File native/scripts/test-package-target-input.ps1
```

It passed 27 checks: default/external admission, GPU backend/feature refusal,
missing external backend metadata, wrong sizes/hashes/flags/paths,
live and dangling reparse points, fresh exact-layout staging, existing stage
rejection, conflicting inherited target variables, explicit CLI triple,
success/failure environment restoration, admitted Cargo rewrite, extra bundle
files, legacy pre/post mutation and original executable preservation. The
unchanged notice selector passed its nine checks. Fixtures invoke no bundler,
Cargo, compiler, installer, network or application. Actual `49757ea7...`
validation reports 2,188 checked inputs, 435 notice packages and 40 unresolved
license texts; no installer or distribution acceptance follows from that result.
The validation-only report is retained at
`native/artifacts/packaging-external-target-validation-20261121.json` (SHA256
`d75372641358d613be8b00d0a7b5bb8f100ddd07a4901b788c95716ea1e3710f`).
After the final common-only metadata guard was added, direct admission of the
same actual executable passed again; the 27 fixtures include that guard's
failure paths. No bundle/Tauri/Cargo/compiler invocation was performed in this
staging implementation slice. Real metadata target selection, NSIS output,
runtime DLL inclusion and installed-binary verification remain separate gates.

## Manual testing

For the notice audit, choose one matched package in the evidence report and
compare the cached original manifest with the captured upstream bytes and exact
URL. Verify its notice hash. Check the two dirty publications and the unsupported
workspace syntax remain unresolved, and that the previously admitted inventory
has not changed. The six offline tests check the rejection rules automatically.

1. Run both `test-package-target-input.ps1` and
   `test-package-license-input.ps1` with `pwsh -NoProfile -File`. Expect 27 and
   nine passes without external commands. Run the validation-only example above;
   expect the admitted external executable and explicit x64 target, with
   `bundled: false`, and no new stage. A wrong binary/notice/source/bundle hash,
   existing stage or reparse path must fail. In a separately authorized bundle
   window, preserve and set conflicting `CARGO_TARGET_DIR`/`CARGO_BUILD_TARGET`
   values, then invoke `-Bundle`; verify the admission report and produced
   binary path use the fresh stage plus explicit x64 triple, and that both
   variables are restored afterward. Retain failures and check source/Cargo
   manifests remain unchanged before accepting any installer.
2. On an isolated Windows account/VM, record the installer and admitted binary
   SHA256. Leave the original Electron installation and vault untouched. Use a
   fresh synthetic vault directory, not a personal vault.
   Before bundling, validate the selected inventory and check its reported path,
   hash and dependency-resource entry. An old inventory with another lockfile
   must fail. The validator does not overwrite either inventory.
3. Run the installer in German, then separately English. It should offer only
   the native preview identity and install per user. Verify installation path,
   Start Menu entry and uninstall metadata are distinct from Electron. Do not
   approve replacing the original app if the displayed identity differs.
4. Verify the installed `loklm-native.exe` hash equals the admitted normal hash,
   and that `licenses` contains every configured notice. Launch with
   `LOKLM_NATIVE_DATA_DIR` pointing to the synthetic directory. Exercise create,
   unlock, import, source navigation, history, settings, lock and restart using
   the desktop acceptance guide; record any missing-runtime failure.
5. Repeat on a clean machine without WebView2, with network available: verify
   the bootstrapper installs the required runtime and the app launches. With
   network blocked, failure must be explicit and must not alter the original
   app or synthetic vault. This path has not yet been exercised.
6. Close the preview, uninstall only **LokLM Native Preview**, and verify the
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
Historical PowerShell parsing passed. Three then-executed negative checks
rejected a test-feature manifest, an alternate executable path and an invalid
hash before packaging. The alternate-path rule is now superseded only for an
explicit admitted external task-local normal executable as described above.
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
