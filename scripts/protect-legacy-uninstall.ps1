# Run manually after quitting LokLM and verifying an independent backup.
# Leave the registry entry intact and make its old destructive command inert.
param([Parameter(Mandatory=$true)][string]$InstallDir)
$ErrorActionPreference = 'Stop'
$file = Join-Path $InstallDir 'Uninstall LokLM.ps1'
$marker = Get-Content -Raw -LiteralPath (Join-Path $InstallDir 'loklm-tier.json') | ConvertFrom-Json
if ($marker.installerVersion -notin @('0.7.4','0.7.5')) { throw 'Expected a 0.7.4 or 0.7.5 installation.' }
if (!(Test-Path -LiteralPath (Join-Path $InstallDir 'LokLM.exe') -PathType Leaf)) { throw 'Missing LokLM.exe' }
if ((Get-Item -LiteralPath $file -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected link' }
if (!(Select-String -LiteralPath $file -SimpleMatch 'rmdir /s /q' -Quiet)) { throw 'Expected the original unsafe uninstaller.' }
if (Get-Process -Name LokLM -ErrorAction SilentlyContinue | Where-Object { !$_.Path -or $_.Path -eq (Join-Path $InstallDir 'LokLM.exe') }) {
    throw 'Close LokLM first.'
}
$new = $file + '.' + [Guid]::NewGuid().ToString() + '.tmp'
[IO.File]::WriteAllText($new, "throw 'Uninstall disabled to protect your data. Back up your vault before upgrading to a fixed installer.'")
[IO.File]::Replace($new, $file, [System.Management.Automation.Language.NullString]::Value)
Write-Output 'Legacy uninstall disabled. Do not reinstall or update using 0.7.4 or 0.7.5.'
