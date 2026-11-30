param(
    [string]$Version  = "0.1.0",
    [string]$BuildDir = "dist/publish"
)

$ErrorActionPreference = "Stop"
$root    = Split-Path $PSScriptRoot -Parent
$version = $Version.TrimStart('v')
$out     = Join-Path $root $BuildDir

New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $root "target/release/의미들.exe") "$out/의미들.exe" -Force

$dataSrc = Join-Path $root "data/ko_dict.db"
if (-not (Test-Path $dataSrc)) {
    throw "data/ko_dict.db not found — run scripts/fetch-data.ps1 or place the dataset locally."
}
$outData = Join-Path $out "data"
New-Item -ItemType Directory -Force $outData | Out-Null
Copy-Item $dataSrc (Join-Path $outData "ko_dict.db") -Force

Copy-Item (Join-Path $root "LICENSE-DATA.md") "$out/LICENSE-DATA.md" -Force

$config = [ordered]@{
    hotkey_modifiers = 3
    hotkey_vk        = 83
    theme            = "System"
    auto_start       = $false
    position         = "Center"
}
$config | ConvertTo-Json | Out-File -Encoding UTF8 "$out/config.json"

$zipPath = Join-Path $root "dist/Uimideul-Portable-v$version.zip"
Compress-Archive -Path "$out/*" -DestinationPath $zipPath -Force

Write-Host "✅ dist/Uimideul-Portable-v$version.zip 생성 완료" -ForegroundColor Green
