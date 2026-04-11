# OpenCryptor CLI build script
# Usage: .\build-release.ps1 [-SkipMsi]
# Can be run from project root or installer/ directory

param(
    [switch]$SkipMsi
)

$ErrorActionPreference = "Stop"

# Auto-detect project root: look for Cargo.toml
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$projectRoot = $null

if (Test-Path (Join-Path $PWD "Cargo.toml")) {
    $projectRoot = $PWD.Path
} elseif (Test-Path (Join-Path $scriptDir "..\Cargo.toml")) {
    $projectRoot = (Resolve-Path (Join-Path $scriptDir "..")).Path
} else {
    Write-Host "Error: Cannot find Cargo.toml. Run from project root or installer/ directory." -ForegroundColor Red
    exit 1
}

Set-Location $projectRoot
Write-Host "Project root: $projectRoot" -ForegroundColor Gray
Write-Host ""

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

# Sync version to all project files
Write-Host "Syncing version $version to all manifests..." -ForegroundColor Gray

# gui/src-tauri/Cargo.toml
$guiCargo = Get-Content "gui\src-tauri\Cargo.toml" -Raw -Encoding UTF8
$guiCargo = $guiCargo -replace '(?m)^version\s*=\s*"[^"]+"', "version = `"$version`""
[System.IO.File]::WriteAllText("$PWD\gui\src-tauri\Cargo.toml", $guiCargo)

# gui/src-tauri/tauri.conf.json
$tauriConf = Get-Content "gui\src-tauri\tauri.conf.json" -Raw -Encoding UTF8
$tauriConf = $tauriConf -replace '"version"\s*:\s*"[^"]+"', "`"version`": `"$version`""
[System.IO.File]::WriteAllText("$PWD\gui\src-tauri\tauri.conf.json", $tauriConf)

# gui/package.json
$pkgJson = Get-Content "gui\package.json" -Raw -Encoding UTF8
$pkgJson = $pkgJson -replace '"version"\s*:\s*"[^"]+"', "`"version`": `"$version`""
[System.IO.File]::WriteAllText("$PWD\gui\package.json", $pkgJson)

Write-Host ""

# WiX Toolset path
$wixBinPath = "C:\Program Files (x86)\WiX Toolset v3.14\bin"

# Build release
Write-Host "[1/6] Building CLI release..." -ForegroundColor Yellow
$prevEAP = $ErrorActionPreference
$ErrorActionPreference = "Continue"
cargo build --release 2>&1 | Out-Null
$cliCode = $LASTEXITCODE
$ErrorActionPreference = $prevEAP
if ($cliCode -ne 0) {
    Write-Host "CLI build failed" -ForegroundColor Red
    exit 1
}
Write-Host "CLI build complete" -ForegroundColor Green
Write-Host ""

# Build GUI
Write-Host "[2/6] Building GUI..." -ForegroundColor Yellow
$guiExe = "gui\src-tauri\target\x86_64-pc-windows-msvc\release\gui.exe"
$guiExeFallback = "gui\src-tauri\target\release\gui.exe"
if (Test-Path "gui\package.json") {
    Push-Location gui
    $prevEAP = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $buildOutput = npm run tauri build 2>&1
    $buildExitCode = $LASTEXITCODE
    $ErrorActionPreference = $prevEAP
    Pop-Location
    if (($buildExitCode -eq 0) -and ((Test-Path $guiExe) -or (Test-Path $guiExeFallback))) {
        if (-not (Test-Path $guiExe)) { $guiExe = $guiExeFallback }
        Write-Host "GUI build complete" -ForegroundColor Green
    } else {
        Write-Host "GUI build failed (exit code $buildExitCode), continuing without GUI" -ForegroundColor Yellow
        $buildOutput | Select-Object -Last 10 | ForEach-Object { Write-Host "  $_" -ForegroundColor DarkGray }
    }
} else {
    Write-Host "GUI not found, skipping" -ForegroundColor Yellow
}
Write-Host ""

