# Desktop release procedure

1. Set the stable version in the root `package.json` and write `docs/releases/vX.Y.Z.md`. Tauri inherits the package version. Leave the website downloads disabled until the public hashes are verified.
2. In Actions, run **Release installer** on the candidate branch with the matching version, **platforms** set to `windows-linux` for 0.7.5 or `all` for 0.7.6 and later, and **publish unchecked**. This mode requires no publishing secrets. Keep the seven assets for 0.7.5 (ten for a full release), checksum files, manifests and verified index from the same run together. Platform artifacts expire after seven days.
3. Review the application and website checks, packaged restart tests, installer recovery tests and Lite installations on disposable Windows and Ubuntu runners. Full releases also require native Apple Silicon and Intel runners. A missing selected job blocks publication. The installation tests serve the app and applicable CUDA archives over loopback and download the pinned models from upstream. They hash the six installed model files, open the installed application twice, check Lite mode and persistence, and run the generated uninstaller. They exercise the installer backend without clicking through the outer installers. Check publisher trust, GPU functionality and upgrades separately.
4. After approval and merge, run **Release installer** on **main**, enter the matching version, select the same **platforms** and explicitly check **publish**. This rebuilds from main. The publisher requires an approved merged PR for the current tip, verifies the complete artifact set against all baked manifests and checks model endpoints. Only this job receives repository write access. It refuses existing releases and creates the tag once using the GitHub refs API. The files are uploaded to a draft. The publisher checks the exact asset inventory, downloads and hashes every draft file, and checks the asset IDs, main tip and tag again before making that draft public. Never push a tag manually.
5. The publisher downloads every public file, including the index and checksum sidecars, and compares byte counts and SHA-256. Review the generated `verified-website-data` artifact and submit its `releases.ts` as a separate website PR. Only the normal website process deploys that change.

## Recovery

A missing or mismatched draft asset stops publication. The release stays private and website download buttons stay disabled. If a tag or draft already exists, investigate and use a new patch version. Never replace a file whose hash is baked into an installer. A public verification failure can leave a visible release. Withhold website links and announcements until it is resolved.

## Signing

Windows and Linux installers are unsigned. The macOS app has an ad-hoc signature without Developer ID or notarization. Preserve OS trust checks. A checksum verifies file integrity but cannot establish publisher identity.

## Local Mac packaging

`build-mac-payloads.mjs` builds only its host architecture. To aggregate a universal download wizard locally, collect both `payload-mac-arm64.tar.zst` and `payload-mac-x64.tar.zst` plus their SHA256 sidecars from native builds into `release/`. The archive/DMG steps verify both archives first. Do not cross-build by reusing the other architecture's `node_modules`; the release workflow provides separate runners for this purpose.

Mac dependency installation also rebuilds Whisper from pinned sources. The upstream 1.1.0 package contains ARM64 binaries in both Mac directories and absolute build-machine library search paths. The repair requires Xcode command-line tools, CMake and Git; it must succeed before packaging. Native CI checks the addon on both architectures, including loading an isolated copy outside the build directory. Release verification repeats the check on the extracted delivery archive. These load checks do not establish end-to-end transcription quality.

Linux dependency installation builds the same pinned sources with Vulkan enabled, plus a pinned build-time shader compiler. Install `build-essential cmake git python3 libvulkan-dev binutils` before running `pnpm install` on Ubuntu. Official Linux builds run on Ubuntu 22.04 and enforce its GLibC/libstdc++ compatibility limits on the packaged addon. Development builds on newer distributions validate against their own host runtime; they do not establish compatibility with Ubuntu 22.04. The Debian package declares `libvulkan1`; users of the `.run` installer must have that runtime loader and a suitable GPU driver installed.

Current runner labels are documented by [GitHub](https://docs.github.com/en/actions/reference/runners/github-hosted-runners). Tauri documents [package-derived version configuration](https://v2.tauri.app/reference/config/#version) and [the universal Apple target](https://v2.tauri.app/distribute/app-store/).
