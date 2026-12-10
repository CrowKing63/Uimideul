
param(
    [string]$Version  = "0.2.1",
    [string]$BuildDir = "dist/publish"
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

$version = $Version.TrimStart('v')
while ($version.Split('.').Count -lt 4) { $version += ".0" }
$msixVersion = $version

if (-not (Test-Path $BuildDir)) {
    throw "BuildDir '$BuildDir' not found. Build 의미들 first (cargo build --release --bin '의미들'), then package."
}

$exe = Join-Path $BuildDir "의미들.exe"
if (-not (Test-Path $exe)) { throw "의미들.exe not found in $BuildDir" }

$staging = Join-Path $root "dist\msix-staging"
if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force $staging | Out-Null

$dataSrc = Join-Path $root "data/ko_core.db"
if (-not (Test-Path $dataSrc)) {
    throw "data/ko_core.db not found — run scripts/fetch-data.ps1 or place the dataset locally."
}
New-Item -ItemType Directory -Force (Join-Path $staging "data") | Out-Null
Copy-Item $dataSrc (Join-Path $staging "data\ko_core.db") -Force
Copy-Item (Join-Path $root "LICENSE-DATA.md") (Join-Path $staging "LICENSE-DATA.md") -Force

Copy-Item -Path (Join-Path $BuildDir "*") -Destination $staging -Recurse -Force

$assetsOut = Join-Path $staging "Assets"
New-Item -ItemType Directory -Force $assetsOut | Out-Null
Copy-Item (Join-Path $root "msix\Assets\*.png") $assetsOut -Force

$manifestSrc = Join-Path $root "msix\AppxManifest.xml"
$manifestText = [System.IO.File]::ReadAllText($manifestSrc, [System.Text.Encoding]::UTF8)
$manifestText = [regex]::Replace($manifestText, ' Version="\d+\.\d+\.\d+\.\d+"', (' Version="' + $msixVersion + '"'))
[System.IO.File]::WriteAllText((Join-Path $staging "AppxManifest.xml"), $manifestText, [System.Text.Encoding]::UTF8)

$makeappx = "C:\Program Files (x86)\Windows Kits\10\App Certification Kit\MakeAppx.exe"
if (-not (Test-Path $makeappx)) {
    $found = Get-ChildItem "C:\Program Files (x86)\Windows Kits\" -Recurse -Filter "MakeAppx.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $makeappx = $found.FullName }
}
if (-not (Test-Path $makeappx)) { throw "MakeAppx.exe not found in Windows Kits — install the Windows SDK App Certification Kit." }

$msixOut = Join-Path $root "dist\의미들-$Version.msix"
if (Test-Path $msixOut) { Remove-Item -Force $msixOut }
& $makeappx pack /d $staging /p $msixOut /o /nv
if ($LASTEXITCODE -ne 0) { throw "MakeAppx pack failed (exit $LASTEXITCODE)" }

Write-Host "OK $msixOut created" -ForegroundColor Green
