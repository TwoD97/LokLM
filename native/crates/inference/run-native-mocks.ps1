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
foreach ($name in @('gpu_observer_state', 'gpu_observer_native', 'gpu_memory_native')) {
    $source = Join-Path $testRoot "tests/$name.cpp"
    $exe = Join-Path $outputRoot "$name.exe"
    $obj = Join-Path $outputRoot "$name.obj"
    $include = Join-Path $testRoot 'llama.cpp/ggml/include'
    # All quoted paths are locally constructed, not user content or credentials.
    $command = "call `"$devcmd`" -no_logo -arch=x64 -host_arch=x64 && cl /nologo /std:c++17 /utf-8 /EHsc /W4 /WX /Od /I`"$include`" /Fo`"$obj`" /Fe`"$exe`" `"$source`""
    & cmd.exe /d /s /c $command
    if ($LASTEXITCODE -ne 0) { throw "$name compile failed" }
    & $exe
    if ($LASTEXITCODE -ne 0) { throw "$name failed" }
    Write-Output "$name passed"
}
