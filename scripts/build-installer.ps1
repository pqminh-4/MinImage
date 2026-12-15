param(
    [string]$Repo = "pqminh-4/MinImage",
    [string]$NotesVi = "",
    [string]$NotesEn = "",
    [string]$NotesViFile = "",
    [string]$NotesEnFile = "",
    [switch]$SkipCargoBuild
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

# Extract workspace version dynamically from Cargo.toml
$CargoToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not parse workspace version from Cargo.toml"
}

Write-Host "Packaging MinImage v$Version — Pure Rust Aero Prism SFX Installer (Zero NSIS, Zero WebView2)..." -ForegroundColor Cyan

if (-not $SkipCargoBuild) {
    Write-Host "[1/4] Building MinImage Native DX12 Release binary..." -ForegroundColor Cyan
    cargo build --release -p minimage-app
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release -p minimage-app failed with exit code $LASTEXITCODE"
    }
} else {
    Write-Host "[1/4] Skipping minimage-app cargo build (-SkipCargoBuild set)..." -ForegroundColor Yellow
}

Write-Host "[2/4] Building Aero Prism Native Installer stub & LZMA2 SFX packager..." -ForegroundColor Cyan
cargo build --release -p minimage-installer
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release -p minimage-installer failed with exit code $LASTEXITCODE"
}

$ReleaseDir = Join-Path $Root "target\release"
$StubExe = Join-Path $ReleaseDir "minimage-setup-stub.exe"
$PackagerExe = Join-Path $ReleaseDir "minimage-packager.exe"
$AppExe = Join-Path $ReleaseDir "minimage.exe"

if (-not (Test-Path $AppExe)) {
    throw "Missing release binary: $AppExe"
}

$OutDir = Join-Path $Root "dist-installer"
if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir | Out-Null
}

$FileName = "MinImage_${Version}_x64-setup.exe"
$Setup = Join-Path $OutDir $FileName

Write-Host "[3/4] Packing single-file SFX installer (XZ/LZMA2 + SHA-256 footer)..." -ForegroundColor Cyan
$PackArgs = @("--stub", $StubExe, "--out", $Setup, "--file", $AppExe)
Get-ChildItem $ReleaseDir -Filter "*.dll" -File | ForEach-Object {
    $PackArgs += @("--file", $_.FullName)
}
& $PackagerExe @PackArgs
if ($LASTEXITCODE -ne 0) {
    throw "minimage-packager failed with exit code $LASTEXITCODE"
}

if (-not (Test-Path $Setup)) {
    throw "Expected installer output not found: $Setup"
}

Write-Host "[4/4] Computing SHA-256 and generating latest.json manifest..." -ForegroundColor Cyan
$FileItem = Get-Item $Setup
$Sha256 = (Get-FileHash -Path $Setup -Algorithm SHA256).Hash.ToLowerInvariant()
$SizeBytes = [int64]$FileItem.Length
$SizeMb = [math]::Round($SizeBytes / 1MB, 2)

if (-not [string]::IsNullOrWhiteSpace($NotesViFile) -and (Test-Path $NotesViFile)) {
    $NotesVi = [System.IO.File]::ReadAllText($NotesViFile, [System.Text.Encoding]::UTF8).Trim()
}
if (-not [string]::IsNullOrWhiteSpace($NotesEnFile) -and (Test-Path $NotesEnFile)) {
    $NotesEn = [System.IO.File]::ReadAllText($NotesEnFile, [System.Text.Encoding]::UTF8).Trim()
}
if ([string]::IsNullOrWhiteSpace($NotesVi)) {
    $NotesVi = "- MinImage v$Version - Cai tien hieu nang DX12, do on dinh va trinh cai dat Aero Prism."
}
if ([string]::IsNullOrWhiteSpace($NotesEn)) {
    $NotesEn = "- MinImage v$Version release with Aero Prism Native Installer and DX12 improvements."
}

$Manifest = [ordered]@{
    version             = $Version
    publishedAt         = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    minSupportedVersion = "2.0.0"
    notesVi             = $NotesVi
    notesEn             = $NotesEn
    releasePageUrl      = "https://github.com/$Repo/releases/tag/v$Version"
    windowsX64          = [ordered]@{
        url       = "https://github.com/$Repo/releases/download/v$Version/$FileName"
        sha256    = $Sha256
        sizeBytes = $SizeBytes
        fileName  = $FileName
    }
}

$ManifestPath = Join-Path $OutDir "latest.json"
$JsonText = $Manifest | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText($ManifestPath, $JsonText, (New-Object System.Text.UTF8Encoding($false)))

Write-Host "Built Aero Prism SFX installer: $Setup ($SizeMb MB)" -ForegroundColor Green
Write-Host "Generated update manifest:      $ManifestPath" -ForegroundColor Green
Write-Host "SHA-256: $Sha256" -ForegroundColor DarkCyan
