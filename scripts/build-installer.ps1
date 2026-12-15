$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "[1/3] Building pure Native Rust DX12 Release binary..." -ForegroundColor Cyan
cargo build --release -p minimage-app
if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed with exit code $LASTEXITCODE"
}

$OutDir = Join-Path $Root "dist-installer"
if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir | Out-Null
}

Write-Host "[2/3] Locating NSIS makensis.exe..." -ForegroundColor Cyan
$Candidates = @(
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
    "$env:LOCALAPPDATA\tauri\NSIS-3.13\makensis.exe",
    "C:\Program Files (x86)\NSIS\makensis.exe",
    "C:\Program Files\NSIS\makensis.exe"
)
$MakeNsis = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $MakeNsis) {
    $cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($cmd) { $MakeNsis = $cmd.Source }
}
if (-not $MakeNsis) {
    throw "makensis.exe not found. Please install NSIS 3.x."
}

Write-Host "[3/3] Building standalone NSIS installer (Zero WebView2)..." -ForegroundColor Cyan
& $MakeNsis (Join-Path $Root "installer\MinImage.nsi")
if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE"
}

$Setup = Join-Path $OutDir "MinImage_2.0.0_x64-setup.exe"
if (Test-Path $Setup) {
    $SizeMb = [math]::Round((Get-Item $Setup).Length / 1MB, 2)
    Write-Host "Built standalone installer: $Setup ($SizeMb MB)" -ForegroundColor Green
}
