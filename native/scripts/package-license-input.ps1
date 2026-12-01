Set-StrictMode -Version Latest

function Assert-NoticeFile {
    param([string]$Root, [string]$Path)
    $full = [IO.Path]::GetFullPath($Path)
    $prefix = $Root + [IO.Path]::DirectorySeparatorChar
    if (-not $full.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Inventory contains a path outside its license directory.'
    }
    $item = Get-Item -LiteralPath $full -ErrorAction Stop
    if ($item.PSIsContainer) { throw 'Expected a notice file, not a directory.' }
    $cursor = $item
    while ($null -ne $cursor -and $cursor.FullName.StartsWith($Root, [StringComparison]::OrdinalIgnoreCase)) {
        if ($cursor.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'License inventory cannot traverse reparse points.'
        }
        if ($cursor.FullName -eq $Root) { break }
        $cursor = Get-Item -LiteralPath (Split-Path -Parent $cursor.FullName) -ErrorAction Stop
    }
    return $item
}

function Resolve-PackageLicenseInput {
    param([string]$NativeRoot, [string]$InventoryManifest, [string]$ExpectedLockHash)
    $artifactRoot = [IO.Path]::GetFullPath((Join-Path $NativeRoot 'artifacts'))
    $manifestPath = (Resolve-Path -LiteralPath $InventoryManifest -ErrorAction Stop).Path
    $inventoryRoot = Split-Path -Parent $manifestPath
    if ((Split-Path -Leaf $manifestPath) -ne 'manifest.json' -or
        (Split-Path -Parent $inventoryRoot) -ne $artifactRoot) {
        throw 'Select manifest.json in a direct child of native/artifacts.'
    }
    $manifestItem = Assert-NoticeFile -Root $inventoryRoot -Path $manifestPath
    if ($manifestItem.Length -gt 16MB) { throw 'License manifest exceeds the bounded input size.' }
    $inventory = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    if ($inventory.schema -ne 1 -or $inventory.packageCount -ne @($inventory.packages).Count) {
        throw 'Unsupported or inconsistent license inventory structure.'
    }
    if ($ExpectedLockHash -notmatch '^[a-fA-F0-9]{64}$' -or
        $inventory.cargoLockSha256 -ne $ExpectedLockHash) {
        throw 'Dependency inventory does not match the admitted build lockfile.'
    }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $noticeOwners = @($inventory.packages)
    if ($inventory.PSObject.Properties['embeddedAssets']) {
        $noticeOwners += @($inventory.embeddedAssets)
    }
    foreach ($package in $noticeOwners) {
        foreach ($entry in $package.texts) {
            if ([IO.Path]::IsPathRooted($entry.path) -or $entry.path.Contains(':')) {
                throw 'Inventory notice paths must be relative without alternate streams.'
            }
            $textPath = [IO.Path]::GetFullPath((Join-Path $inventoryRoot $entry.path))
            if (-not $seen.Add($textPath)) { throw 'Duplicate notice destination in inventory.' }
            $item = Assert-NoticeFile -Root $inventoryRoot -Path $textPath
            if ($entry.sha256 -notmatch '^[a-fA-F0-9]{64}$' -or
                $item.Length -ne $entry.bytes -or
                (Get-FileHash -LiteralPath $textPath -Algorithm SHA256).Hash -ne $entry.sha256) {
                throw 'Collected dependency notice changed after inventory.'
            }
        }
    }
    foreach ($item in Get-ChildItem -LiteralPath $inventoryRoot -Force -Recurse) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'License inventory cannot contain reparse points.'
        }
        if (-not $item.PSIsContainer -and $item.FullName -ne $manifestPath -and -not $seen.Contains($item.FullName)) {
            throw 'License directory contains an unmanifested file.'
        }
    }
    return [pscustomobject]@{
        Path = $manifestPath
        Root = $inventoryRoot
        Manifest = $inventory
        Sha256 = (Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash.ToLowerInvariant()
        Resource = [IO.Path]::GetRelativePath((Join-Path $NativeRoot 'desktop'), $inventoryRoot).Replace('\', '/') + '/'
    }
}
