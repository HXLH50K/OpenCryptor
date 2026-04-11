# OpenCryptor CLI build script
# Usage: .\build-release.ps1 [-SkipMsi]

param(
    [switch]$SkipMsi
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI Build Script" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# Get version
$cargoToml = Get-Content "Cargo.toml" -Raw
if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    $version = "0.1.0"
}

Write-Host "Version: $version" -ForegroundColor Green
Write-Host ""

# WiX Toolset path
$wixBinPath = "C:\Program Files (x86)\WiX Toolset v3.14\bin"

# Build release
Write-Host "[1/5] Building release..." -ForegroundColor Yellow
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "Build failed" -ForegroundColor Red
    exit 1
}
Write-Host "Build complete" -ForegroundColor Green
Write-Host ""

# Copy exe to target/release (needed by cargo-wix)
Write-Host "[2/5] Preparing build environment..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path target\release -Force | Out-Null
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination "target\release\" -Force
Write-Host "Preparation complete" -ForegroundColor Green
Write-Host ""

# Create release directory
$releaseDir = "release"
$distDir = "$releaseDir\OpenCryptor-$version-windows-x64"

Write-Host "[3/5] Creating release directory..." -ForegroundColor Yellow
if (Test-Path $distDir) {
    Remove-Item -Recurse -Force $distDir
}
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
Write-Host "Directory: $distDir" -ForegroundColor Green
Write-Host ""

# Copy files
Write-Host "[4/5] Copying files..." -ForegroundColor Yellow

# Executable
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination $distDir
Write-Host "  ✓ open-cryptor.exe" -ForegroundColor Gray

# Install scripts
Copy-Item "installer\install.ps1" -Destination $distDir
Copy-Item "installer\uninstall.ps1" -Destination $distDir
Write-Host "  ✓ install.ps1" -ForegroundColor Gray
Write-Host "  ✓ uninstall.ps1" -ForegroundColor Gray

# README
if (Test-Path "README.md") {
    Copy-Item "README.md" -Destination $distDir
    Write-Host "  ✓ README.md" -ForegroundColor Gray
}

# LICENSE (if exists)
if (Test-Path "LICENSE") {
    Copy-Item "LICENSE" -Destination $distDir
    Write-Host "  ✓ LICENSE" -ForegroundColor Gray
}

Write-Host ""

# Create ZIP and MSI packages
Write-Host "[5/5] Creating packages..." -ForegroundColor Yellow

# ZIP package
$zipPath = "$releaseDir\OpenCryptor-$version-windows-x64.zip"
if (Test-Path $zipPath) {
    Remove-Item $zipPath
}
Compress-Archive -Path $distDir -DestinationPath $zipPath
Write-Host "  ✓ ZIP: $zipPath" -ForegroundColor Gray

# MSI package (requires WiX Toolset)
$msiPath = "target\wix\open-cryptor-$version-x86_64.msi"
if (-not $SkipMsi) {
    if (Test-Path $wixBinPath) {
        Write-Host "  Generating MSI package..." -ForegroundColor Gray
        $env:ErrorActionPreference = "SilentlyContinue"
        cargo wix --nocapture -b $wixBinPath 2>&1 | Out-Null
        $env:ErrorActionPreference = "Stop"
        if (Test-Path $msiPath) {
            Copy-Item $msiPath -Destination "$releaseDir\OpenCryptor-$version-windows-x64.msi" -Force
            Write-Host "  ✓ MSI: $releaseDir\OpenCryptor-$version-windows-x64.msi" -ForegroundColor Gray
        } else {
            Write-Host "  MSI generation failed" -ForegroundColor Yellow
        }
    } else {
        Write-Host "  WiX Toolset not installed, skipping MSI generation" -ForegroundColor Yellow
    }
}

Write-Host ""

# Show file info
$exeSize = (Get-Item "$distDir\open-cryptor.exe").Length / 1MB
$zipSize = (Get-Item $zipPath).Length / 1MB

Write-Host "====================================" -ForegroundColor Green
Write-Host "   Build complete!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
Write-Host ""
Write-Host "Release files:" -ForegroundColor Cyan
Write-Host "  Directory: $distDir" -ForegroundColor White
Write-Host "  ZIP:  $zipPath" -ForegroundColor White
if (Test-Path "$releaseDir\OpenCryptor-$version-windows-x64.msi") {
    $msiSize = (Get-Item "$releaseDir\OpenCryptor-$version-windows-x64.msi").Length / 1MB
    Write-Host "  MSI:  $releaseDir\OpenCryptor-$version-windows-x64.msi" -ForegroundColor White
}
Write-Host ""
Write-Host "File sizes:" -ForegroundColor Cyan
Write-Host "  EXE: $([math]::Round($exeSize, 2)) MB" -ForegroundColor White
Write-Host "  ZIP: $([math]::Round($zipSize, 2)) MB" -ForegroundColor White
if ($msiSize) {
    Write-Host "  MSI: $([math]::Round($msiSize, 2)) MB" -ForegroundColor White
}
Write-Host ""
Write-Host "Release contents:" -ForegroundColor Cyan
Get-ChildItem $distDir | ForEach-Object {
    Write-Host "  - $($_.Name)" -ForegroundColor White
}
