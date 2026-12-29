# The only UI here is the published bootstrap on a disposable hosted desktop.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true' -or $env:GITHUB_REF -ne 'refs/heads/TwoD97/fix-076-cuda-data') { throw 'Disposable test branch only' }
$root = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ('loklm-test-' + [guid]::NewGuid().ToString('N').Substring(0,6)))
$file = Join-Path $root 'LokLM-x64.exe'
Invoke-WebRequest -Uri 'https://github.com/TwoD97/LokLM/releases/download/v0.7.5/LokLM-x64.exe' -OutFile $file
if ((Get-Item $file).Length -ne 420466312 -or (Get-FileHash $file).Hash -ne '5ca85422c1acbb3a73d9925799c4cfb9a0c76298320d5f851fccc1217b22a34a') { throw 'Installer mismatch' }
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root 'setup-webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--disable-gpu --remote-debugging-address=127.0.0.1 --remote-debugging-port=0'
foreach ($key in 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\*','HKCU:\Software\Microsoft\EdgeUpdate\Clients\*') {
    Get-ItemProperty -Path $key -ErrorAction SilentlyContinue | Where-Object name -match 'WebView' | Select-Object name,pv
}
$start = Get-Date
$process = Start-Process -FilePath $file -WorkingDirectory $root -PassThru -WindowStyle Hidden
try {
    foreach ($seconds in 15,45,95,160) {
        Start-Sleep -Seconds ([math]::Max(1,$seconds - [int]((Get-Date) - $start).TotalSeconds))
        $process.Refresh()
        Write-Output "After $seconds seconds, installer exited = $($process.HasExited), exit code = $($process.ExitCode)"
        Get-Process -Name LokLM-x64,LokLM,msedgewebview2 -ErrorAction SilentlyContinue |
            Select-Object Name,Id,Path,MainWindowHandle,MainWindowTitle,Responding | Format-Table -AutoSize
        $bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $image = [Drawing.Bitmap]::new($bounds.Width,$bounds.Height)
        $graphics = [Drawing.Graphics]::FromImage($image)
        try {
            $graphics.CopyFromScreen($bounds.Location,[Drawing.Point]::Empty,$bounds.Size)
            $image.Save((Join-Path $env:RUNNER_TEMP "wizard-window-$seconds.png"),[Drawing.Imaging.ImageFormat]::Png)
        } finally { $graphics.Dispose(); $image.Dispose() }
        $portFile = Join-Path $env:WEBVIEW2_USER_DATA_FOLDER 'EBWebView/DevToolsActivePort'
        if (Test-Path $portFile) {
            $port = [int](Get-Content $portFile -First 1)
            $pages = Invoke-RestMethod "http://127.0.0.1:$port/json/list"
            $pages | Select-Object type,title
            if ($pages | Where-Object type -eq 'page') { return }
        }
        if ($process.HasExited) { break }
    }
    throw 'No WebView2 debug page. Inspect the window and application events.'
} finally {
    foreach ($channel in 'Application','Microsoft-Windows-CodeIntegrity/Operational') {
        Get-WinEvent -FilterHashtable @{LogName=$channel; StartTime=$start} -ErrorAction SilentlyContinue |
            Where-Object Message -match 'loklm|msedgewebview2|WebView2Loader' |
            Select-Object -First 10 TimeCreated,ProviderName,Id,Message | Format-List
    }
    if (!$process.HasExited) { $process.Kill($true) }
}