# Copy exe to target/release (needed by cargo-wix)
Write-Host "[3/6] Preparing build environment..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path target\release -Force | Out-Null
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination "target\release\" -Force
Write-Host "Preparation complete" -ForegroundColor Green
Write-Host ""

# Create release directory
$releaseDir = "release"
$distDir = "$releaseDir\OpenCryptor-$version-windows-x64"

Write-Host "[4/6] Creating release directory..." -ForegroundColor Yellow
if (Test-Path $distDir) {
    Remove-Item -Recurse -Force $distDir
}
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
Write-Host "Directory: $distDir" -ForegroundColor Green
Write-Host ""

# Copy files
Write-Host "[5/6] Copying files..." -ForegroundColor Yellow

# CLI executable
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination $distDir
Write-Host "  ok open-cryptor.exe" -ForegroundColor Gray

# Command aliases
Copy-Item "wix\ocrypt.cmd" -Destination $distDir
Copy-Item "wix\op.cmd" -Destination $distDir
Write-Host "  ok ocrypt.cmd, op.cmd" -ForegroundColor Gray

# GUI executable and aliases (if built)
if (Test-Path $guiExe) {
    Copy-Item $guiExe -Destination "$distDir\OpenCryptor.exe"
    Copy-Item "wix\open-cryptor-gui.cmd" -Destination $distDir
    Copy-Item "wix\ocryptg.cmd" -Destination $distDir
    Copy-Item "wix\opg.cmd" -Destination $distDir
    Write-Host "  ok OpenCryptor.exe (GUI)" -ForegroundColor Gray
    Write-Host "  ok open-cryptor-gui.cmd, ocryptg.cmd, opg.cmd" -ForegroundColor Gray
}

# Install scripts
Copy-Item "installer\install.ps1" -Destination $distDir
Copy-Item "installer\uninstall.ps1" -Destination $distDir
Write-Host "  ok install.ps1" -ForegroundColor Gray
Write-Host "  ok uninstall.ps1" -ForegroundColor Gray

# README
if (Test-Path "README.md") {
    Copy-Item "README.md" -Destination $distDir
    Write-Host "  ok README.md" -ForegroundColor Gray
}

# LICENSE (if exists)
if (Test-Path "LICENSE") {
    Copy-Item "LICENSE" -Destination $distDir
    Write-Host "  ok LICENSE" -ForegroundColor Gray
}

Write-Host ""

# Create ZIP and MSI packages
Write-Host "[6/6] Creating packages..." -ForegroundColor Yellow

# ZIP package
$zipPath = "$releaseDir\OpenCryptor-$version-windows-x64.zip"
if (Test-Path $zipPath) {
    Remove-Item $zipPath
}
Compress-Archive -Path $distDir -DestinationPath $zipPath
Write-Host "  ok ZIP: $zipPath" -ForegroundColor Gray

# MSI package (requires WiX Toolset)
$msiPath = "target\wix\open-cryptor-$version-x86_64.msi"
if (-not $SkipMsi) {
    if (Test-Path $wixBinPath) {
        Write-Host "  Generating MSI package..." -ForegroundColor Gray
        $prevEAP = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        cargo wix --nocapture -b $wixBinPath 2>&1 | Out-Null
        $wixExitCode = $LASTEXITCODE
        $ErrorActionPreference = $prevEAP
        if (($wixExitCode -eq 0) -and (Test-Path $msiPath)) {
            Copy-Item $msiPath -Destination "$releaseDir\OpenCryptor-$version-windows-x64.msi" -Force
            Write-Host "  ok MSI: $releaseDir\OpenCryptor-$version-windows-x64.msi" -ForegroundColor Gray
        } else {
            Write-Host "  MSI generation failed (exit code $wixExitCode)" -ForegroundColor Yellow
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
