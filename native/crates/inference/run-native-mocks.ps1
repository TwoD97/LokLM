# Run ONLY in a coordinator-granted native CPU window. No models/backends linked.
$ErrorActionPreference = 'Stop'
$nativeRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$testRoot = Join-Path $PSScriptRoot 'vendor/llama-cpp-sys-2-0.1.161'
$outputRoot = Join-Path $nativeRoot 'artifacts/gpu-observer-mocks'
$vswhere = 'C:/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe'
$installation = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if ($LASTEXITCODE -ne 0 -or -not $installation) { throw 'MSVC BuildTools unavailable' }
$devcmd = Join-Path $installation 'Common7/Tools/VsDevCmd.bat'
if (-not (Test-Path -LiteralPath $devcmd)) { throw 'VsDevCmd not found' }
New-Item -ItemType Directory -Force -Path $outputRoot | Out-Null
foreach ($name in @('gpu_observer_state', 'gpu_observer_native', 'gpu_memory_native', 'model_file_state', 'model_file_windows')) {
    $source = Join-Path $testRoot "tests/$name.cpp"
    $exe = Join-Path $outputRoot "$name.exe"
    $obj = Join-Path $outputRoot "$name.obj"
    $include = Join-Path $testRoot 'llama.cpp/ggml/include'
    # All quoted paths are locally constructed, not user content or credentials.
    $crt = if ($name -eq 'model_file_windows') { '/MD' } else { '' }
    $command = "call `"$devcmd`" -no_logo -arch=x64 -host_arch=x64 && cl /nologo /std:c++17 /utf-8 /EHsc /W4 /WX /Od $crt /I`"$include`" /Fo`"$obj`" /Fe`"$exe`" `"$source`""
    & cmd.exe /d /s /c $command
    if ($LASTEXITCODE -ne 0) { throw "$name compile failed" }
    & $exe
    if ($LASTEXITCODE -ne 0) { throw "$name failed" }
    Write-Output "$name passed"
}

# Configuration negatives compile only. Never execute an unsupported CRT build.
$source = Join-Path $testRoot 'tests/model_file_windows.cpp'
foreach ($crt in @('/MT', '/MDd')) {
    $suffix = $crt.TrimStart('/')
    $obj = Join-Path $outputRoot "model_file_rejected_$suffix.obj"
    $command = "call `"$devcmd`" -no_logo -arch=x64 -host_arch=x64 && cl /nologo /c /std:c++17 /utf-8 /EHsc /W4 /WX /Od $crt /I`"$include`" /Fo`"$obj`" `"$source`""
    $diagnostic = & cmd.exe /d /s /c $command 2>&1
    $code = $LASTEXITCODE
    if ($code -eq 0 -or ($diagnostic -join "`n") -notmatch 'LokLM FILE bridge requires reviewed MSVC') {
        throw "CRT negative $crt did not fail at the intended guard"
    }
    Write-Output "CRT $crt rejected at intended guard"
}
$policy = Join-Path $testRoot 'model_file_build_policy.rs'
$policyExe = Join-Path $outputRoot 'model_file_build_policy.exe'
& rustc --edition 2021 --test $policy -o $policyExe
if ($LASTEXITCODE -ne 0) { throw 'FILE build policy compile failed' }
& $policyExe --test-threads=2
if ($LASTEXITCODE -ne 0) { throw 'FILE build policy tests failed' }
