# ============================================================
# scripts/fetch-data.ps1 — 수집된 사전 데이터(ko_dict.db)를 가져온다.
#
# 의미들은 데이터를 git에 커밋하지 않는다(72MB의 ko_dict.db는 NIKL 공식 덤프의
# 파생물이므로 코드와 분리해서 배포한다). 빌드/배포에는 이 스크립트로
# data/ko_dict.db를 채운다. GazeStick의 fetch-sdk.ps1과 같은 패턴.
#
# 설정:
#   - 환경 변수 UIMIDEUL_DATA_URL 또는 -DataUrl 파라미터로 ko_dict.db의
#     직접 다운로드 URL을 주면 다운로드하고, 로컬에 이미 data/ko_dict.db가
#     있으면 건너뛴다.
#   - URL 미설정 + 로컬에 없으면 실패(사용자가 직접 데이터를 넣어야 함).
#
# 사용:
#   pwsh -File scripts/fetch-data.ps1 -DataUrl "https://<host>/ko_dict.db"
#   $env:UIMIDEUL_DATA_URL="https://<host>/ko_dict.db"; pwsh -File scripts/fetch-data.ps1
# ============================================================
param(
    [string]$DataUrl = $env:UIMIDEUL_DATA_URL
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DataDir = Join-Path $RepoRoot "data"
$Target = Join-Path $DataDir "ko_dict.db"

Write-Host "=== Fetch dictionary data ===" -ForegroundColor Cyan

# 이미 있으면 건너뛴다
if (Test-Path $Target) {
    Write-Host "ko_dict.db already present at $Target ($((Get-Item $Target).Length) bytes) — skipping download." -ForegroundColor Green
    return
}

if (-not $DataUrl) {
    Write-Host "ERROR: data/ko_dict.db not found and no data URL provided." -ForegroundColor Red
    Write-Host "To use this script, set UIMIDEUL_DATA_URL (env) or pass -DataUrl <url>," -ForegroundColor Red
    Write-Host "or place a downloaded ko_dict.db at the path below yourself:" -ForegroundColor Red
    Write-Host "  data/ko_dict.db" -ForegroundColor Red
    Write-Host "Data source: National Institute of Korean Language (국립국어원) - stdict/opendict/krdict dump" -ForegroundColor Red
    Write-Host "This dataset ships separately from the MIT-licensed code; see LICENSE-DATA.md." -ForegroundColor Red
    throw "ko_dict.db not available."
}

if (-not (Test-Path $DataDir)) { New-Item -ItemType Directory -Path $DataDir -Force | Out-Null }

$tmp = Join-Path $DataDir ".ko_dict.db.part"
Write-Host "Downloading ko_dict.db from $DataUrl ..." -ForegroundColor Yellow
try {
    Invoke-WebRequest -Uri $DataUrl -OutFile $tmp -UseBasicParsing
    $size = (Get-Item $tmp).Length
    if ($size -lt 1MB) { throw "Downloaded file looks too small ($size bytes) — the URL is likely wrong." }
    Move-Item -Path $tmp -Destination $Target -Force
    Write-Host "Downloaded ko_dict.db ($size bytes) -> $Target" -ForegroundColor Green
}
catch {
    Write-Host "ERROR: failed to download ko_dict.db from $DataUrl" -ForegroundColor Red
    Write-Host $_.Exception.Message -ForegroundColor Red
    if (Test-Path $tmp) { Remove-Item -Force $tmp }
    throw
}
