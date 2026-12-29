#!/usr/bin/env bash
# Run manually after quitting LokLM and verifying an independent backup.
set -euo pipefail
root=$(cd -P -- "${1:?Supply the LokLM installation directory}" && pwd)
script="$root/uninstall.sh"
[[ -f "$root/loklm" && -f "$script" && ! -L "$script" ]]
grep -Eq '"installerVersion"[[:space:]]*:[[:space:]]*"0\.7\.[45]"' "$root/loklm-tier.json"
grep -Fq 'rm -rf' "$script"
for exe in /proc/[0-9]*/exe; do
  if [[ "$exe" -ef "$root/loklm" ]]; then echo 'Close LokLM first.' >&2; exit 1; fi
done
temp=$(mktemp "$root/.guard-XXXXXXXX")
printf '%s\n' '#!/usr/bin/env bash' "echo 'Uninstall disabled to protect your data. Back up your vault before upgrading to a fixed installer.' >&2" 'exit 1' > "$temp"
chmod 700 "$temp"
mv -T -- "$temp" "$script"
echo 'Legacy uninstall disabled. Do not reinstall or update using 0.7.4 or 0.7.5.'
