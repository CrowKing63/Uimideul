
param(
    [string]$DataUrl = $env:UIMIDEUL_DATA_URL
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DataDir = Join-Path $RepoRoot "data"
$Target = Join-Path $DataDir "ko_core.db"

Write-Host "=== Fetch dictionary data ===" -ForegroundColor Cyan

if (Test-Path $Target) {
    Write-Host "ko_core.db already present at $Target ($((Get-Item $Target).Length) bytes) — skipping download." -ForegroundColor Green
    return
}

if (-not $DataUrl) {
    Write-Host "ERROR: data/ko_core.db not found and no data URL provided." -ForegroundColor Red
    Write-Host "To use this script, set UIMIDEUL_DATA_URL (env) or pass -DataUrl <url>," -ForegroundColor Red
    Write-Host "or place a downloaded ko_core.db at the path below yourself:" -ForegroundColor Red
    Write-Host "  data/ko_core.db" -ForegroundColor Red
    Write-Host "Data source: NIKL official dumps (표준국어대사전/우리말샘/한국어기초사전/우리말어휘역사) + Wiktionary 계열·한영 코퍼스" -ForegroundColor Red
    Write-Host "This dataset ships separately from the MIT-licensed code; see LICENSE-DATA.md." -ForegroundColor Red
    throw "ko_core.db not available."
}

if (-not (Test-Path $DataDir)) { New-Item -ItemType Directory -Path $DataDir -Force | Out-Null }

$tmp = Join-Path $DataDir ".ko_core.db.part"
Write-Host "Downloading ko_core.db from $DataUrl ..." -ForegroundColor Yellow
try {
    Invoke-WebRequest -Uri $DataUrl -OutFile $tmp -UseBasicParsing
    $size = (Get-Item $tmp).Length
    if ($size -lt 1MB) { throw "Downloaded file looks too small ($size bytes) — the URL is likely wrong." }
    Move-Item -Path $tmp -Destination $Target -Force
    Write-Host "Downloaded ko_core.db ($size bytes) -> $Target" -ForegroundColor Green
}
catch {
    Write-Host "ERROR: failed to download ko_core.db from $DataUrl" -ForegroundColor Red
    Write-Host $_.Exception.Message -ForegroundColor Red
    if (Test-Path $tmp) { Remove-Item -Force $tmp }
    throw
}
