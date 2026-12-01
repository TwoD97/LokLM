$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'package-license-input.ps1')
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('loklm-license-input-' + [Guid]::NewGuid().ToString('N'))
$resolvedTestRoot = [IO.Path]::GetFullPath($testRoot)
$native = Join-Path $testRoot 'native'
$inventoryRoot = Join-Path $native 'artifacts/selected-inventory'
$noticeRoot = Join-Path $inventoryRoot 'example-1.0'
$manifestPath = Join-Path $inventoryRoot 'manifest.json'
$noticePath = Join-Path $noticeRoot 'LICENSE'
$expectedLock = 'a' * 64
$passed = 0
function Write-TestManifest {
    param([string]$EntryPath = 'example-1.0/LICENSE', [string]$Lock = $expectedLock, [long]$Bytes = 15,
          [string]$Hash = $script:noticeHash, [switch]$Duplicate)
    $entries = @(@{path=$EntryPath; bytes=$Bytes; sha256=$Hash})
    if ($Duplicate) { $entries += $entries[0] }
    @{schema=1; cargoLockSha256=$Lock; packageCount=1; missingText=@();
      packages=@(@{name='example';version='1.0';texts=$entries})} |
        ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $manifestPath -Encoding utf8
}
function Check-Rejection {
    param([string]$Expected)
    $rejected = $false
    try { Resolve-PackageLicenseInput -NativeRoot $native -InventoryManifest $manifestPath -ExpectedLockHash $expectedLock | Out-Null }
    catch {
        if ($_.Exception.Message -notlike "*$Expected*") { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw "Expected rejection: $Expected" }
    $script:passed++
}
try {
    [IO.Directory]::CreateDirectory($noticeRoot) | Out-Null
    [IO.File]::WriteAllText($noticePath, 'Example notice.', [Text.UTF8Encoding]::new($false))
    $script:noticeHash = (Get-FileHash -LiteralPath $noticePath -Algorithm SHA256).Hash
    Write-TestManifest
    $selected = Resolve-PackageLicenseInput -NativeRoot $native -InventoryManifest $manifestPath -ExpectedLockHash $expectedLock
    if ($selected.Root -ne $inventoryRoot -or $selected.Resource -ne '../artifacts/selected-inventory/') {
        throw 'Selected inventory resource differs from the verified directory.'
    }
    $passed++
    # Non-Cargo compiled assets must be checked just like dependency notices.
    $embeddedPath = Join-Path $inventoryRoot 'ELD-LICENSE'
    [IO.File]::WriteAllText($embeddedPath, 'Embedded terms', [Text.UTF8Encoding]::new($false))
    $embeddedHash = (Get-FileHash -LiteralPath $embeddedPath -Algorithm SHA256).Hash
    $embeddedManifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    $embeddedManifest | Add-Member -NotePropertyName embeddedAssets -NotePropertyValue @(@{
        name='eld';version='2.0.3';texts=@(@{path='ELD-LICENSE';bytes=14;sha256=$embeddedHash})
    })
    $embeddedManifest | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $manifestPath -Encoding utf8
    Resolve-PackageLicenseInput -NativeRoot $native -InventoryManifest $manifestPath -ExpectedLockHash $expectedLock | Out-Null
    $passed++
    [IO.File]::WriteAllText($embeddedPath, 'Changed terms!', [Text.UTF8Encoding]::new($false))
    Check-Rejection 'changed after inventory'
    Remove-Item -LiteralPath $embeddedPath
    Write-TestManifest -Lock ('b' * 64)
    Check-Rejection 'lockfile'
    Write-TestManifest -Bytes 16
    Check-Rejection 'changed after inventory'
    Write-TestManifest -Hash ('c' * 64)
    Check-Rejection 'changed after inventory'
    Write-TestManifest -EntryPath '../outside-LICENSE'
    Check-Rejection 'outside its license directory'
    Write-TestManifest -EntryPath 'example-1.0/LICENSE:alternate'
    Check-Rejection 'alternate streams'
    Write-TestManifest -Duplicate
    Check-Rejection 'Duplicate notice'
    Write-TestManifest
    $extra = Join-Path $inventoryRoot 'unexpected.txt'
    [IO.File]::WriteAllText($extra, 'Not part of the inventory')
    Check-Rejection 'unmanifested file'
    Remove-Item -LiteralPath $extra
    $before = (Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash
    Resolve-PackageLicenseInput -NativeRoot $native -InventoryManifest $manifestPath -ExpectedLockHash $expectedLock | Out-Null
    if ((Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash -ne $before) { throw 'Validation modified inventory.' }
    $passed++
    @{passed=$passed; builds=0; downloads=0; applicationLaunches=0} | ConvertTo-Json
} finally {
    $tempPrefix = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    if ($resolvedTestRoot.StartsWith($tempPrefix, [StringComparison]::OrdinalIgnoreCase) -and
        [IO.Path]::GetFileName($resolvedTestRoot) -match '^loklm-license-input-[0-9a-f]{32}$' -and
        (Test-Path -LiteralPath $resolvedTestRoot)) {
        Remove-Item -LiteralPath $resolvedTestRoot -Recurse -Force
    }
}
