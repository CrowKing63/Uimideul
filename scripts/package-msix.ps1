<#
.SYNOPSIS
    Package 의미들 as an unsigned .msix for Microsoft Store submission.

.DESCRIPTION
    Stages the published 의미들 build (exe + config.json + MSIX logos + dictionary data),
    writes the AppxManifest.xml with the release version substituted into the Identity,
    and runs MakeAppx.exe to produce the .msix.
    The unsigned MSIX is produced; Microsoft re-signs it on Store submission.
    The dictionary data (data/ko_dict.db) is bundled with attribution (LICENSE-DATA.md).

.PARAMETER Version
    Release version, e.g. "1.2.0" or "v1.2.0". Normalized to a 4-part X.Y.Z.W for the MSIX Identity.

.PARAMETER BuildDir
    The staged output directory containing 의미들.exe and config.json.
    CI builds the exe first (cargo build --release --bin "의미들") then packages.

.EXAMPLE
    .\scripts\package-msix.ps1 -Version 1.2.0 -BuildDir dist/publish
#>
param(
    [string]$Version  = "0.1.0",
    [string]$BuildDir = "dist/publish"
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

# --- Normalize version to 4-part X.Y.Z.W (MSIX Identity requirement) ---
$version = $Version.TrimStart('v')
while ($version.Split('.').Count -lt 4) { $version += ".0" }
$msixVersion = $version

if (-not (Test-Path $BuildDir)) {
    throw "BuildDir '$BuildDir' not found. Build 의미들 first (cargo build --release --bin '의미들'), then package."
}

# --- Validate required artifacts BEFORE staging ---
$exe = Join-Path $BuildDir "의미들.exe"
if (-not (Test-Path $exe)) { throw "의미들.exe not found in $BuildDir" }

# --- Stage: copy the exe + config.json + data/ + LICENSE-DATA.md ---
$staging = Join-Path $root "dist\msix-staging"
if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force $staging | Out-Null

$dataSrc = Join-Path $root "data/ko_dict.db"
if (-not (Test-Path $dataSrc)) {
    throw "data/ko_dict.db not found — run scripts/fetch-data.ps1 or place the dataset locally."
}
New-Item -ItemType Directory -Force (Join-Path $staging "data") | Out-Null
Copy-Item $dataSrc (Join-Path $staging "data\ko_dict.db") -Force
Copy-Item (Join-Path $root "LICENSE-DATA.md") (Join-Path $staging "LICENSE-DATA.md") -Force

Copy-Item -Path (Join-Path $BuildDir "*") -Destination $staging -Recurse -Force

# --- MSIX logos ---
$assetsOut = Join-Path $staging "Assets"
New-Item -ItemType Directory -Force $assetsOut | Out-Null
Copy-Item (Join-Path $root "msix\Assets\*.png") $assetsOut -Force

# --- AppxManifest.xml: substitute Identity Version only ---
$manifestSrc = Join-Path $root "msix\AppxManifest.xml"
$manifestText = [System.IO.File]::ReadAllText($manifestSrc, [System.Text.Encoding]::UTF8)
$manifestText = [regex]::Replace($manifestText, ' Version="\d+\.\d+\.\d+\.\d+"', (' Version="' + $msixVersion + '"'))
[System.IO.File]::WriteAllText((Join-Path $staging "AppxManifest.xml"), $manifestText, [System.Text.Encoding]::UTF8)

# --- Locate MakeAppx.exe (Windows SDK App Certification Kit) ---
$makeappx = "C:\Program Files (x86)\Windows Kits\10\App Certification Kit\MakeAppx.exe"
if (-not (Test-Path $makeappx)) {
    $found = Get-ChildItem "C:\Program Files (x86)\Windows Kits\" -Recurse -Filter "MakeAppx.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $makeappx = $found.FullName }
}
if (-not (Test-Path $makeappx)) { throw "MakeAppx.exe not found in Windows Kits — install the Windows SDK App Certification Kit." }

# --- Pack (unsigned; Microsoft re-signs on Store submission) ---
$msixOut = Join-Path $root "dist\의미들-$Version.msix"
if (Test-Path $msixOut) { Remove-Item -Force $msixOut }
& $makeappx pack /d $staging /p $msixOut /o /nv
if ($LASTEXITCODE -ne 0) { throw "MakeAppx pack failed (exit $LASTEXITCODE)" }

Write-Host "OK $msixOut created" -ForegroundColor Green
