param(
    [Parameter(Mandatory)] [string] $Model,
    [Parameter(Mandatory)] [string] $Nsight,
    [Parameter(Mandatory)] [string] $Output
)
$ErrorActionPreference = 'Stop'
$executable = Join-Path $env:LOCALAPPDATA 'LokLM-build-cache/mistral-fb4cdc3-sm120a/target-runtime/debug/examples/cuda_smoke.exe'
$cuda = Join-Path $env:ProgramFiles 'NVIDIA GPU Computing Toolkit/CUDA/v13.3'
$env:PATH = "$cuda/bin/x64;$cuda/bin;$env:PATH"
$env:HF_HUB_OFFLINE = '1'
$env:RAYON_NUM_THREADS = '2'
$env:OMP_NUM_THREADS = '2'
$Nsight = (Resolve-Path -LiteralPath $Nsight).Path
$Model = (Resolve-Path -LiteralPath $Model).Path
$executable = (Resolve-Path -LiteralPath $executable).Path
$directory = (New-Item -ItemType Directory -Path $Output).FullName
$report = Join-Path $directory 'cuda'
$gpuLog = Join-Path $directory 'gpu.csv'
$runtimeLog = Join-Path $directory 'runtime.log'
$stderrLog = Join-Path $directory 'stderr.log'
$guard = [IO.File]::Open($Model, 'Open', 'Read', 'Read')
$profile = $null
$peakWorkingSet = 0L
$peakPrivate = 0L
$elapsed = [Diagnostics.Stopwatch]::StartNew()
try {
    & $Nsight --version
    & nvidia-smi --query-gpu=index,name,driver_version,memory.total,memory.free,compute_cap --format=csv
    if ($LASTEXITCODE) { throw 'GPU identity query failed' }
    if (Get-Process cuda_smoke -ErrorAction SilentlyContinue) { throw 'cuda_smoke is already active' }
    $gpuQuery = '--query-gpu=timestamp,index,memory.used,memory.free,utilization.gpu'
    & nvidia-smi -i 0 $gpuQuery --format=csv > $gpuLog
    $profile = Start-Process -FilePath $Nsight -ArgumentList @(
        'profile', '--trace=cuda', '--sample=none', '--cuda-memory-usage=true',
        '--duration=180', '--kill=true', '--discard-environment=true', '--export=sqlite', "--output=`"$report`"",
        "`"$executable`"", "`"$Model`""
    ) -WindowStyle Hidden -PassThru -RedirectStandardOutput $runtimeLog -RedirectStandardError $stderrLog
    while (!$profile.WaitForExit(200)) {
        $sample = & nvidia-smi -i 0 $gpuQuery --format=csv,noheader
        if ($LASTEXITCODE -eq 0) { Add-Content -LiteralPath $gpuLog -Value $sample }
        foreach ($process in @(Get-Process cuda_smoke -ErrorAction SilentlyContinue)) {
            $peakWorkingSet = [Math]::Max($peakWorkingSet, $process.PeakWorkingSet64)
            $peakPrivate = [Math]::Max($peakPrivate, $process.PrivateMemorySize64)
        }
        if ($elapsed.Elapsed.TotalSeconds -gt 240) { throw 'Profiler exceeded the wall-clock limit' }
    }
    & nvidia-smi -i 0 $gpuQuery --format=csv,noheader >> $gpuLog
    $traceHash = if (Test-Path -LiteralPath "$report.nsys-rep") {
        (Get-FileHash -LiteralPath "$report.nsys-rep").Hash.ToLowerInvariant()
    }
    [ordered]@{
        profiler_exit = $profile.ExitCode
        elapsed_seconds = $elapsed.Elapsed.TotalSeconds
        peak_working_set_bytes = $peakWorkingSet
        sampled_peak_private_bytes = $peakPrivate
        executable_sha256 = (Get-FileHash -LiteralPath $executable).Hash.ToLowerInvariant()
        trace_sha256 = $traceHash
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $directory 'process.json')
    if (Test-Path -LiteralPath "$report.sqlite") {
        & python -B "$PSScriptRoot/cuda_trace_evidence.py" $directory
        if ($LASTEXITCODE) { throw 'CUDA trace evidence extraction failed' }
    }
    if ($profile.ExitCode) { throw "Profiler exited $($profile.ExitCode)" }
    if (!(Select-String -LiteralPath "$directory/model-stdout.log" -Pattern '^cuda_smoke=finished$' -Quiet)) {
        throw 'Harness did not report completed generation'
    }
    & $Nsight stats --report cuda_gpu_kern_sum --format csv --output "$directory/kernel" "$report.sqlite"
    if ($LASTEXITCODE) { throw 'CUDA kernel summary failed' }
} finally {
    if ($profile -and !$profile.HasExited) { & taskkill.exe /PID $profile.Id /T /F }
    $guard.Dispose()
}
