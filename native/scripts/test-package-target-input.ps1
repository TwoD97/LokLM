$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'package-target-input.ps1')
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('loklm-package-target-' + [Guid]::NewGuid().ToString('N'))
$testRoot = [IO.Path]::GetFullPath($testRoot)
$native = Join-Path $testRoot 'native'
$cache = Join-Path $testRoot 'owned-cache'
$normal = Join-Path $native 'target/release/loklm-native.exe'
$external = Join-Path $cache 'candidate/release/loklm-native.exe'
$passed = 0
function Check-Rejection {
    param([scriptblock]$Action, [string]$Expected)
    $rejected = $false
    try { & $Action | Out-Null } catch {
        if ($_.Exception.Message -notlike "*$Expected*") { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw "Expected rejection: $Expected" }
    $script:passed++
}
function New-TestFile {
    param([string]$Path, [string]$Text)
    [IO.Directory]::CreateDirectory((Split-Path -Parent $Path)) | Out-Null
    [IO.File]::WriteAllText($Path, $Text)
}
$envBefore = @{}
foreach ($n in @('CARGO_TARGET_DIR', 'CARGO_BUILD_TARGET', 'CARGO_NET_OFFLINE', 'CARGO_BUILD_JOBS')) {
    $envBefore[$n] = [Environment]::GetEnvironmentVariable($n, 'Process')
}
try {
    New-TestFile $normal 'synthetic, never executable'
    New-TestFile $external 'synthetic, never executable'
    $sha = (Get-FileHash -LiteralPath $normal -Algorithm SHA256).Hash
    $bytes = (Get-Item -LiteralPath $normal).Length
    $m = [pscustomobject]@{ normalExecutable=$true; executable='native/target/release/loklm-native.exe'; sha256=$sha; bytes=$bytes }
    if ((Resolve-PackageExecutable $native $m $cache) -ne $normal) { throw 'Default compatibility lost.' }; $passed++
    $m.executable = $external; $m | Add-Member externalTaskLocalTarget $true
    Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'explicitly admit common-only'
    $m | Add-Member compiledGpuBackend $null; $m | Add-Member features @('engine-llama')
    if ((Resolve-PackageExecutable $native $m $cache) -ne $external) { throw 'External admission failed.' }; $passed++
    $m.compiledGpuBackend='cuda';Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'runtime DLL';$m.compiledGpuBackend=$null
    foreach($feature in @('gpu-cuda','gpu-vulkan','loklm-inference/gpu-cuda')) {
        $m.features=@('engine-llama',$feature);Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'GPU feature'
    }
    $m.features=@('engine-llama')
    $m.bytes++; Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'hash/bytes'; $m.bytes--
    $m.sha256 = '0' * 64; Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'hash/bytes'; $m.sha256=$sha
    $m.externalTaskLocalTarget=$false; Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'task-local'; $m.externalTaskLocalTarget=$true
    $m.normalExecutable=$false; Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'normal executable'; $m.normalExecutable=$true
    $m.executable=Join-Path $testRoot 'outside/release/loklm-native.exe'; Check-Rejection { Resolve-PackageExecutable $native $m $cache } 'task-local'; $m.executable=$external
    Check-Rejection { Assert-PackageLocalPath ($external + ':alternate') } 'alternate streams'
    $junction=Join-Path $cache 'linked'; New-Item -Path $junction -ItemType Junction -Target (Split-Path -Parent $external) | Out-Null
    Check-Rejection { Assert-PackageLocalPath (Join-Path $junction 'loklm-native.exe') } 'reparse'
    Remove-Item -LiteralPath $junction
    $dangling=Join-Path $cache 'dangling';$linkTarget=Join-Path $testRoot 'empty-target'
    [IO.Directory]::CreateDirectory($linkTarget) | Out-Null
    New-Item -Path $dangling -ItemType Junction -Target $linkTarget | Out-Null
    Remove-Item -LiteralPath $linkTarget
    Check-Rejection { Assert-PackageLocalPath -Path $dangling -AllowMissing } 'reparse'
    Remove-Item -LiteralPath $dangling
    $stagePath=Join-Path $cache ('bundle-' + [Guid]::NewGuid().ToString('N'))
    $stage=New-PackageBinaryStage $cache $stagePath $external $sha $bytes
    Assert-PackageBinary $stage.Executable $sha $bytes
    if ($stage.Executable -ne (Join-Path $stagePath 'x86_64-pc-windows-msvc/release/loklm-native.exe')) { throw 'Wrong staged target layout.' }; $passed++
    Check-Rejection { New-PackageBinaryStage $cache $stagePath $external $sha $bytes } 'already exists'
    Check-Rejection { New-PackageBinaryStage $cache (Join-Path $testRoot ('bundle-' + [Guid]::NewGuid().ToString('N'))) $external $sha $bytes } 'direct child'
    $env:CARGO_TARGET_DIR='unrelated-target'; $env:CARGO_BUILD_TARGET='aarch64-pc-windows-msvc'; $env:CARGO_NET_OFFLINE='false'
    [Environment]::SetEnvironmentVariable('CARGO_BUILD_JOBS',$null,'Process')
    Invoke-PackageTargetScope $stage {
        if ($env:CARGO_TARGET_DIR -ne $stage.Target -or $env:CARGO_BUILD_TARGET -ne 'x86_64-pc-windows-msvc' -or $env:CARGO_NET_OFFLINE -ne 'true') { throw 'Invocation environment not isolated.' }
        $args=Get-PackageBundleArguments $stage '{"bundle":{"active":true}}'
        if ($args[6] -ne '--target' -or $args[7] -ne 'x86_64-pc-windows-msvc') { throw 'Explicit CLI target missing.' }
    }
    if ($env:CARGO_TARGET_DIR -ne 'unrelated-target' -or $env:CARGO_BUILD_TARGET -ne 'aarch64-pc-windows-msvc' -or $env:CARGO_NET_OFFLINE -ne 'false' -or [Environment]::GetEnvironmentVariable('CARGO_BUILD_JOBS','Process')) { throw 'Successful invocation leaked environment.' }; $passed++
    Check-Rejection { Invoke-PackageTargetScope $stage { throw 'simulated bundle failure' } } 'simulated bundle failure'
    if ($env:CARGO_TARGET_DIR -ne 'unrelated-target' -or $env:CARGO_BUILD_TARGET -ne 'aarch64-pc-windows-msvc') { throw 'Failure leaked environment.' }; $passed++
    $cargo=Join-Path $native 'desktop/Cargo.toml';$bundle=Join-Path $native 'dist/index.html'
    New-TestFile $cargo 'original manifest';New-TestFile $bundle 'original bundle'
    $inputs=[pscustomobject]@{trackedInputs=@([pscustomobject]@{path='native/desktop/Cargo.toml';sha256=(Get-FileHash $cargo).Hash});bundleHashes=[pscustomobject]@{'native/dist/index.html'=(Get-FileHash $bundle).Hash}}
    $before=Get-PackageInputSnapshot $testRoot $inputs @()
    Assert-PackageSnapshotEqual $before (Get-PackageInputSnapshot $testRoot $inputs @());$passed++
    New-TestFile $cargo 'Tauri rewritten manifest'
    Check-Rejection { Get-PackageInputSnapshot $testRoot $inputs @() } 'input changed'
    New-TestFile $cargo 'original manifest';New-TestFile (Join-Path $native 'dist/extra.js') 'extra'
    Check-Rejection { Get-PackageInputSnapshot $testRoot $inputs @() } 'unadmitted file'
    Remove-Item -LiteralPath (Join-Path $native 'dist/extra.js')
    Check-Rejection { Assert-PackageSnapshotEqual $before @{} } 'input set changed'
    $legacy=[pscustomobject]@{trackedInputs=@()};$legacyBefore=Get-PackageInputSnapshot $testRoot $legacy @($cargo)
    New-TestFile $cargo 'rewrite without manifest hash'
    Check-Rejection { Assert-PackageSnapshotEqual $legacyBefore (Get-PackageInputSnapshot $testRoot $legacy @($cargo)) } 'input changed'
    Assert-PackageBinary $normal $sha $bytes;Assert-PackageBinary $external $sha $bytes;$passed++
    @{passed=$passed;bundlerInvocations=0;builds=0;downloads=0;applicationLaunches=0} | ConvertTo-Json
} finally {
    foreach ($n in $envBefore.Keys) { [Environment]::SetEnvironmentVariable($n,$envBefore[$n],'Process') }
    $prefix=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\','/')+[IO.Path]::DirectorySeparatorChar
    if ($testRoot.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase) -and
        [IO.Path]::GetFileName($testRoot) -match '^loklm-package-target-[a-f0-9]{32}$' -and (Test-Path -LiteralPath $testRoot)) {
        Remove-Item -LiteralPath $testRoot -Recurse -Force
    }
}
