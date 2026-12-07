param([Parameter(Mandatory)][string]$Root)

$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath($Root)
if (Test-Path -LiteralPath $root) { throw 'Use a fresh OCR staging directory.' }
$ocr = Join-Path $root 'ocr'
New-Item -ItemType Directory -Path "$ocr/licenses", "$ocr/tessdata" | Out-Null
Copy-Item "$PSScriptRoot/../installer-ocr/package*.json" $ocr
& npm.cmd --prefix $ocr ci --omit=dev --no-audit --no-fund --ignore-scripts
if ($LASTEXITCODE -ne 0) { throw 'OCR dependencies did not install from the lockfile.' }

$nodeVersion = (& node.exe -p process.version).Trim()
if ($nodeVersion -ne 'v24.22.3') { throw 'Use the pinned Windows x64 Node runtime.' }
Copy-Item (Get-Command node.exe).Source "$ocr/node.exe"
function Get-Asset($Url, $Path, $Hash) {
    Invoke-WebRequest -Uri $Url -OutFile $Path
    if ((Get-FileHash -LiteralPath $Path).Hash -ne $Hash) { throw "Asset hash differs at $Path." }
}
Get-Asset 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/eng.traineddata' "$ocr/tessdata/eng.traineddata" '7D4322BD2A7749724879683FC3912CB542F19906C83BCC1A52132556427170B2'
Get-Asset 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/deu.traineddata' "$ocr/tessdata/deu.traineddata" '19D219BBB6672C869D20A9636C6816A81EB9A71796CB93EBE0CB1530E2CDB22D'
Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0/LICENSE' -OutFile "$ocr/licenses/tessdata.txt"
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/nodejs/node/$nodeVersion/LICENSE" -OutFile "$ocr/licenses/node.txt"

$files = @(Get-ChildItem -LiteralPath $ocr -File -Recurse -Force | Where-Object Length -gt 0 | Sort-Object FullName | ForEach-Object {
    @{ path = [IO.Path]::GetRelativePath($root, $_.FullName).Replace('\', '/')
       bytes = $_.Length
       sha256 = (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant() }
})
@{ schema = 1; platform = 'windows-x64'; files = $files } | ConvertTo-Json -Depth 4 |
    Set-Content -LiteralPath (Join-Path $root 'manifest.json') -Encoding utf8
