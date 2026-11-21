[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$BuildManifest,
    [string]$LicenseInventoryManifest,
    [switch]$Bundle
)

# Validation is the default. Bundling never compiles, installs or launches the app.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repoRoot = [IO.Path]::GetFullPath((Join-Path $nativeRoot '..'))
$desktopRoot = Join-Path $nativeRoot 'desktop'
$executable = Join-Path $nativeRoot 'target/release/loklm-native.exe'
$baseConfig = Join-Path $desktopRoot 'tauri.conf.json'
$installerConfig = Join-Path $desktopRoot 'tauri.installer.conf.json'
. (Join-Path $PSScriptRoot 'package-license-input.ps1')
$manifestPath = (Resolve-Path -LiteralPath $BuildManifest).Path
$manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
if ($manifest.normalExecutable -ne $true) { throw 'Only an admitted normal executable can be packaged.' }
if ($manifest.executable -ne 'native/target/release/loklm-native.exe') {
    throw 'Build manifest must identify the normal release executable at the default target path.'
}
if ($manifest.sha256 -notmatch '^[a-fA-F0-9]{64}$') { throw 'Invalid executable SHA256 in manifest.' }
if ($env:CARGO_TARGET_DIR) { throw 'Unset CARGO_TARGET_DIR; this script packages only the default native target.' }
$binaryHash = (Get-FileHash -LiteralPath $executable -Algorithm SHA256).Hash.ToLowerInvariant()
if ($binaryHash -ne $manifest.sha256.ToLowerInvariant()) { throw 'Executable differs from the admitted build manifest.' }
if ((Get-Item -LiteralPath $executable).Length -ne $manifest.bytes) { throw 'Executable size differs from manifest.' }
$configInput = @($manifest.trackedInputs | Where-Object { $_.path -eq 'native/desktop/tauri.conf.json' })
if ($configInput.Count -ne 1 -or
    (Get-FileHash -LiteralPath $baseConfig -Algorithm SHA256).Hash -ne $configInput[0].sha256) {
    throw 'Base Tauri configuration differs from the admitted build.'
}
$config = Get-Content -Raw -LiteralPath $baseConfig | ConvertFrom-Json
if ($config.identifier -ne 'com.loklm.native.preview' -or $config.productName -ne 'LokLM Native Preview') {
    throw 'Candidate installer must retain the separate native preview identity.'
}
$overlay = Get-Content -Raw -LiteralPath $installerConfig | ConvertFrom-Json
foreach ($property in $overlay.PSObject.Properties.Name) {
    if ($property -notin @('$schema', 'bundle')) { throw 'Installer overlay may only change bundle settings.' }
}
if ($overlay.bundle.windows.nsis.installMode -ne 'currentUser') { throw 'Candidate must install per user.' }
if ($config.build.PSObject.Properties['beforeBundleCommand'] -and $config.build.beforeBundleCommand) {
    throw 'Bundle-only packaging must not execute a beforeBundleCommand hook.'
}
foreach ($name in @('tauri.windows.conf.json', 'tauri.windows.conf.json5', 'tauri.windows.conf.toml', 'Tauri.windows.toml')) {
    if (Test-Path -LiteralPath (Join-Path $desktopRoot $name)) {
        throw 'A platform configuration must be separately admitted before packaging.'
    }
}
$lockInput = @($manifest.trackedInputs | Where-Object { $_.path -eq 'native/Cargo.lock' })
if ($lockInput.Count -ne 1) { throw 'Admitted build must have exactly one lockfile hash.' }
if (-not $LicenseInventoryManifest) {
    $LicenseInventoryManifest = Join-Path $nativeRoot 'artifacts/license-inventory/manifest.json'
}
$licenseInput = Resolve-PackageLicenseInput -NativeRoot $nativeRoot `
    -InventoryManifest $LicenseInventoryManifest -ExpectedLockHash $lockInput[0].sha256
$inventory = $licenseInput.Manifest
$dependencyResource = @($overlay.bundle.resources.PSObject.Properties | Where-Object { $_.Value -eq 'licenses/dependencies/' })
if ($dependencyResource.Count -ne 1) { throw 'Installer must have exactly one dependency-notice resource.' }
$overlay.bundle.resources.PSObject.Properties.Remove($dependencyResource[0].Name)
$overlay.bundle.resources | Add-Member -NotePropertyName $licenseInput.Resource -NotePropertyValue 'licenses/dependencies/'
foreach ($resource in $overlay.bundle.resources.PSObject.Properties.Name) {
    if (-not (Test-Path -LiteralPath (Join-Path $desktopRoot $resource))) {
        throw "Missing distribution notice: $resource"
    }
}
$effectiveConfig = $overlay | ConvertTo-Json -Depth 20 -Compress
$effectiveConfigHash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($effectiveConfig))).ToLowerInvariant()
$report = [ordered]@{
    schema = 1
    validationPassed = $true
    bundled = $false
    normalExecutableSha256 = $binaryHash
    buildManifestSha256 = (Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash.ToLowerInvariant()
    sourceCommit = $manifest.sourceCommit
    installerConfigSha256 = (Get-FileHash -LiteralPath $installerConfig -Algorithm SHA256).Hash.ToLowerInvariant()
    identifier = $config.identifier
    version = $config.version
    signing = 'unsigned local candidate'
    installTested = $false
    fullDependencyLicenseInventoryReviewed = $false
    licensePackageCount = $inventory.packageCount
    missingLicenseTextCount = @($inventory.missingText).Count
    licenseInventorySha256 = $licenseInput.Sha256
    licenseInventoryManifest = $licenseInput.Path
    dependencyResource = $licenseInput.Resource
    effectiveInstallerConfigSha256 = $effectiveConfigHash
}
if (-not $Bundle) { $report | ConvertTo-Json -Depth 6; return }

$cargo = (Get-Command cargo -ErrorAction Stop).Source
$artifactRoot = Join-Path $nativeRoot 'artifacts'
[IO.Directory]::CreateDirectory($artifactRoot) | Out-Null
$lockPath = Join-Path $artifactRoot 'installer-packaging.lock'
# Never clear another packager's lock. A leftover lock needs owner inspection.
$lock = [IO.File]::Open($lockPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
try {
    $startedUtc = [DateTime]::UtcNow
    Push-Location $desktopRoot
    try {
        & $cargo tauri bundle --ci --no-sign --bundles nsis --config $effectiveConfig
        if ($LASTEXITCODE -ne 0) { throw "Tauri bundler failed with exit $LASTEXITCODE." }
    } finally { Pop-Location }
    if ((Get-FileHash -LiteralPath $executable -Algorithm SHA256).Hash.ToLowerInvariant() -ne $binaryHash) {
        throw 'Executable changed during bundling; discard the candidate and coordinate build ownership.'
    }
    $installers = @(Get-ChildItem -LiteralPath (Join-Path $nativeRoot 'target/release/bundle/nsis') -Filter '*-setup.exe' |
        Where-Object { $_.LastWriteTimeUtc -ge $startedUtc })
    if ($installers.Count -ne 1) { throw 'Expected exactly one newly generated NSIS installer.' }
    $report.bundled = $true
    $report['installer'] = @{
        path = $installers[0].FullName
        bytes = $installers[0].Length
        sha256 = (Get-FileHash -LiteralPath $installers[0].FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $report['completedUtc'] = [DateTime]::UtcNow.ToString('o')
    $reportPath = Join-Path $artifactRoot ('installer-' + $binaryHash.Substring(0, 12) + '.json')
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding UTF8
    $report | ConvertTo-Json -Depth 6
} finally {
    $lock.Dispose()
    Remove-Item -LiteralPath $lockPath
}
