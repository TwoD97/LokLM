# Default uninstall keeps both portable and profile data.
param([switch]$DeleteData)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$profileDir = Join-Path $env:APPDATA 'loklm'
$exe = Join-Path $root 'LokLM.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or !(Test-Path -LiteralPath (Join-Path $root 'loklm-tier.json') -PathType Leaf)) {
    throw 'Missing LokLM installation marker. Nothing removed.'
}
if (Get-Process -Name LokLM -ErrorAction SilentlyContinue | Where-Object { !$_.Path -or $_.Path -eq $exe }) {
    throw 'Close LokLM before uninstalling.'
}
function Remove-LokLMItem([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        if ((Get-Item -Force -LiteralPath $Path).Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Refusing to remove a linked path: $Path"
        }
        Remove-Item -LiteralPath $Path -Recurse -Force
    }
}
if ($DeleteData) {
    Write-Output "Permanently erase ALL LokLM vaults and workspaces under $root\data and $profileDir (including backups and other installs sharing this profile)?"
    if ((Read-Host 'Type DELETE to erase them or press Enter to cancel') -cne 'DELETE') { throw 'Cancelled' }
    if ((Test-Path -LiteralPath $profileDir) -and ((Get-Item -Force -LiteralPath $profileDir).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Linked profile. Nothing removed.'
    }
    foreach ($name in 'data','workspaces','loklm.vault','loklm.vault.bak','loklm.vault.tmp') {
        Remove-LokLMItem (Join-Path $profileDir $name)
    }
    Remove-LokLMItem (Join-Path $root 'data')
} else {
    Write-Output 'Keeping all vaults and workspaces. Use -DeleteData at uninstall only if you intend to erase them.'
}
# INSTALLER_OS_CLEANUP
foreach ($name in 'LokLM.exe','models','resources','locales','loklm-tier.json','chrome_100_percent.pak','chrome_200_percent.pak','d3dcompiler_47.dll','dxcompiler.dll','dxil.dll','ffmpeg.dll','icudtl.dat','libEGL.dll','libGLESv2.dll','LICENSE.electron.txt','LICENSES.chromium.html','resources.pak','snapshot_blob.bin','v8_context_snapshot.bin','vk_swiftshader_icd.json','vk_swiftshader.dll','vulkan-1.dll') {
    Remove-LokLMItem (Join-Path $root $name)
}
Remove-Item -LiteralPath $PSCommandPath -Force
if (!(Get-ChildItem -LiteralPath $root -Force)) { [IO.Directory]::Delete($root, $false) }
