#!/usr/bin/env bash
set -euo pipefail
root=$(cd -P -- "$(dirname -- "$0")" && pwd)
config="${XDG_CONFIG_HOME:-$HOME/.config}"
profile="$config/loklm"
if [[ ! -f "$root/loklm" || ! -f "$root/loklm-tier.json" || "$root" == / ]]; then
  echo 'Missing LokLM installation marker. Nothing removed.' >&2
  exit 1
fi
for exe in /proc/[0-9]*/exe; do
  if [[ "$exe" -ef "$root/loklm" ]]; then echo 'Close LokLM before uninstalling.' >&2; exit 1; fi
done
if [[ "${1:-}" == --delete-data ]]; then
  echo "Permanently erase ALL LokLM vaults and workspaces under $root/data and $profile (including backups and other installs sharing this profile)?"
  echo 'Type DELETE to erase them or press Enter to cancel.'
  read -r answer
  [[ "$answer" == DELETE && ! -L "$profile" ]] || exit 1
  rm -rf -- "$root/data" "$profile/data" "$profile/workspaces" "$profile/loklm.vault"{,.bak,.tmp}
else
  echo 'Keeping all vaults and workspaces. Use --delete-data at uninstall only if you intend to erase them.'
fi
rm -f -- "${XDG_DATA_HOME:-$HOME/.local/share}/applications/loklm.desktop" "$HOME/Desktop/loklm.desktop" "$config/autostart/loklm.desktop"
if [[ ! -L "$profile" ]]; then rm -f -- "$profile/install-manifest.json"; fi
cd /
for name in loklm models resources locales loklm-tier.json chrome-sandbox chrome_crashpad_handler chrome_100_percent.pak chrome_200_percent.pak icudtl.dat libEGL.so libffmpeg.so libGLESv2.so libvk_swiftshader.so libvulkan.so.1 LICENSE.electron.txt LICENSES.chromium.html resources.pak snapshot_blob.bin v8_context_snapshot.bin vk_swiftshader_icd.json uninstall.sh; do
  rm -rf -- "$root/$name"
done
rmdir --ignore-fail-on-non-empty -- "$root"
