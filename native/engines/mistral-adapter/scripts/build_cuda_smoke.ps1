param([ValidateRange(1, 4)] [int] $CudaWorkers = 1)

$ErrorActionPreference = 'Stop'
$adapter = (Resolve-Path "$PSScriptRoot/..").Path
$cache = Join-Path $env:LOCALAPPDATA 'LokLM-build-cache/mistral-fb4cdc3-sm120a'
$cuda = Join-Path $env:ProgramFiles 'NVIDIA GPU Computing Toolkit/CUDA/v13.3'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
$vs = & $vswhere -version '[17.0,18.0)' -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) { throw 'Visual Studio 2022 C++ tools are required' }
$vars = Join-Path $vs 'VC/Auxiliary/Build/vcvars64.bat'
$pin = Get-Content "$adapter/provenance/source-cache-verification-20261121.json" -Raw | ConvertFrom-Json
$sourcePlan = Get-Content "$adapter/provenance/sdk-sm120a-source-plan-20261121.json" -Raw | ConvertFrom-Json
$cargoCache = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:CARGO_TARGET_DIR = Join-Path $cache 'target-runtime'
$env:CUDAFORGE_HOME = Join-Path $cache 'cudaforge'
$cutlass = Join-Path $env:CUDAFORGE_HOME 'git/checkouts/cutlass-7127592069c2fe01'
$env:GIT_CONFIG_COUNT = '1'
$env:GIT_CONFIG_KEY_0 = 'protocol.allow'
$env:GIT_CONFIG_VALUE_0 = 'never'
$env:GIT_NO_LAZY_FETCH = '1'
if ((git -C $cutlass rev-parse HEAD) -ne $pin.head -or (git -C $cutlass status --porcelain)) {
    throw 'The exact clean CUTLASS checkout is required'
}
foreach ($file in $pin.inventory) {
    $item = Get-Item -LiteralPath (Join-Path $cutlass $file.path)
    if ($item.Length -ne $file.bytes -or (Get-FileHash -LiteralPath $item.FullName).Hash -ne $file.sha256) {
        throw "CUTLASS inventory mismatch for $($file.path)"
    }
}
foreach ($lock in $pin.lock_sha256.PSObject.Properties) {
    if ((Get-FileHash -LiteralPath (Join-Path $adapter $lock.Name)).Hash -ne $lock.Value) {
        throw "Lock hash mismatch for $($lock.Name)"
    }
}
foreach ($source in $sourcePlan.files) {
    $relative = ($source.path -split '\\\.cargo\\', 2)[1]
    if ((Get-FileHash -LiteralPath (Join-Path $cargoCache $relative)).Hash -ne $source.sha256) {
        throw "Build source hash mismatch for $relative"
    }
}
if ((rustc +1.95.0 -Vv) -notcontains 'commit-hash: 59807616e1fa2540724bfbac14d7976d7e4a3860') {
    throw 'The pinned Rust 1.95.0 compiler is required'
}
Write-Output "Verified $($pin.inventory.Count) CUTLASS files, five lockfiles and $($sourcePlan.files.Count) build sources"
$env:CUDA_HOME = $cuda
$env:CUDA_PATH = $cuda
$env:PATH = "$(Split-Path -Parent $vswhere);$cuda/bin/x64;$cuda/bin;$env:PATH"
$env:CUDA_COMPUTE_CAP = '120a'
$env:CUDAFORGE_THREADS = "$CudaWorkers"
$env:RAYON_NUM_THREADS = '1'
$env:NVCC_APPEND_FLAGS = '-Xcompiler=/Zc:preprocessor --verbose'
Push-Location $adapter
try {
    & cmd.exe /d /c "call `"$vars`" && cargo +1.95.0 test --offline --locked --no-default-features --features cuda --no-run -j 1"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    & cmd.exe /d /c "call `"$vars`" && cargo +1.95.0 build --offline --locked --no-default-features --features cuda --example cuda_smoke -j 1"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}
