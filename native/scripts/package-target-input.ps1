Set-StrictMode -Version Latest

function Assert-PackageLocalPath {
    param([string]$Path, [switch]$AllowMissing)
    $full = [IO.Path]::GetFullPath($Path)
    if ($full -notmatch '^[A-Za-z]:[\\/]' -or $full.Substring(2).Contains(':')) {
        throw 'Packaging paths must be local drive paths without alternate streams.'
    }
    $cursor = $full
    while ($cursor) {
        $item = Get-Item -Force -LiteralPath $cursor -ErrorAction Ignore
        if ($null -ne $item) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw 'Packaging paths cannot traverse reparse points.'
            }
        } elseif (-not $AllowMissing) { throw "Missing packaging path: $cursor" }
        $parent = Split-Path -Parent $cursor
        if ($parent -eq $cursor) { break }
        $cursor = $parent
    }
    return $full
}

function Test-PackageChildPath {
    param([string]$Root, [string]$Path)
    $prefix = [IO.Path]::GetFullPath($Root).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    return [IO.Path]::GetFullPath($Path).StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
}

function Assert-PackageBinary {
    param([string]$Path, [string]$Sha256, [long]$Bytes)
    $full = Assert-PackageLocalPath $Path
    $item = Get-Item -LiteralPath $full
    if ($item.PSIsContainer -or $Bytes -le 0 -or $Sha256 -notmatch '^[a-fA-F0-9]{64}$' -or
        $item.Length -ne $Bytes -or (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash -ne $Sha256) {
        throw 'Executable differs from admitted hash/bytes.'
    }
}

function Resolve-PackageExecutable {
    param([string]$NativeRoot, [object]$Manifest, [string]$CacheRoot)
    if ($Manifest.normalExecutable -ne $true) { throw 'Only an admitted normal executable can be packaged.' }
    if ($Manifest.PSObject.Properties['compiledGpuBackend'] -and $null -ne $Manifest.compiledGpuBackend) {
        throw 'GPU backend packaging requires a separately admitted runtime DLL/resource policy.'
    }
    if ($Manifest.PSObject.Properties['features']) {
        foreach ($feature in $Manifest.features) {
            if ($feature -match '(^|/)(gpu[-_]|cuda($|[-_])|vulkan($|[-_])|metal($|[-_]))') {
                throw 'GPU feature packaging requires a separately admitted runtime DLL/resource policy.'
            }
        }
    }
    if ($Manifest.executable -eq 'native/target/release/loklm-native.exe') {
        $path = Join-Path $NativeRoot 'target/release/loklm-native.exe'
    } elseif ([IO.Path]::IsPathRooted($Manifest.executable) -and
        (Test-PackageChildPath -Root $CacheRoot -Path $Manifest.executable) -and
        $Manifest.PSObject.Properties['externalTaskLocalTarget'] -and $Manifest.externalTaskLocalTarget -eq $true) {
        $path = $Manifest.executable
        if (-not $Manifest.PSObject.Properties['compiledGpuBackend'] -or -not $Manifest.PSObject.Properties['features']) {
            throw 'External manifests must explicitly admit common-only backend/features.'
        }
        if ((Split-Path -Leaf $path) -ne 'loklm-native.exe' -or
            (Split-Path -Leaf (Split-Path -Parent $path)) -ne 'release') {
            throw 'External admitted executable must be a normal release loklm-native.exe.'
        }
    } else { throw 'Executable must be the default normal path or an admitted external task-local cache path.' }
    Assert-PackageBinary -Path $path -Sha256 $Manifest.sha256 -Bytes $Manifest.bytes
    return [IO.Path]::GetFullPath($path)
}

function New-PackageBinaryStage {
    param([string]$CacheRoot, [string]$StagePath, [string]$Executable, [string]$Sha256, [long]$Bytes)
    $root = Assert-PackageLocalPath -Path $CacheRoot -AllowMissing
    $stage = Assert-PackageLocalPath -Path $StagePath -AllowMissing
    if ((Split-Path -Parent $stage) -ne $root -or (Split-Path -Leaf $stage) -notmatch '^bundle-[a-f0-9]{32}$') {
        throw 'Staging must be a named direct child of the owned build cache.'
    }
    if (Test-Path -LiteralPath $stage) { throw 'Staging path already exists; preserve it and choose a fresh path.' }
    Assert-PackageBinary -Path $Executable -Sha256 $Sha256 -Bytes $Bytes
    [IO.Directory]::CreateDirectory($root) | Out-Null
    New-Item -Path $stage -ItemType Directory -ErrorAction Stop | Out-Null
    $release = Join-Path $stage 'x86_64-pc-windows-msvc/release'
    [IO.Directory]::CreateDirectory($release) | Out-Null
    $stagedExe = Join-Path $release 'loklm-native.exe'
    [IO.File]::Copy($Executable, $stagedExe, $false)
    Assert-PackageBinary -Path $stagedExe -Sha256 $Sha256 -Bytes $Bytes
    return [pscustomobject]@{ Target = $stage; Triple = 'x86_64-pc-windows-msvc';
        Executable = $stagedExe; BundleDirectory = (Join-Path $release 'bundle/nsis') }
}

function Invoke-PackageTargetScope {
    param([object]$Stage, [scriptblock]$Action)
    $overrides = @{ CARGO_TARGET_DIR = $Stage.Target; CARGO_BUILD_TARGET = $Stage.Triple;
        CARGO_NET_OFFLINE = 'true'; CARGO_BUILD_JOBS = '2' }
    $before = @{}
    foreach ($name in $overrides.Keys) {
        $before[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $overrides[$name], 'Process')
    }
    try { & $Action } finally {
        foreach ($name in $before.Keys) { [Environment]::SetEnvironmentVariable($name, $before[$name], 'Process') }
    }
}

function Get-PackageBundleArguments {
    param([object]$Stage, [string]$Config)
    if ($Stage.Triple -ne 'x86_64-pc-windows-msvc') { throw 'Only the admitted Windows x64 host target is supported.' }
    return @('tauri', 'bundle', '--ci', '--no-sign', '--bundles', 'nsis', '--target', $Stage.Triple, '--config', $Config)
}

function Get-PackageInputSnapshot {
    param([string]$RepoRoot, [object]$Manifest, [string[]]$AdditionalPaths)
    $snapshot = @{}
    $admitted = @{}
    $entries = @($Manifest.trackedInputs)
    if ($Manifest.PSObject.Properties['uiInputs']) { $entries += @($Manifest.uiInputs) }
    foreach ($entry in $entries) {
        if ([IO.Path]::IsPathRooted($entry.path) -or $entry.path.Contains(':')) { throw 'Admitted source paths must be relative.' }
        $path = [IO.Path]::GetFullPath((Join-Path $RepoRoot $entry.path))
        if (-not (Test-PackageChildPath $RepoRoot $path)) { throw 'Admitted source path escapes repository.' }
        if ($admitted.ContainsKey($path)) { throw 'Duplicate admitted source path.' }
        $admitted[$path] = $entry.sha256
    }
    if ($Manifest.PSObject.Properties['bundleHashes']) {
        foreach ($entry in $Manifest.bundleHashes.PSObject.Properties) {
            $path = [IO.Path]::GetFullPath((Join-Path $RepoRoot $entry.Name))
            if (-not (Test-PackageChildPath (Join-Path $RepoRoot 'native/dist') $path)) { throw 'Bundle path escapes native/dist.' }
            if ($admitted.ContainsKey($path)) { throw 'Duplicate admitted bundle path.' }
            $admitted[$path] = $entry.Value
        }
    }
    foreach ($path in $admitted.Keys) {
        $safe = Assert-PackageLocalPath $path
        if ($admitted[$path] -notmatch '^[a-fA-F0-9]{64}$' -or
            (Get-FileHash -LiteralPath $safe -Algorithm SHA256).Hash -ne $admitted[$path]) {
            throw "Admitted source/bundle input changed: $path"
        }
        $snapshot[$safe] = $admitted[$path].ToLowerInvariant()
    }
    $dist = Assert-PackageLocalPath (Join-Path $RepoRoot 'native/dist')
    foreach ($item in Get-ChildItem -LiteralPath $dist -Force -Recurse) {
        Assert-PackageLocalPath $item.FullName | Out-Null
        if (-not $item.PSIsContainer) {
            if ($Manifest.PSObject.Properties['bundleHashes'] -and -not $admitted.ContainsKey($item.FullName)) {
                throw 'Bundle contains an unadmitted file.'
            }
            $snapshot[$item.FullName] = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    foreach ($path in $AdditionalPaths) {
        $safe = Assert-PackageLocalPath $path
        $snapshot[$safe] = (Get-FileHash -LiteralPath $safe -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    return $snapshot
}

function Assert-PackageSnapshotEqual {
    param([hashtable]$Before, [hashtable]$After)
    if ($Before.Count -ne $After.Count) { throw 'Packaging input set changed during bundling; candidate rejected.' }
    foreach ($path in $Before.Keys) {
        if (-not $After.ContainsKey($path) -or $Before[$path] -ne $After[$path]) {
            throw "Packaging input changed during bundling; candidate rejected: $path"
        }
    }
}
