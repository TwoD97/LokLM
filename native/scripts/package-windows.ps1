[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$BuildManifest,
    [string]$LicenseInventoryManifest,
    [string]$SidecarManifest,
    [switch]$Bundle
)

# Validation is the default. Bundling never compiles, installs or launches the app.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repoRoot = [IO.Path]::GetFullPath((Join-Path $nativeRoot '..'))
$desktopRoot = Join-Path $nativeRoot 'desktop'
$baseConfig = Join-Path $desktopRoot 'tauri.conf.json'
$installerConfig = Join-Path $desktopRoot 'tauri.installer.conf.json'
. (Join-Path $PSScriptRoot 'package-license-input.ps1')
. (Join-Path $PSScriptRoot 'package-target-input.ps1')
. (Join-Path $PSScriptRoot 'package-sidecar-input.ps1')
$sidecars = if ($SidecarManifest) { Resolve-PackageSidecars $SidecarManifest } else { $null }
$cacheRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'LokLM-build-cache'
$manifestPath = (Resolve-Path -LiteralPath $BuildManifest).Path
$manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
$executable = Resolve-PackageExecutable -NativeRoot $nativeRoot -Manifest $manifest -CacheRoot $cacheRoot
$binaryHash = (Get-FileHash -LiteralPath $executable -Algorithm SHA256).Hash.ToLowerInvariant()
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
$protectedPaths = @($manifestPath, $baseConfig, $installerConfig,
    (Join-Path $nativeRoot 'Cargo.toml'), (Join-Path $nativeRoot 'Cargo.lock'),
    (Join-Path $desktopRoot 'Cargo.toml'), $PSCommandPath,
    (Join-Path $PSScriptRoot 'package-target-input.ps1'), (Join-Path $PSScriptRoot 'package-license-input.ps1'),
    $licenseInput.Path)
if ($null -ne $sidecars) {
    $protectedPaths += @($sidecars.Path, (Join-Path $PSScriptRoot 'package-sidecar-input.ps1'))
    $protectedPaths += @($sidecars.Files.Values | ForEach-Object Source)
}
foreach ($resource in $overlay.bundle.resources.PSObject.Properties.Name) {
    $path = Join-Path $desktopRoot $resource
    if (-not (Get-Item -LiteralPath $path).PSIsContainer) { $protectedPaths += $path }
}
$inputsBefore = Get-PackageInputSnapshot -RepoRoot $repoRoot -Manifest $manifest -AdditionalPaths $protectedPaths
$report = [ordered]@{
    schema = 2
    validationPassed = $true
    bundled = $false
    normalExecutableSha256 = $binaryHash
    normalExecutable = $executable
    targetTriple = 'x86_64-pc-windows-msvc'
    staging = 'fresh owned cache target required only for Bundle'
    admittedInputsChecked = $inputsBefore.Count
    legacyBundleAdmission = -not [bool]$manifest.PSObject.Properties['bundleHashes']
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
    sidecarResources = if ($null -ne $sidecars) { $sidecars.Files.Count } else { 0 }
}
if (-not $Bundle) { $report | ConvertTo-Json -Depth 6; return }

