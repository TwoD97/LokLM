function Resolve-PackageSidecars {
    param([Parameter(Mandatory)][string]$ManifestPath)
    $manifestPath = Assert-PackageLocalPath $ManifestPath
    $root = Split-Path -Parent $manifestPath
    $manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    if ($manifest.schema -ne 1 -or $manifest.platform -ne 'windows-x64') {
        throw 'Expected a Windows x64 sidecar manifest.'
    }
    $files = @{}
    foreach ($row in $manifest.files) {
        $relative = [string]$row.path
        if ($relative -notmatch '^(ocr|speech)/[^\\:]+$' -or
            @($relative.Split('/') | Where-Object { $_ -in @('', '.', '..') }).Count -ne 0 -or
            $files.ContainsKey($relative)) {
            throw 'Invalid or duplicate sidecar resource path.'
        }
        $path = Assert-PackageLocalPath (Join-Path $root $relative)
        Assert-PackageBinary $path $row.sha256 $row.bytes
        $files[$relative] = [pscustomobject]@{ Source = $path; Hash = $row.sha256; Bytes = $row.bytes }
    }
    $trees = @($files.Keys | ForEach-Object { ($_ -split '/')[0] } | Sort-Object -Unique)
    if ($trees.Count -eq 0) { throw 'The sidecar manifest is empty.' }
    foreach ($tree in $trees) {
        $required = if ($tree -eq 'ocr') {
            @('node.exe', 'tessdata/eng.traineddata', 'tessdata/deu.traineddata',
                'node_modules/mammoth/package.json', 'node_modules/tesseract.js/package.json',
                'node_modules/sharp/package.json', 'node_modules/pdfjs-dist/package.json',
                'node_modules/@napi-rs/canvas/package.json')
        } else {
            @('node.exe', 'ffmpeg.exe', 'models/ggml-base.bin',
                'models/diarize-segmentation.onnx', 'models/diarize-embedding.onnx',
                'node_modules/@kutalia/whisper-node-addon/package.json',
                'node_modules/sherpa-onnx-node/package.json',
                'node_modules/sherpa-onnx-win-x64/package.json')
        }
        foreach ($entry in $required) {
            if (!$files.ContainsKey("$tree/$entry")) { throw "Required sidecar resource missing: $tree/$entry" }
        }
        if (!@($files.Keys | Where-Object { $_ -like "$tree/licenses/*" }).Count) {
            throw "Distribution notices are required under $tree/licenses."
        }
    }
    return [pscustomobject]@{ Path = $manifestPath; Files = $files; Trees = $trees }
}

function Copy-PackageSidecars {
    param([Parameter(Mandatory)]$Sidecars, [Parameter(Mandatory)][string]$Destination)
    $root = Assert-PackageLocalPath $Destination -AllowMissing
    if (Test-Path -LiteralPath $root) { throw 'Sidecars require a fresh owned staging directory.' }
    [IO.Directory]::CreateDirectory($root) | Out-Null
    foreach ($relative in $Sidecars.Files.Keys) {
        $entry = $Sidecars.Files[$relative]
        $dest = Assert-PackageLocalPath (Join-Path $root $relative) -AllowMissing
        if (!(Test-PackageChildPath $root $dest)) { throw 'Sidecar staging path escaped the target.' }
        [IO.Directory]::CreateDirectory((Split-Path -Parent $dest)) | Out-Null
        [IO.File]::Copy($entry.Source, $dest, $false)
        Assert-PackageBinary $dest $entry.Hash $entry.Bytes
    }
    return $root
}
