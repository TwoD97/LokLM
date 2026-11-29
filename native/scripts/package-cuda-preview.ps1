[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$InputManifest,
    [Parameter(Mandatory = $true)][string]$Package,
    [Parameter(Mandatory = $true)][string]$SmokeEvidence,
    [switch]$Bundle
)
# Local unsigned installer only. No compile, install, model, or application launch.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repoRoot = Split-Path -Parent $nativeRoot
. (Join-Path $PSScriptRoot 'package-target-input.ps1')
$inputPath = Assert-PackageLocalPath $InputManifest
$packagePath = Assert-PackageLocalPath $Package
$smokePath = Assert-PackageLocalPath $SmokeEvidence
$python = (Get-Command python -ErrorAction Stop).Source
$verifier = Join-Path $PSScriptRoot 'stage-cuda-preview.py'
function Confirm-CudaPackage {
    & $python -B $verifier --manifest $inputPath --output $packagePath --verify-package | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'CUDA package admission failed.' }
}
Confirm-CudaPackage
$inputRecord = Get-Content -Raw -LiteralPath $inputPath | ConvertFrom-Json
$reportPath = Join-Path $packagePath 'package-report.json'
$packageReport = Get-Content -Raw -LiteralPath $reportPath | ConvertFrom-Json
$smoke = Get-Content -Raw -LiteralPath (Join-Path $smokePath 'ui/result.json') | ConvertFrom-Json
$supervisor = Get-Content -Raw -LiteralPath (Join-Path $smokePath 'supervisor.json') | ConvertFrom-Json
if ($smoke.passed -ne $true -or $smoke.modelLoaded -ne $false -or
    $smoke.normalExecutableSha256 -ne $packageReport.normal_executable_sha256 -or
    [IO.Path]::GetFullPath($smoke.package) -ne $packagePath -or
    $supervisor.state -ne 'passed' -or $supervisor.owned_processes_after_cleanup -ne 0) {
    throw 'Require completed no-model acceptance of this exact package.'
}
$admission = Get-Content -Raw -LiteralPath $inputRecord.admission.path | ConvertFrom-Json
$desktopRoot = Join-Path $nativeRoot 'desktop'
$baseConfig = Join-Path $desktopRoot 'tauri.conf.json'
$installerConfig = Join-Path $desktopRoot 'tauri.installer.conf.json'
$config = Get-Content -Raw -LiteralPath $baseConfig | ConvertFrom-Json
$overlay = Get-Content -Raw -LiteralPath $installerConfig | ConvertFrom-Json
if ($config.identifier -ne 'com.loklm.native.preview' -or $config.productName -ne 'LokLM Native Preview') {
    throw 'Keep the separate native preview identity.'
}
if ($config.build.PSObject.Properties['beforeBundleCommand'] -and $config.build.beforeBundleCommand) {
    throw 'Bundle hooks are not admitted.'
}
foreach ($name in @('tauri.windows.conf.json','tauri.windows.conf.json5','tauri.windows.conf.toml','Tauri.windows.toml')) {
    if (Test-Path -LiteralPath (Join-Path $desktopRoot $name)) { throw 'Unreviewed platform overlay.' }
}
foreach ($key in $overlay.PSObject.Properties.Name) {
    if ($key -notin @('$schema','bundle')) { throw 'Installer overlay may change bundle settings only.' }
}
if ($overlay.bundle.windows.nsis.installMode -ne 'currentUser') { throw 'Per-user installation is required.' }
$resources = [ordered]@{}
foreach ($row in $packageReport.files) {
    if ($row.path -ne 'loklm-native.exe') { $resources[(Join-Path $packagePath $row.path).Replace('\','/')] = $row.path }
}
$resources[$reportPath.Replace('\','/')] = 'package-report.json'
$overlay.bundle.resources = $resources
$effective = $overlay | ConvertTo-Json -Depth 30 -Compress
$dist = @{}
foreach ($row in $admission.dist_files) { $dist[$row.path] = $row.sha256 }
$seen = @{}
$inputs = foreach ($row in $admission.source_files) {
    if (-not $dist.ContainsKey($row.path) -and -not $seen.ContainsKey($row.path)) {
        $seen[$row.path] = $true
        $row
    }
}
$snapshotManifest = [pscustomobject]@{ trackedInputs = @($inputs); bundleHashes = [pscustomobject]$dist }
$protected = @($inputPath,$reportPath,$baseConfig,$installerConfig,$PSCommandPath,$verifier,
    (Join-Path $nativeRoot 'Cargo.toml'),(Join-Path $nativeRoot 'Cargo.lock'),
    (Join-Path $desktopRoot 'Cargo.toml'),(Join-Path $PSScriptRoot 'package-target-input.ps1'))
$before = Get-PackageInputSnapshot -RepoRoot $repoRoot -Manifest $snapshotManifest -AdditionalPaths $protected
$result = [ordered]@{schema=1;validated=$true;bundled=$false;publicDistributionReady=$false;
    normalExecutableSha256=$packageReport.normal_executable_sha256;cudaArchitectures=$packageReport.cuda_architectures;
    package=$packagePath;missingNoticeCount=$packageReport.missing_notice_count;installerTested=$false;
    effectiveConfigSha256=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($effective))).ToLowerInvariant()}
if (-not $Bundle) { $result | ConvertTo-Json -Depth 8; return }
$cargo = (Get-Command cargo -ErrorAction Stop).Source
$cache = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'LokLM-build-cache'
$exeRow = @($packageReport.files | Where-Object {$_.path -eq 'loklm-native.exe'})[0]
$stage = New-PackageBinaryStage -CacheRoot $cache -StagePath (Join-Path $cache ('bundle-' + [Guid]::NewGuid().ToString('N'))) `
    -Executable (Join-Path $packagePath 'loklm-native.exe') -Sha256 $exeRow.sha256 -Bytes $exeRow.bytes
$result['stage'] = $stage.Target
$integrity = Join-Path $PSScriptRoot 'tauri-bundle-integrity.py'
$manifestBackup = Join-Path $stage.Target 'Cargo.toml.admitted'
[IO.File]::WriteAllBytes($manifestBackup, [IO.File]::ReadAllBytes((Join-Path $desktopRoot 'Cargo.toml')))
$installedReport = Join-Path $stage.Target 'installed-package-report.json'
& $python -B $integrity prepare-report $packagePath $installedReport
if ($LASTEXITCODE -ne 0) { throw 'Cannot admit the exact Tauri NSIS marker transform.' }
# The installed Tauri resource resolver drops the drive prefix from cross-volume
# absolute resources. Copy the admitted resources into this owned same-volume
# stage and use short absolute paths on that volume. Unnormalized ../ paths
# exceed NSIS's MAX_PATH limit for nested vendor notices.
$resourceMapping = & $python -B $integrity stage-resources $packagePath (Join-Path $stage.Target 'resources') $installedReport $desktopRoot
if ($LASTEXITCODE -ne 0) { throw 'Could not stage verified installer resources.' }
$resources = $resourceMapping | ConvertFrom-Json -AsHashtable
$overlay.bundle.resources = $resources
$effective = $overlay | ConvertTo-Json -Depth 30 -Compress
$result.effectiveConfigSha256 = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($effective))).ToLowerInvariant()
$effectivePath = Join-Path $stage.Target 'cuda-installer.conf.json'
# Hundreds of explicit notice resources exceed Windows' process command-line
# limit when passed as inline JSON. Keep the identical config in the owned stage.
[IO.File]::WriteAllText($effectivePath, $effective, [Text.UTF8Encoding]::new($false))
$arguments = @(Get-PackageBundleArguments -Stage $stage -Config $effectivePath) + @('--features','gpu-cuda')
$result['arguments'] = $arguments
$result['startedUtc'] = [DateTime]::UtcNow.ToString('o')
try {
    Invoke-PackageTargetScope -Stage $stage -Action {
        Push-Location $desktopRoot
        try {
            & $cargo @arguments
            if ($LASTEXITCODE -ne 0) { throw "Tauri bundle exited $LASTEXITCODE." }
        } finally { Pop-Location }
    }
    $installers = @(Get-ChildItem -LiteralPath $stage.BundleDirectory -Filter '*-setup.exe')
    if ($installers.Count -ne 1) { throw 'Expected one installer in the fresh stage.' }
    $result['installer'] = @{path=$installers[0].FullName;bytes=$installers[0].Length;
        sha256=(Get-FileHash -LiteralPath $installers[0].FullName -Algorithm SHA256).Hash.ToLowerInvariant()}
    $result.bundled = $true
} catch {
    $result['failure'] = $_.Exception.Message
    throw
} finally {
    try {
        # Tauri CLI normalizes these two dependency declarations even for bundle
        # only. Preserve its exact output and restore only the reviewed equivalent
        # transformation, refusing every unrelated change.
        & $python -B $integrity restore-manifest $manifestBackup (Join-Path $desktopRoot 'Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw 'Unexpected Tauri manifest mutation.' }
        $after = Get-PackageInputSnapshot -RepoRoot $repoRoot -Manifest $snapshotManifest -AdditionalPaths $protected
        Assert-PackageSnapshotEqual -Before $before -After $after
        Confirm-CudaPackage
        if ((Get-FileHash -LiteralPath $effectivePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $result.effectiveConfigSha256) {
            throw 'Effective installer configuration changed during bundling.'
        }
        if ($result.bundled) {
            # Successful Tauri bundling restores its staging EXE after embedding
            # the NSS variant. Verify the restored input here; verify the actual
            # installed NSS bytes in test-cuda-installer.py, never infer them.
            Assert-PackageBinary -Path $stage.Executable -Sha256 $exeRow.sha256 -Bytes $exeRow.bytes
            $installed = Get-Content -Raw -LiteralPath $installedReport | ConvertFrom-Json
            $result['expectedInstalledExecutableSha256'] = $installed.normal_executable_sha256
            $result['stagedExecutableRestored'] = $true
            $result['installedPayloadVerified'] = $false
        }
        $result['sourceAndPackageUnchanged'] = $true
    } catch {
        $result.bundled = $false
        $result['integrityFailure'] = $_.Exception.Message
        throw
    } finally {
        $result['completedUtc'] = [DateTime]::UtcNow.ToString('o')
        $result | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $stage.Target 'cuda-installer-report.json') -Encoding UTF8
    }
}
$result | ConvertTo-Json -Depth 10