$cargo = (Get-Command cargo -ErrorAction Stop).Source
$artifactRoot = Join-Path $nativeRoot 'artifacts'
Assert-PackageLocalPath -Path $artifactRoot -AllowMissing | Out-Null
[IO.Directory]::CreateDirectory($artifactRoot) | Out-Null
$lockPath = Join-Path $artifactRoot 'installer-packaging.lock'
# Never clear another packager's lock. A leftover lock needs owner inspection.
$lock = [IO.File]::Open($lockPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
$stage = $null
try {
    $stage = New-PackageBinaryStage -CacheRoot $cacheRoot `
        -StagePath (Join-Path $cacheRoot ('bundle-' + [Guid]::NewGuid().ToString('N'))) `
        -Executable $executable -Sha256 $binaryHash -Bytes $manifest.bytes
    $report.staging = $stage.Target
    if ($null -ne $sidecars) {
        $sidecarStage = Copy-PackageSidecars $sidecars (Join-Path $stage.Target 'sidecars')
        foreach ($tree in $sidecars.Trees) {
            $source = (Join-Path $sidecarStage $tree).Replace('\', '/')
            $overlay.bundle.resources | Add-Member -NotePropertyName $source -NotePropertyValue "$tree/"
        }
        $effectiveConfig = $overlay | ConvertTo-Json -Depth 20 -Compress
        $report.effectiveInstallerConfigSha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($effectiveConfig))).ToLowerInvariant()
        $report['sidecarManifestSha256'] = (Get-FileHash -LiteralPath $sidecars.Path -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $bundleArguments = Get-PackageBundleArguments -Stage $stage -Config $effectiveConfig
    $report['bundleArguments'] = $bundleArguments
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $stage.Target 'admission.json') -Encoding UTF8
    $startedUtc = [DateTime]::UtcNow
    try {
        Invoke-PackageTargetScope -Stage $stage -Action {
            Push-Location $desktopRoot
            try {
                & $cargo @bundleArguments
                if ($LASTEXITCODE -ne 0) { throw "Tauri bundler failed with exit $LASTEXITCODE." }
            } finally { Pop-Location }
        }
    } finally {
        # Rust::new may rewrite desktop/Cargo.toml even for bundle-only commands.
        # Inspect on BOTH success and failure; preserve any changed source for review.
        $inputsAfter = Get-PackageInputSnapshot -RepoRoot $repoRoot -Manifest $manifest -AdditionalPaths $protectedPaths
        Assert-PackageSnapshotEqual -Before $inputsBefore -After $inputsAfter
        Assert-PackageBinary -Path $executable -Sha256 $binaryHash -Bytes $manifest.bytes
        Assert-PackageBinary -Path $stage.Executable -Sha256 $binaryHash -Bytes $manifest.bytes
        if ($null -ne $sidecars) {
            foreach ($relative in $sidecars.Files.Keys) {
                $entry = $sidecars.Files[$relative]
                Assert-PackageBinary (Join-Path $sidecarStage $relative) $entry.Hash $entry.Bytes
            }
        }
        $noticeAfter = Resolve-PackageLicenseInput -NativeRoot $nativeRoot `
            -InventoryManifest $LicenseInventoryManifest -ExpectedLockHash $lockInput[0].sha256
        if ($noticeAfter.Sha256 -ne $licenseInput.Sha256) { throw 'Notice inventory changed during bundling.' }
    }
    $report['sourceIntegrityAfterBundle'] = $true
    $report['stagedExecutable'] = $stage.Executable
    Assert-PackageLocalPath $stage.BundleDirectory | Out-Null
    $installers = @(Get-ChildItem -LiteralPath $stage.BundleDirectory -Filter '*-setup.exe' |
        Where-Object { $_.LastWriteTimeUtc -ge $startedUtc })
    if ($installers.Count -ne 1) { throw 'Expected exactly one newly generated NSIS installer.' }
    $report.bundled = $true
    $report['installer'] = @{
        path = $installers[0].FullName
        bytes = $installers[0].Length
        sha256 = (Get-FileHash -LiteralPath $installers[0].FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $report['completedUtc'] = [DateTime]::UtcNow.ToString('o')
    $reportPath = Join-Path $stage.Target 'installer-report.json'
    $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding UTF8
    $report | ConvertTo-Json -Depth 6
} catch {
    if ($null -ne $stage) {
        $report['failure'] = $_.Exception.Message
        Assert-PackageLocalPath $stage.Target | Out-Null
        $report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $stage.Target 'failed-report.json') -Encoding UTF8
    }
    throw
} finally {
    $lock.Dispose()
    Remove-Item -LiteralPath $lockPath
}
