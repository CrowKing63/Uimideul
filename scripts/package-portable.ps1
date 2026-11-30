param(
    [string]$Version  = "0.1.0",
    [string]$BuildDir = "dist/publish"
)

$ErrorActionPreference = "Stop"
$root    = Split-Path $PSScriptRoot -Parent
$version = $Version.TrimStart('v')
$out     = Join-Path $root $BuildDir

# 메인 앱 exe만 패키징 (샘플/PoC는 포함하지 않음)
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item (Join-Path $root "target/release/의미들.exe") "$out/의미들.exe" -Force

# 사전 데이터 — data/ko_dict.db는 NIKL 공식 덤프의 파생물이므로
# 코드와 분리해서 패키지 안에 넣는다. 라이선스 귀속(LICENSE-DATA.md) 필수.
# 데이터가 없으면 Fail fast (GazeStick의 missing DLL 처리와 같은 패턴).
$dataSrc = Join-Path $root "data/ko_dict.db"
if (-not (Test-Path $dataSrc)) {
    throw "data/ko_dict.db not found — run scripts/fetch-data.ps1 or place the dataset locally."
}
$outData = Join-Path $out "data"
New-Item -ItemType Directory -Force $outData | Out-Null
Copy-Item $dataSrc (Join-Path $outData "ko_dict.db") -Force

# LICENSE-DATA.md — NIKL 출처 표시 및 CC BY-SA 2.0 KR 귀속 고지
Copy-Item (Join-Path $root "LICENSE-DATA.md") "$out/LICENSE-DATA.md" -Force

# 기본 config.json — 앱의 Config::default()와 동일한 값만 초기 파일로 둠
$config = [ordered]@{
    hotkey_modifiers = 3        # Ctrl+Alt
    hotkey_vk        = 83       # 'S'
    theme            = "System"
    auto_start       = $false
    position         = "Center"
}
$config | ConvertTo-Json | Out-File -Encoding UTF8 "$out/config.json"

$zipPath = Join-Path $root "dist/Uimideul-Portable-v$version.zip"
Compress-Archive -Path "$out/*" -DestinationPath $zipPath -Force

Write-Host "✅ dist/Uimideul-Portable-v$version.zip 생성 완료" -ForegroundColor Green
